import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";

function site(name) {
	const path = new URL(`../catalog/${name}.json`, import.meta.url);
	assert.ok(existsSync(path), `Missing site definition for ${name}`);
	return JSON.parse(readFileSync(path, "utf8"));
}

test("homepage preserves the existing domain and deployment boundary", () => {
	const homepage = site("homepage");
	assert.equal(homepage.repository, "yasunobu.dev");
	assert.equal(homepage.worker, "yasunobu-homepage");
	assert.equal(homepage.hostname, "sakashita.yasunobu.dev");
	assert.equal(homepage.environment, "production");
	assert.equal(homepage.approval, false);
});
