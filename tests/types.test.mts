import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import { type TestContext, test } from "node:test";

test("reject missing annotations and incorrect return types", (t: TestContext): void => {
	const config = resolve("tests/tsconfig.json");
	assert.ok(existsSync(config), "Missing compiler configuration");
	const dir = mkdtempSync(resolve(tmpdir(), "site-contract-"));
	t.after((): void => rmSync(dir, { force: true, recursive: true }));
	writeFileSync(
		resolve(dir, "tsconfig.json"),
		JSON.stringify({
			extends: config,
			include: ["fixture.mts"],
			compilerOptions: { types: [] },
		}),
	);
	function compile(source: string): string {
		writeFileSync(resolve(dir, "fixture.mts"), source);
		const result = spawnSync(
			"tests/node_modules/.bin/tsc",
			["--project", dir, "--pretty", "false"],
			{ encoding: "utf8" },
		);
		assert.ifError(result.error);
		assert.equal(result.status === 0, result.stdout === "");
		return result.stdout;
	}
	assert.equal(
		compile("export function count(n: number): number { return n; }"),
		"",
	);
	assert.match(
		compile("export function count(n): number { return n; }"),
		/TS7006/,
	);
	assert.match(
		compile("export function count(n: number): string { return n; }"),
		/TS2322/,
	);
	assert.match(
		compile("export function absent(): string { return null; }"),
		/TS2322/,
	);
	writeFileSync(
		resolve(dir, "fixture.mts"),
		"export function count(n: number) { return n; }",
	);
	const lint = spawnSync(
		"biome",
		["lint", "--config-path", resolve("biome.json"), "fixture.mts"],
		{ cwd: dir, encoding: "utf8" },
	);
	assert.ifError(lint.error);
	assert.notEqual(lint.status, 0);
	assert.match(lint.stderr, /useExplicitType/);
});
