terraform {
  required_version = "~> 1.17.0"
  required_providers {
    betteruptime = { source = "BetterStackHQ/better-uptime", version = "0.22.6" }
  }
}

variable "team" {
  type = string
  validation {
    condition     = trimspace(var.team) != ""
    error_message = "Supply the existing Better Stack team name."
  }
}

locals {
  hostname = jsondecode(file("${path.module}/../../catalog/public-phonebook.json")).hostname
  pages = {
    top      = { name = "top page", path = "/", keyword = "電話番号をさがす" }
    search   = { name = "search", path = "/?q=${urlencode("東京都庁")}", keyword = "03-5321-1111" }
    datasets = { name = "app data index", path = "/api/datasets", keyword = "public-phonebook-directory/1" }
  }
}

data "betteruptime_monitor" "live" {
  for_each = local.pages
  url      = "https://${local.hostname}${each.value.path}"

  lifecycle {
    postcondition {
      condition = (
        can(regex("^[1-9][0-9]*$", self.id)) && self.monitor_type == "keyword" &&
        alltrue([for s in [self.auth_username, self.auth_password, self.request_body] : s == null || s == ""]) &&
        length(coalesce(self.request_headers, [])) == 0
      )
      error_message = "Import a public keyword monitor with no credentials, custom headers, or request body."
    }
  }
}

resource "betteruptime_monitor" "page" {
  for_each           = local.pages
  team_name          = var.team
  pronounceable_name = "Public Phonebook ${each.value.name}"
  monitor_type       = "keyword"
  url                = data.betteruptime_monitor.live[each.key].url
  required_keyword   = each.value.keyword
  check_frequency    = 180
  email              = true

  lifecycle {
    prevent_destroy = true
  }
}

import {
  for_each = local.pages
  to       = betteruptime_monitor.page[each.key]
  id       = data.betteruptime_monitor.live[each.key].id
}
