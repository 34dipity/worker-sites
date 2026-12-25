import assert from "node:assert/strict";
import { type SpawnSyncReturns, spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { test } from "node:test";

function plans(root: string, fixture: string, passed: number): string {
	const path = new URL(`../${root}/`, import.meta.url);
	assert.ok(
		existsSync(new URL("main.tf", path)),
		`Missing configuration in ${root}`,
	);
	const result = spawnSync(
		"terraform",
		["test", "-no-color", `-filter=tests/${fixture}.tftest.hcl`],
		{ cwd: path, encoding: "utf8" },
	);
	assert.ifError(result.error);
	assert.equal(result.status, 0, result.stdout + result.stderr);
	assert.ok(
		result.stdout.includes(`${passed} passed, 0 failed`),
		result.stdout,
	);
	return result.stdout;
}

test("domain requires one matching active Worker", (): void => {
	const report = plans("modules/domain", "existing", 4);
	assert.match(report, /preserve_connection/);
});

test("publication preserves review policy and restricts deployments to main", (): void => {
	plans("modules/publication", "protection", 3);
});

test("access workspaces select only sites with a deployment environment", (): void => {
	assert.ok(existsSync("access/main.tf"), "Missing publication root");
	function lint(site: string): SpawnSyncReturns<string> {
		const result = spawnSync("tflint", ["--chdir=access", "--no-color"], {
			encoding: "utf8",
			env: { ...process.env, TF_WORKSPACE: `worker-access-${site}` },
		});
		assert.ifError(result.error);
		return result;
	}
	for (const site of [
		"homepage",
		"gymemo",
		"assets-management",
		"public-phonebook",
	]) {
		const r = lint(site);
		assert.equal(r.status, 0, r.stdout + r.stderr);
	}
	const excluded = lint("hellooo");
	assert.notEqual(excluded.status, 0);
	assert.match(excluded.stdout + excluded.stderr, /Invalid index/);
});

test("monitor the directory pages and app feed at three minute intervals", (): void => {
	plans("sites/uptime", "pages", 2);
});
