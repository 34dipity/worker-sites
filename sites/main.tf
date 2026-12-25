terraform {
  required_version = "~> 1.17.0"
  required_providers {
    cloudflare = { source = "cloudflare/cloudflare", version = "5.30.0" }
  }
}

variable "account_id" {
  type = string
  validation {
    condition     = can(regex("^[0-9a-f]{32}$", var.account_id))
    error_message = "Provide a Cloudflare account ID before querying domains."
  }
}

locals {
  sites = {
    for filename in fileset("${path.module}/../catalog", "*.json") :
    "worker-site-${trimsuffix(filename, ".json")}" => jsondecode(file("${path.module}/../catalog/${filename}"))
  }
  site = local.sites[terraform.workspace]
}

data "cloudflare_workers_custom_domains" "live" {
  account_id = var.account_id
  hostname   = local.site.hostname
}

module "domain" {
  source      = "../modules/domain"
  site        = local.site
  account_id  = var.account_id
  connections = data.cloudflare_workers_custom_domains.live.result
}

import {
  to = module.domain.cloudflare_workers_custom_domain.site
  id = module.domain.import_id
}
