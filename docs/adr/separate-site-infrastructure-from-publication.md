---
date: 2026-12-25
status: proposed
---

# Separate site infrastructure from publication

## Context

The [homepage](https://github.com/34dipity/yasunobu.dev/blob/main/docs/deployment.md) deploys to a Worker without changing its domain.
[Public Phonebook](https://github.com/34dipity/public-phonebook/pull/408) once published code and then failed to update the domain.
Preserve support site approvals.

## Decision

Give each site its own [hosted Terraform workspace](https://developer.hashicorp.com/terraform/cloud-docs/workspaces/settings) with local execution.
Use Terraform for domain connections, publication controls, and monitors.
Keep shared account alerts in separate state.
Fetch credentials at execution time and keep state and plans out of Git.

App repositories build and test their own content.
A shared workflow publishes checked static assets.
Keep database selection, archive retention, and recovery with the app.

## Alternatives

Keeping routes in each deployment saves a state migration but requires domain authority during publication.
One state file would simplify setup but couple unrelated changes and access.

## Consequences

Maintain workspaces and provider versions.
Keep one writer per setting during migration.

## Confirmation

Require an import plan with no remote changes and an empty plan after the next approved deployment.
Check the public content and the existing approval rules.
Reconsider the split if another support site needs custom setup code.
