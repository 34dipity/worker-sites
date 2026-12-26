# Publish a verified static site

The app builds and tests its own pages.
A [reusable workflow](https://docs.github.com/en/actions/how-tos/reuse-automations/reuse-workflows) publishes the archive from the same run.
Keep the deployment trigger, concurrency group, and public acceptance checks in the app repository.

## Choose a publication method

Use the `publication` field in a [site definition](../catalog) to bind the caller to a workflow filename without the `.yml` suffix, a Doppler project, and a config.
Define the GitHub environment and its approval policy in the same file.
Omit `publication` for a scripted Worker.

For pushes or manual dispatches on `main`, use `token` with the [static site workflow](../.github/workflows/publish-static-site.yml).
Store `DOPPLER_TOKEN` in the deployment environment.
[GitHub requires the caller to pass the secret by name](https://docs.github.com/en/actions/how-tos/reuse-automations/reuse-workflows) when the deployment environment holds the value.
The `required` flag checks for the mapping.
The job with the environment receives the value.
Keep the token out of repository and organization secrets.

For manual dispatches with provenance checks, use `attested-oidc` with the [attested site workflow](../.github/workflows/publish-attested-site.yml).
Provide the environment variable `DOPPLER_IDENTITY_ID`.

Both methods read `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN` from the site's Doppler config.
Scope publication credentials to the intended Worker.
Review the provider's identity claims before enabling [OpenID Connect](https://docs.github.com/en/actions/how-tos/secure-your-work/security-harden-deployments/oidc-with-reusable-workflows).

## Check the caller's permitted actions

Before switching publishers or updating a pinned revision, check the [GitHub Actions policy](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/enabling-features-for-your-repository/managing-github-actions-settings-for-a-repository#allowing-select-actions-and-reusable-workflows-to-run) in the app repository.
An empty Terraform plan for the deployment environment doesn't check action permissions.
Run the commands in the app checkout.
Confirm the first command names the intended repository before reading its policy.

```sh
gh repo view --json nameWithOwner
gh api 'repos/{owner}/{repo}/actions/permissions'
```

If `allowed_actions` is `selected`, [read the permitted actions](https://docs.github.com/en/rest/actions/permissions#get-allowed-actions-and-reusable-workflows-for-a-repository).

```sh
gh api 'repos/{owner}/{repo}/actions/permissions/selected-actions'
```

Check `github_owned_allowed`, `verified_allowed`, and `patterns_allowed` when the repository restricts actions.
Compare the policy with every `uses` entry in the caller and the shared workflow at the pinned commit.
The caller needs `actions/upload-artifact` and the publisher needs `actions/download-artifact`.
Stop if Actions is off, you can't verify the policy, or the policy blocks a dependency.
For a missing action, request approval for the reviewed full commit SHA and check the policy again.
Preserve existing restrictions and avoid granting access to every action.

## Prepare the artifact

Use a strict JSON document for `wrangler.jsonc`.
Use the registered Worker name and a compatibility date.
Point `assets.directory` to `./dist` or `./public`.
Include an `index.html` in the asset directory.
Set `workers_dev` and `preview_urls` to false.
Omit routes, bindings, and scripts.

Run the following commands from the directory containing the verified assets and configuration.

```sh
tar --create --file website-candidate.tar dist wrangler.jsonc
sha256sum website-candidate.tar > website-candidate.sha256
```

For an attested site, include the verified dependency inventory as `website-sbom.cdx.json` in the archive and attest the archive from the calling workflow.
Upload the archive and checksum as one artifact.
Place both files at the root of the ZIP archive and omit other entries.
The publisher checks the ZIP digest before reading the two files.
It accepts a site archive up to 128 MiB and a checksum file up to 128 bytes.
Export the upload step's `artifact-id` as the verification job's `artifact` output.

## Call the publisher

Pin the shared workflow to a reviewed commit SHA from the default branch.
Replace `COMMIT_SHA` in the app workflow before committing.

```yaml
publish:
  needs: verify
  if: github.ref == 'refs/heads/main'
  permissions:
    actions: read
    contents: read
  uses: 34dipity/worker-sites/.github/workflows/publish-static-site.yml@COMMIT_SHA
  with:
    artifact: ${{ needs.verify.outputs.artifact }}
  secrets:
    DOPPLER_TOKEN: ${{ secrets.DOPPLER_TOKEN }}
```

For an attested site, select `publish-attested-site.yml`, remove the secrets mapping, and grant `id-token: write` and `attestations: read`.
The caller must run from the registered workflow on `main`.
The publisher checks the live [environment](https://docs.github.com/en/rest/deployments/environments#get-an-environment) and [deployment branch policy](https://docs.github.com/en/rest/deployments/branch-policies#list-deployment-branch-policies) before requesting access and again before fetching credentials.
A changed environment ID stops publication.
If the site requires approval, the publisher checks the [run's approval history](https://docs.github.com/en/rest/actions/workflow-runs#get-the-review-history-for-a-workflow-run) for the registered reviewer and current environment ID.
The attested workflow verifies that the registered caller signed the archive at the source commit.
Both workflows check the archive and run a Wrangler dry run before fetching publication credentials.
A failed check stops publication.

## Verify a deployment

After an approved deployment, run the app's public checks and verify its domain plan.
If a release fails, follow the app's rollback procedure and check the active Worker version.
Keep domain changes out of app recovery.
