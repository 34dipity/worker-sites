terraform {
  required_version = ">= 1.9.0"
  required_providers {
    cloudflare = { source = "cloudflare/cloudflare", version = "5.30.0" }
  }
}

variable "account_id" { type = string }
variable "site" {
  type = object({ hostname = string, worker = string })
}
variable "connections" {
  type = list(object({
    id      = string, hostname = string, service = string, zone_id = string
    enabled = bool, previews_enabled = bool
  }))
  validation {
    condition = length(var.connections) == 1 && alltrue([
      for c in var.connections : c.enabled && c.hostname == var.site.hostname &&
      c.service == var.site.worker && length(c.id) > 0 && length(c.zone_id) > 0
    ])
    error_message = "Require one active connection to the expected Worker."
  }
}
locals {
  live = one(var.connections)
}
resource "cloudflare_workers_custom_domain" "site" {
  account_id       = var.account_id
  hostname         = var.site.hostname
  service          = var.site.worker
  zone_id          = local.live.zone_id
  enabled          = local.live.enabled
  previews_enabled = local.live.previews_enabled
  lifecycle {
    prevent_destroy = true
  }
}
output "import_id" {
  value = "${var.account_id}/${local.live.id}"
}
