---
date: 2026-12-25
status: proposed
---

# Isolate publication permissions by service

## Context

[GitHub environments](https://docs.github.com/actions/reference/workflows-and-actions/deployments-and-environments) control access to deployment credentials.
Gymemo requires approval.
Assets Management publishes from the same branch without a reviewer.
Cloudflare domain access varies independently.

## Decision

Use separate [workspaces](https://developer.hashicorp.com/terraform/cloud-docs/workspaces/settings) for each site's domain and GitHub environment.
Read both configurations from one site definition.
Keep service monitors and account alerts in separate workspaces.
Run plans locally with credentials for the selected provider.
Keep imports separate from creation.

## Alternatives

One workspace per site would reduce setup but require every provider credential for a domain check.
Manual configuration would leave approval changes outside review.

## Consequences

Operators initialize more workspaces.
A failed provider login leaves other checks available.
State can contain private contact details.

## Confirmation

Compare reviewers, bypass permissions, and deployment branches before importing each environment.
Require a plan with no remote changes.
Reconsider the split if a release needs an atomic change across providers.
