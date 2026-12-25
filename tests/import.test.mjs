import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import {
	copyFileSync,
	existsSync,
	mkdirSync,
	mkdtempSync,
	rmSync,
	symlinkSync,
	writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { test } from "node:test";
import { promisify } from "node:util";

async function setup(t, exists = true, zone) {
	assert.ok(
		existsSync("sites/main.tf"),
		"The site root must plan the existing homepage",
	);
	const dir = mkdtempSync(resolve(tmpdir(), "worker-plan-"));
	t.after(() => rmSync(dir, { force: true, recursive: true }));
	const account = "a".repeat(32);
	const domain = {
		id: "b".repeat(32),
		hostname: "sakashita.yasunobu.dev",
		service: "yasunobu-homepage",
		zone_id: "c".repeat(32),
		enabled: true,
		previews_enabled: false,
	};
	const requests = [];
	const server = createServer((req, res) => {
		const u = new URL(req.url, "http://localhost");
		const path = `/accounts/${account}/workers/domains`;
		const list =
			u.pathname === path && u.searchParams.get("hostname") === domain.hostname;
		requests.push(req.method);
		const ok = list || u.pathname === `${path}/${domain.id}`;
		res.writeHead(ok ? 200 : 404, { "content-type": "application/json" });
		res.end(
			JSON.stringify({
				success: ok,
				result: list ? (exists ? [domain] : []) : domain,
				errors: [],
				messages: [],
			}),
		);
	});
	await new Promise((r) => server.listen(0, "127.0.0.1", r));
	t.after(() => server.close());
	for (const name of ["catalog", "modules"])
		symlinkSync(resolve(name), resolve(dir, name));
	const cwd = resolve(dir, "sites");
	mkdirSync(cwd);
	for (const file of ["main.tf", ".terraform.lock.hcl"])
		copyFileSync(`sites/${file}`, resolve(cwd, file));
	writeFileSync(
		resolve(cwd, "fixture.tf"),
		`provider "cloudflare" { base_url = "http://127.0.0.1:${server.address().port}/" }`,
	);
	const tf = (...args) =>
		promisify(execFile)("terraform", args, {
			cwd,
			timeout: 60000,
			env: {
				PATH: process.env.PATH,
				HOME: dir,
				TF_WORKSPACE: "worker-site-homepage",
				TF_VAR_account_id: account,
				TF_VAR_initial_zone_id: zone,
				CLOUDFLARE_API_TOKEN: "a".repeat(40),
				TF_PLUGIN_CACHE_DIR: resolve("sites/.terraform/providers"),
			},
		});
	await tf("init", "-input=false", "-no-color", "-lockfile=readonly");
	return { tf, requests };
}
test("rejects unresolved account references before calling Cloudflare", async (t) => {
	const { tf, requests } = await setup(t);
	await assert.rejects(
		tf("plan", "-var=account_id=unresolved", "-no-color", "-input=false"),
		/Provide a Cloudflare account ID/,
	);
	assert.deepEqual(requests, []);
});
test("homepage plan imports one domain without remote changes", async (t) => {
	const { tf, requests } = await setup(t);
	const { stdout } = await tf("plan", "-input=false", "-no-color");
	assert.match(stdout, /1 to import, 0 to add, 0 to change, 0 to destroy/);
	assert.deepEqual([...new Set(requests)], ["GET"]);
});

test("new site requires an unused hostname and an explicit zone", async (t) => {
	const { tf, requests } = await setup(t, false);
	const plan = ["plan", "-input=false", "-no-color"];
	const zone = "c".repeat(32);
	const existing = await setup(t, true, zone);
	await assert.rejects(existing.tf(...plan), /unused hostname/);
	const fresh = await setup(t, false, zone);
	const { stdout } = await fresh.tf(...plan);
	assert.match(stdout, /1 to add, 0 to change, 0 to destroy/);
	assert.doesNotMatch(stdout, /will be imported/);
	assert.match(stdout, /previews_enabled\s+= false/);
	await assert.rejects(tf(...plan), /Require one active connection/);
	for (const calls of [requests, existing.requests, fresh.requests])
		assert.deepEqual([...new Set(calls)], ["GET"]);
});
