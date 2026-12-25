import assert from "node:assert/strict";
import { execFile, spawnSync } from "node:child_process";
import {
	copyFileSync,
	existsSync,
	mkdirSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	symlinkSync,
	writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { test } from "node:test";
import { promisify } from "node:util";

async function setup(t, exists = true, zone, policies) {
	const root = policies ? "account" : "sites";
	assert.ok(
		existsSync(`${root}/main.tf`),
		`Missing Terraform root for ${root}`,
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
		const base = `/accounts/${account}/alerting/v3/policies`;
		const match =
			policies &&
			(u.pathname === base
				? policies
				: policies.find((p) => u.pathname === `${base}/${p.id}`));
		const list =
			u.pathname === path && u.searchParams.get("hostname") === domain.hostname;
		requests.push(req.method);
		const ok = Boolean(match) || list || u.pathname === `${path}/${domain.id}`;
		res.writeHead(ok ? 200 : 404, { "content-type": "application/json" });
		res.end(
			JSON.stringify({
				success: ok,
				result: match ?? (list ? (exists ? [domain] : []) : domain),
				errors: [],
				messages: [],
			}),
		);
	});
	await new Promise((r) => server.listen(0, "127.0.0.1", r));
	t.after(() => server.close());
	for (const name of ["catalog", "modules"])
		symlinkSync(resolve(name), resolve(dir, name));
	const cwd = resolve(dir, root);
	mkdirSync(cwd);
	for (const file of ["main.tf", ".terraform.lock.hcl"])
		copyFileSync(`${root}/${file}`, resolve(cwd, file));
	if (policies)
		copyFileSync("account/policies.json", resolve(cwd, "policies.json"));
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
				TF_WORKSPACE: policies
					? "worker-account-alerts"
					: "worker-site-homepage",
				TF_VAR_email: "mail@example.org",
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

test("notification plans import five named policies without other changes", async (t) => {
	const rules = JSON.parse(readFileSync("account/policies.json", "utf8"));
	const policies = Object.entries(rules).map(([name, rule], index) => ({
		id: String(index + 1).repeat(32),
		name: `Public Phonebook ${name}`,
		alert_type: rule.type,
		description: rule.description,
		enabled: rule.enabled,
		filters: rule.filters,
		mechanisms: { email: [{ id: "mail@example.org" }] },
	}));
	const { tf, requests } = await setup(t, true, undefined, policies);
	const plan = ["plan", "-input=false", "-no-color"];
	const { stdout } = await tf(...plan);
	assert.match(stdout, /5 to import, 0 to add, 0 to change, 0 to destroy/);
	policies[0].name = policies[1].name;
	await assert.rejects(tf(...plan), /Require exactly one/);
	assert.deepEqual([...new Set(requests)], ["GET"]);
});

test("saved domain plans are bound to the selected site", async (t) => {
	assert.ok(existsSync("tools/src/main.rs"), "Missing saved plan inspection");
	const { tf } = await setup(t);
	await tf("plan", "-out=candidate.tfplan", "-input=false", "-no-color");
	const { stdout: input } = await tf("show", "-json", "candidate.tfplan");
	function inspect(workspace) {
		return spawnSync(
			"cargo",
			[
				"run",
				"--quiet",
				"--locked",
				"--manifest-path",
				"tools/Cargo.toml",
				"--",
				"inspect",
				workspace,
			],
			{ input, encoding: "utf8" },
		);
	}
	const result = inspect("worker-site-homepage");
	assert.equal(result.status, 0, result.stderr);
	assert.match(result.stdout, /1 to import/);
	assert.doesNotMatch(result.stdout, /a{32}/);
	for (const other of [
		"worker-site-gymemo",
		"worker-access-homepage",
		"worker-account-alerts",
		"default",
		"worker-site-../homepage",
	]) {
		assert.notEqual(inspect(other).status, 0, other);
	}
});

test("Cloudflare fixture rejects requests outside the declared APIs", async (t) => {
	assert.ok(existsSync("tests/cloudflare-api.mts"));
	const { serve } = await import("./cloudflare-api.mts");
	const { port, requests } = await serve(t, true);
	const response = await fetch(`http://127.0.0.1:${port}/unregistered`);
	assert.equal(response.status, 404);
	await response.text();
	assert.deepEqual(requests, ["GET"]);
});
