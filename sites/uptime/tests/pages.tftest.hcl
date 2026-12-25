mock_provider "betteruptime" {
  mock_data "betteruptime_monitor" {
    defaults = { id = "321", monitor_type = "keyword", auth_username = "", auth_password = "", request_body = "", request_headers = [] }
  }
}
override_resource {
  target = betteruptime_monitor.page
}
variables {
  team = "Example"
}

run "check_public_pages" {
  command = plan
  assert {
    condition = (
      length(betteruptime_monitor.page) == 3 &&
      betteruptime_monitor.page["top"].url == "https://www.dial.page/" &&
      betteruptime_monitor.page["top"].required_keyword == "電話番号をさがす" &&
      betteruptime_monitor.page["search"].url == "https://www.dial.page/?q=%E6%9D%B1%E4%BA%AC%E9%83%BD%E5%BA%81" &&
      betteruptime_monitor.page["search"].required_keyword == "03-5321-1111" &&
      betteruptime_monitor.page["datasets"].url == "https://www.dial.page/api/datasets" &&
      betteruptime_monitor.page["datasets"].required_keyword == "public-phonebook-directory/1" &&
      alltrue([for page in betteruptime_monitor.page : page.monitor_type == "keyword" && page.check_frequency == 180 && page.email])
    )
    error_message = "Preserve the three keyword checks and the notification interval."
  }
}

run "reject_missing_team" {
  command = plan
  variables {
    team = ""
  }
  expect_failures = [var.team]
}
