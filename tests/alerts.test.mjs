import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";

test("account alerts preserve five policies and both usage limits", () => {
	const path = "account/policies.json";
	assert.ok(existsSync(path), "Missing account policies");
	const rules = JSON.parse(readFileSync(path, "utf8"));
	assert.equal(Object.keys(rules).length, 5);
	assert.equal(
		rules["Worker issues"].type,
		"workers_observability_real_time_issue",
	);
	assert.equal(rules["HTTP DDoS attacks"].type, "dos_attack_l7");
	assert.equal(rules["Universal SSL"].type, "universal_ssl_event_type");
	for (const [name, value] of [
		["read", 25_000_000_000],
		["written", 50_000_000],
	]) {
		const rule = rules[`D1 rows ${name}`];
		assert.equal(rule.type, "billing_usage_alert");
		assert.deepEqual(rule.filters, {
			product: [`d1_rows_${name}`],
			limit: [String(value / 2)],
		});
	}
});

test("import keeps the disabled Worker issues notification", () => {
	const rules = JSON.parse(readFileSync("account/policies.json", "utf8"));
	for (const [name, rule] of Object.entries(rules))
		assert.equal(rule.enabled, name !== "Worker issues");
});
