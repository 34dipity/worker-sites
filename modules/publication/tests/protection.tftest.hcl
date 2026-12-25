mock_provider "github" {}
variables {
  site        = { repository = "docs", environment = "web", approval = true }
  reviewer_id = 321
}
run "requires_review" {
  command = plan
  assert {
    condition     = one(github_repository_environment.site.reviewers).users == toset([321]) && !github_repository_environment.site.can_admins_bypass && !github_repository_environment.site.prevent_self_review
    error_message = "Keep the selected reviewer and block bypass."
  }
  assert {
    condition     = one(github_repository_environment.site.deployment_branch_policy).custom_branch_policies && !one(github_repository_environment.site.deployment_branch_policy).protected_branches && github_repository_environment_deployment_policy.main.branch_pattern == "main"
    error_message = "Restrict publication to the main branch."
  }
}
run "publishes_without_review" {
  command = plan
  variables {
    site        = { repository = "docs", environment = "web", approval = false }
    reviewer_id = null
  }
  assert {
    condition     = length(github_repository_environment.site.reviewers) == 0 && !github_repository_environment.site.can_admins_bypass
    error_message = "Keep the existing automatic publication policy."
  }
}
run "reject_missing_reviewer" {
  command = plan
  variables {
    reviewer_id = null
  }
  expect_failures = [var.reviewer_id]
}
