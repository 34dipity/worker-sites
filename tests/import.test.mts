import assert from "node:assert/strict";
import { type SpawnSyncReturns, spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { type TestContext, test } from "node:test";
import rules from "../account/policies.json" with { type: "json" };
import { type Policy, serve } from "./cloudflare-api.mts";
import { setup } from "./terraform-plan.mts";

type Rule = (typeof rules)[keyof typeof rules];

test("rejects unresolved account references before calling Cloudflare", async (t: TestContext): Promise<void> => {
	const { tf, requests } = await setup(t);
	await assert.rejects(
		tf("plan", "-var=account_id=unresolved", "-no-color", "-input=false"),
		/Provide a Cloudflare account ID/,
	);
	assert.deepEqual(requests, []);
});
test("homepage plan imports one domain without remote changes", async (t: TestContext): Promise<void> => {
	const { tf, requests } = await setup(t);
	const { stdout } = await tf("plan", "-input=false", "-no-color");
	assert.match(stdout, /1 to import, 0 to add, 0 to change, 0 to destroy/);
	assert.match(stdout, /sakashita\.yasunobu\.dev/);
	assert.deepEqual([...new Set(requests)], ["GET"]);
});

test("new site requires an unused hostname and an explicit zone", async (t: TestContext): Promise<void> => {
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

test("notification plans import five named policies without other changes", async (t: TestContext): Promise<void> => {
	const policies = Object.entries(rules).map(
		([name, rule]: [string, Rule], index: number): Policy => ({
			id: String(index + 1).repeat(32),
			name: `Public Phonebook ${name}`,
			alert_type: rule.type,
			description: rule.description,
			enabled: rule.enabled,
			filters: "filters" in rule ? rule.filters : undefined,
			mechanisms: { email: [{ id: "mail@example.org" }] },
		}),
	);
	const { tf, requests } = await setup(t, true, undefined, policies);
	const plan = ["plan", "-input=false", "-no-color"];
	const { stdout } = await tf(...plan);
	assert.match(stdout, /5 to import, 0 to add, 0 to change, 0 to destroy/);
	assert.ok(policies[0] && policies[1]);
	policies[0].name = policies[1].name;
	await assert.rejects(tf(...plan), /Require exactly one/);
	assert.deepEqual([...new Set(requests)], ["GET"]);
});

test("saved domain plans are bound to the selected site", async (t: TestContext): Promise<void> => {
	assert.ok(existsSync("tools/src/main.rs"), "Missing saved plan inspection");
	const { tf } = await setup(t);
	await tf("plan", "-out=candidate.tfplan", "-input=false", "-no-color");
	const { stdout: input } = await tf("show", "-json", "candidate.tfplan");
	function inspect(workspace: string): SpawnSyncReturns<string> {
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

test("Cloudflare fixture rejects requests outside the declared APIs", async (t: TestContext): Promise<void> => {
	const { port, requests } = await serve(t, true);
	const response = await fetch(`http://127.0.0.1:${port}/unregistered`);
	assert.equal(response.headers.get("content-type"), "application/json");
	assert.equal(response.status, 404);
	await response.text();
	assert.deepEqual(requests, ["GET"]);
});
