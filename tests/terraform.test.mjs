import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { test } from "node:test";

function plans(root, fixture, passed) {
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

test("domain requires one matching active Worker", () => {
	const report = plans("modules/domain", "existing", 4);
	assert.match(report, /preserve_connection/);
});

test("publication preserves review policy and restricts deployments to main", () => {
	plans("modules/publication", "protection", 3);
});
