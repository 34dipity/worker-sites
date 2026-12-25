---
date: 2026-12-25
status: proposed
---

# Import existing settings without remote changes

## Context

A notification in production differs from the app defaults.
An [import](https://developer.hashicorp.com/terraform/language/block/import) can also propose an update.
Preserve the current settings during adoption.

## Decision

Make inspection read-only.
For an explicit import, create a fresh [saved plan](https://developer.hashicorp.com/terraform/cli/commands/apply) in a private temporary directory.
Check every address and action for the selected workspace.
Reject changes to remote resources.
Apply the file that passed validation and require an empty follow-up plan.

## Alternatives

Manual review avoids maintaining a helper but another plan could contain different actions.
Importing objects individually requires operators to match provider identifiers by hand.

## Consequences

Operators need Rust and Terraform.
Protect local files and provider output because [plan data](https://developer.hashicorp.com/terraform/cli/commands/show) can expose credentials.
Review provisioning and repairs outside the import command.

## Confirmation

Exercise missing objects, extra objects, replacements, and incomplete plans.
Test a real provider with a local endpoint.
Review the gate when Terraform changes its plan format.
