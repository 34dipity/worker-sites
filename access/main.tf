terraform {
  required_version = "~> 1.17.0"
  required_providers {
    github = { source = "integrations/github", version = "6.13.0" }
  }
}

provider "github" {
  owner = local.publisher
}
locals {
  publisher = "34dipity"
  sites = {
    for filename in fileset("${path.module}/../catalog", "*.json") :
    "worker-access-${trimsuffix(filename, ".json")}" => jsondecode(file("${path.module}/../catalog/${filename}"))
  }
  site           = { for name, site in local.sites : name => site if site.environment != null }[terraform.workspace]
  environment_id = "${local.site.repository}:${data.github_repository_environment_deployment_policies.live.environment}"
}

variable "policy_id" {
  type = number
  validation {
    condition     = var.policy_id > 0 && floor(var.policy_id) == var.policy_id
    error_message = "Supply the deployment policy ID for the main branch."
  }
}

data "github_user" "reviewer" {
  count    = local.site.approval ? 1 : 0
  username = local.publisher
}

data "github_repository_environment_deployment_policies" "live" {
  repository  = local.site.repository
  environment = local.site.environment
  lifecycle {
    postcondition {
      condition     = length(self.policies) == 1 && alltrue([for rule in self.policies : rule.type == "branch" && rule.pattern == "main"])
      error_message = "Require a single deployment policy for the main branch."
    }
  }
}

module "publication" {
  source      = "../modules/publication"
  site        = local.site
  reviewer_id = one(data.github_user.reviewer[*].id)
}

import {
  to = module.publication.github_repository_environment.site
  id = local.environment_id
}

import {
  to = module.publication.github_repository_environment_deployment_policy.main
  id = "${local.environment_id}:${var.policy_id}"
}
