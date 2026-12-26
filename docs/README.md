# Worker sites

[Import existing settings](import-existing-settings.md) to record a domain, a GitHub environment, or notification policies.
[Publish static sites](publish-static-sites.md) from an app repository.

## Check existing settings

[Configure access](import-existing-settings.md#prepare-a-workspace) before running `mise x -- just check-live`.
The [workspace check](import-existing-settings.md#check-registered-workspaces) compares every registered workspace with its live settings and stops at the first difference or error.
It never applies a plan.

## Architecture decisions

[Separate site infrastructure from publication](adr/separate-site-infrastructure-from-publication.md) defines which changes belong with the app.
[Isolate publication permissions by service](adr/isolate-publication-permissions-by-service.md) explains the workspace boundaries.
[Import existing settings without remote changes](adr/import-existing-settings-without-remote-changes.md) describes the plan checks.
[Publish verified static files from a shared workflow](adr/publish-verified-static-artifacts.md) explains the archive and authentication requirements.
[Verify the site archive before extraction](adr/verify-the-site-archive-before-extraction.md) covers the two files inside the downloaded ZIP archive.
