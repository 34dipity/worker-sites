terraform {
  required_version = ">= 1.9.0"
  required_providers {
    github = { source = "integrations/github", version = "6.13.0" }
  }
}

variable "site" {
  type = object({
    repository = string, environment = string
    approval   = bool, can_admins_bypass = optional(bool, false)
  })
}
variable "reviewer_id" {
  type = number
  validation {
    condition     = var.site.approval ? try(var.reviewer_id > 0 && var.reviewer_id == floor(var.reviewer_id), false) : var.reviewer_id == null
    error_message = "Supply a reviewer ID for sites that require approval."
  }
}

resource "github_repository_environment" "site" {
  repository          = var.site.repository
  environment         = var.site.environment
  can_admins_bypass   = var.site.can_admins_bypass
  prevent_self_review = false
  dynamic "reviewers" {
    for_each = var.reviewer_id[*]
    content { users = [reviewers.value] }
  }
  deployment_branch_policy {
    protected_branches     = false
    custom_branch_policies = true
  }
  lifecycle { prevent_destroy = true }
}

resource "github_repository_environment_deployment_policy" "main" {
  repository     = var.site.repository
  environment    = github_repository_environment.site.environment
  branch_pattern = "main"
  lifecycle { prevent_destroy = true }
}
