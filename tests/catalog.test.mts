import assert from "node:assert/strict";
import { test } from "node:test";
import assets from "../catalog/assets-management.json" with { type: "json" };
import gymemo from "../catalog/gymemo.json" with { type: "json" };
import hellooo from "../catalog/hellooo.json" with { type: "json" };
import homepage from "../catalog/homepage.json" with { type: "json" };
import phonebook from "../catalog/public-phonebook.json" with { type: "json" };

test("homepage preserves the existing domain and deployment boundary", (): void => {
	assert.equal(homepage.repository, "yasunobu.dev");
	assert.equal(homepage.worker, "yasunobu-homepage");
	assert.equal(homepage.hostname, "sakashita.yasunobu.dev");
	assert.equal(homepage.environment, "production");
	assert.equal(homepage.approval, false);
});

test("existing sites retain distinct Workers and approvals", (): void => {
	const sites = {
		"assets-management": assets,
		gymemo,
		hellooo,
		"public-phonebook": phonebook,
	};
	const contracts: [string, string, string, string | null, boolean][] = [
		[
			"gymemo",
			"gymemo-support",
			"gymemo.yasunobu.dev",
			"website-production",
			true,
		],
		[
			"assets-management",
			"assets-management-support",
			"assets-management.yasunobu.dev",
			"website-production",
			false,
		],
		[
			"public-phonebook",
			"dial-production",
			"www.dial.page",
			"production",
			true,
		],
		["Hellooo", "hellooo", "www.hellooo.email", null, false],
	];
	for (const [
		repository,
		worker,
		hostname,
		environment,
		approval,
	] of contracts) {
		const current = Object.values(sites).find(
			(site: (typeof sites)[keyof typeof sites]): boolean =>
				site.repository === repository,
		);
		assert.ok(current);
		assert.deepEqual(
			[
				current.repository,
				current.worker,
				current.hostname,
				current.environment,
				current.approval,
			],
			[repository, worker, hostname, environment, approval],
		);
	}
});
