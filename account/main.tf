terraform {
  required_version = "~> 1.17.0"
  required_providers {
    cloudflare = { source = "cloudflare/cloudflare", version = "5.30.0" }
  }
}
variable "account_id" {
  type = string
  validation {
    condition     = terraform.workspace == "worker-account-alerts" && can(regex("^[0-9a-f]{32}$", var.account_id))
    error_message = "Select the account workspace and supply its Cloudflare account ID."
  }
}
variable "email" {
  type      = string
  sensitive = true
}
locals {
  live     = { for p in data.cloudflare_notification_policies.live.result : p.name => p if contains(keys(local.policies), p.name) }
  policies = { for name, rule in jsondecode(file("${path.module}/policies.json")) : "Public Phonebook ${name}" => rule }
}
data "cloudflare_notification_policies" "live" {
  account_id = var.account_id
  lifecycle {
    postcondition {
      condition = alltrue([for name, rule in local.policies :
        length([for p in self.result : p if p.name == name]) == 1 && anytrue([
          for p in self.result : p.name == name && p.alert_type == rule.type && try(one(p.mechanisms.email).id == var.email, false)
        ])
      ])
      error_message = "Require exactly one matching notification per policy."
    }
  }
}
resource "cloudflare_notification_policy" "account" {
  for_each    = local.policies
  account_id  = var.account_id
  name        = each.key
  alert_type  = each.value.type
  description = each.value.description
  enabled     = each.value.enabled
  filters     = try(each.value.filters, null)
  mechanisms  = { email = local.live[each.key].mechanisms.email }
  lifecycle { prevent_destroy = true }
}
import {
  for_each = local.policies
  to       = cloudflare_notification_policy.account[each.key]
  id       = "${var.account_id}/${local.live[each.key].id}"
}
