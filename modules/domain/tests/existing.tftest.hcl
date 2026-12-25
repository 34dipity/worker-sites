mock_provider "cloudflare" {}

variables {
  connections = [{
    id      = "existing", hostname = "docs.example.com", service = "docs"
    enabled = true, previews_enabled = false, zone_id = "site-zone"
  }]
  account_id = "example-account"
  site       = { hostname = "docs.example.com", worker = "docs" }
}

run "preserve_connection" {
  command = plan
  assert {
    condition     = output.import_id == "example-account/existing" && cloudflare_workers_custom_domain.site.service == "docs" && cloudflare_workers_custom_domain.site.hostname == "docs.example.com" && cloudflare_workers_custom_domain.site.zone_id == "site-zone"
    error_message = "Preserve the existing Worker and zone."
  }
}

run "reject_misdirected_domain" {
  command = plan
  variables {
    site = { hostname = "docs.example.com", worker = "other" }
  }
  expect_failures = [var.connections]
}

run "reject_missing_domain" {
  command = plan
  variables {
    connections = []
  }
  expect_failures = [var.connections]
}

run "reject_disabled_domain" {
  command = plan
  variables {
    connections = [{
      id      = "existing", hostname = "docs.example.com", service = "docs"
      enabled = false, previews_enabled = true, zone_id = "site-zone"
    }]
  }
  expect_failures = [var.connections]
}
