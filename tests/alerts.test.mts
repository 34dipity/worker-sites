import assert from "node:assert/strict";
import { test } from "node:test";
import rules from "../account/policies.json" with { type: "json" };

test("account alerts preserve five policies and both usage limits", (): void => {
	assert.equal(Object.keys(rules).length, 5);
	assert.equal(
		rules["Worker issues"].type,
		"workers_observability_real_time_issue",
	);
	assert.equal(rules["HTTP DDoS attacks"].type, "dos_attack_l7");
	assert.equal(rules["Universal SSL"].type, "universal_ssl_event_type");
	const limits: ["read" | "written", number][] = [
		["read", 25_000_000_000],
		["written", 50_000_000],
	];
	for (const [name, value] of limits) {
		const rule = rules[`D1 rows ${name}`];
		assert.equal(rule.type, "billing_usage_alert");
		assert.deepEqual(rule.filters, {
			product: [`d1_rows_${name}`],
			limit: [String(value / 2)],
		});
	}
});

test("import keeps the disabled Worker issues notification", (): void => {
	for (const [name, rule] of Object.entries(rules))
		assert.equal(rule.enabled, name !== "Worker issues");
});
