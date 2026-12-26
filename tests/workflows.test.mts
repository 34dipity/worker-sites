import assert from "node:assert/strict";
import { type SpawnSyncReturns, spawnSync } from "node:child_process";
import { test } from "node:test";

test("the offline workflow check rejects a pipeline that hides a failed command", () => {
	const plan = spawnSync("just", ["--dry-run", "check"], { encoding: "utf8" });
	assert.equal(plan.status, 0);
	assert.match(plan.stderr, /^arbitre --no-online$/mu);
	const input = `on: push
permissions: {}
concurrency:
  group: workflow-test
  cancel-in-progress: true
jobs:
  verify:
    runs-on: ubuntu-latest
    timeout-minutes: 1
    steps:
      - run: find . -name check | sort
`;
	const lint = (source: string): SpawnSyncReturns<string> =>
		spawnSync("arbitre", ["--no-online", "-"], {
			input: source,
			encoding: "utf8",
		});
	const rejected = lint(input);
	assert.equal(rejected.status, 1);
	assert.match(rejected.stdout + rejected.stderr, /pipeline-without-pipefail/u);
	const accepted = lint(input.replace("- run:", "- shell: bash\n        run:"));
	assert.equal(accepted.status, 0, accepted.stdout + accepted.stderr);
});
