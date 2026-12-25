---
date: 2026-12-25
status: proposed
---

# Publish verified static files from a shared workflow

## Context

Two support sites and the homepage use Wrangler.
Gymemo also requires a [provenance check](https://cli.github.com/manual/gh_attestation_verify) and federated credentials.
An app build can run scripts that should have no publication credentials.

## Decision

Build and test in each app.
Pass one artifact ID to a [reusable workflow](https://docs.github.com/actions/how-tos/reuse-automations/reuse-workflows).
Select the caller's environment and login method from the catalog at the [workflow revision](https://docs.github.com/actions/reference/workflows-and-actions/contexts#job-context).
Check the archive, configuration, and required provenance before fetching credentials.
Deploy static files with a shared Wrangler installation.
Keep app acceptance tests in the caller.

## Alternatives

A shared action in each publication job would preserve local setup but leave credential order and installation policy to each caller.

## Consequences

Each consumer pins and updates the workflow revision.
Database bindings and scripted Workers need their own release procedures.

## Confirmation

Reject unknown callers, conflicting routes, and unsafe archives.
Rehearse a third support site without editing the workflow.
Revisit the boundary if another site requires server code.
