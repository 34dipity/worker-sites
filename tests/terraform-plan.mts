import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import * as fs from "node:fs";
import { tmpdir } from "node:os";
import { resolve } from "node:path";
import type { TestContext } from "node:test";
import { promisify } from "node:util";
import { type Policy, serve } from "./cloudflare-api.mts";

type TerraformResult = { stdout: string; stderr: string };
type Fixture = {
	tf: (...args: string[]) => Promise<TerraformResult>;
	requests: string[];
};
export async function setup(
	t: TestContext,
	exists: boolean = true,
	zone?: string,
	policies?: Policy[],
): Promise<Fixture> {
	const root = policies ? "account" : "sites";
	assert.ok(
		fs.existsSync(`${root}/main.tf`),
		`Missing Terraform root for ${root}`,
	);
	const dir = fs.mkdtempSync(resolve(tmpdir(), "worker-plan-"));
	t.after((): void => fs.rmSync(dir, { force: true, recursive: true }));
	const { account, port, requests } = await serve(t, exists, policies);
	for (const name of ["catalog", "modules"])
		fs.symlinkSync(resolve(name), resolve(dir, name));
	const cwd = resolve(dir, root);
	fs.mkdirSync(cwd);
	for (const file of ["main.tf", ".terraform.lock.hcl"])
		fs.copyFileSync(`${root}/${file}`, resolve(cwd, file));
	if (policies)
		fs.copyFileSync("account/policies.json", resolve(cwd, "policies.json"));
	fs.writeFileSync(
		resolve(cwd, "fixture.tf"),
		`provider "cloudflare" { base_url = "http://127.0.0.1:${port}/" }`,
	);
	const tf = (...args: string[]): Promise<TerraformResult> =>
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
