# Import an existing site

One file in [the catalog](../catalog) describes a site.
The filename supplies the workspace suffix.
The repository, hostname, and Worker must match the deployed service.

The `worker-site-<site>` workspace tracks one Custom Domain and requires Workers Scripts Read access.
The `worker-access-<site>` workspace tracks a GitHub environment and the policy that permits deployments from `main`.
It requires GitHub CLI access to the repository and environment.
A site with a null environment has no access workspace.
The `worker-account-alerts` workspace tracks five Public Phonebook notification policies and requires Cloudflare notification read access.
Keep app code, D1 migrations, data imports, and rollback procedures in the app repository.

## Prepare a workspace

Review the catalog and run `mise x -- just check`.
Sign in with `mise x -- terraform login`.
In the [Terraform workspace settings](https://developer.hashicorp.com/terraform/cloud-docs/workspaces/settings), select the intended organization and the `Worker sites` project.
Create or verify the named workspace with local execution and the Terraform version from [mise.toml](../mise.toml).
Turn off automatic applies and global state sharing.
Set `TF_CLOUD_ORGANIZATION` in your shell or in the ignored `mise.local.toml` file.

Use `mise x -- gh auth status` to check the active GitHub account.
Sign in with `mise x -- doppler login` for Cloudflare operations.
Use the `worker-sites` project with separate credentials for each purpose.
Both `prd_domains` and `prd_notifications` require `TF_VAR_account_id` and `CLOUDFLARE_API_TOKEN`.
The `prd_notifications` config also requires `TF_VAR_email`.

Use a token scoped to the intended account and operation.
Keep credentials, account IDs, notification addresses, and Terraform state out of Git.
Restrict access to state because data sources can include other account settings.

## Check registered workspaces

Run `mise x -- just catalog` to list the expected workspaces without signing in.
After configuring access, run `mise x -- just check-live` from the repository root.
The command runs one plan for each domain, each configured GitHub environment, and the shared notification policies.
It uses [`TF_WORKSPACE`](https://developer.hashicorp.com/terraform/language/block/terraform#environment-variables-for-the-cloud-block) to select existing workspaces.
It never applies a plan.

Expect zero imports and no remote changes on every line.
The command stops at the first error, proposed change, or pending import.
Workspaces later in the list remain unchecked.
Review the named workspace with `mise x -- just plan <workspace>` after replacing `<workspace>` with its name.
Resolve the cause and repeat the full check.
Follow the separate import procedure for a site awaiting adoption.

## Check and import

Inspect the homepage environment and its deployment policy.

```sh
mise x -- just plan worker-access-homepage
```

An import plan reports the number of existing resources to record.
An empty plan reports zero.
A missing setting, an unexpected action, or provider drift stops the command.
Confirm the destination and get approval before writing state.

```sh
mise x -- just adopt worker-access-homepage
mise x -- just plan worker-access-homepage
```

The import command generates and checks a fresh plan in a private temporary directory.
It applies the checked file when imports remain and checks the result again.
Expect zero imports and no remote changes.

Review the domain plan and get approval for the domain import.

```sh
mise x -- just plan worker-site-homepage
```

After approval, record the domain and verify the result.

```sh
mise x -- just adopt worker-site-homepage
mise x -- just plan worker-site-homepage
```

Review the account plan for all five notification policies.

```sh
mise x -- just plan worker-account-alerts
```

After approval for all five policies, record the account settings and verify the result.

```sh
mise x -- just adopt worker-account-alerts
mise x -- just plan worker-account-alerts
```

## Recover from a failed check

Confirm the workspace, provider login, and read permissions first.
After an interrupted import, inspect the current state version and lock in the selected project before running the plan again.
Wait for any active operation to finish.
If the plan reports drift, compare the live setting with the catalog or [notification rules](../account/policies.json).
Review any correction in its own pull request before making a remote change.
Keep raw plans and provider diagnostics private.

## Add another site

Copy a matching catalog entry and choose a unique filename, hostname, Worker, and repository environment.
Set `approval` to true for a single required reviewer named `34dipity` with self-review allowed.
Set it to false for an environment without required reviewers.
Preserve the existing administrator bypass policy.
For a different reviewer or review policy, extend the access module and publication checks before importing the environment.
The import command rejects a plan that changes the reviewer.
Run the checks and create the applicable workspaces.
Import the live settings before switching to [shared publication](publish-static-sites.md).

Provisioning a missing domain requires a separate reviewed change.
The domain module accepts `initial_zone_id` for an unused hostname.
The import commands reject creation.
After provisioning, omit the initial zone ID and check the existing connection.
