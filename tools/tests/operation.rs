use std::{fs, process::Command};
#[test]
fn plan_fails_closed_before_requesting_provider_credentials() {
    let dir = tempfile::tempdir().unwrap();
    let run = |target: &str, organization: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .current_dir("..")
            .env_clear()
            .env("PATH", dir.path())
            .env("HOME", dir.path())
            .env("TMPDIR", dir.path())
            .env("TF_CLOUD_ORGANIZATION", organization)
            .args(["plan", target])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        String::from_utf8(out.stderr).unwrap()
    };
    assert!(run("worker-account-alerts", "").contains("TF_CLOUD_ORGANIZATION"));
    assert!(run("worker-site-missing", "example").contains("Unregistered site"));
    assert!(run("worker-site-homepage", "example").contains("terraform init"));
}

#[test]
fn access_rejects_sites_without_github_environments() {
    let run = |workspace: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .current_dir("..")
            .env_clear()
            .args(["plan", workspace])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        String::from_utf8(out.stderr).unwrap()
    };
    assert_eq!(
        run("worker-access-hellooo").trim(),
        "Error: No deployment environment"
    );
    assert!(run("worker-access-homepage").contains("TF_CLOUD_ORGANIZATION"));
}

#[test]
fn uptime_plans_use_the_public_phonebook_workspace() {
    let run = |workspace: &str| {
        let out = Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .current_dir("..")
            .env_clear()
            .args(["plan", workspace])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        String::from_utf8(out.stderr).unwrap()
    };
    assert!(run("worker-uptime-public-phonebook").contains("TF_CLOUD_ORGANIZATION"));
    assert!(run("worker-uptime-homepage").contains("Unrecognized workspace"));
    assert_eq!(
        fs::read_to_string("../sites/uptime/cloud.tf").unwrap(),
        fs::read_to_string("../account/cloud.tf").unwrap()
    );
}

#[test]
fn require_three_public_monitors_in_the_selected_team() {
    use serde_json::{Value, json};
    use std::{io::Write, process::Stdio};
    let accepts = |plan: &Value| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .current_dir("..")
            .env_clear()
            .args(["inspect", "worker-uptime-public-phonebook"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(plan.to_string().as_bytes())
            .unwrap();
        child.wait().unwrap().success()
    };
    let pages = [
        ("top", "/", "top page"),
        (
            "search",
            "/?q=%E6%9D%B1%E4%BA%AC%E9%83%BD%E5%BA%81",
            "search",
        ),
        ("datasets", "/api/datasets", "app data index"),
    ];
    let rows:Vec<_>=pages.iter().enumerate().map(|(n,(key,path,title))|json!({
        "address":format!("betteruptime_monitor.page[\"{key}\"]"), "mode":"managed",
        "change":{"actions":["no-op"], "importing":{"id":(n+1).to_string()},
        "after":{"id":(n+1).to_string(), "url":format!("https://www.dial.page{path}"), "pronounceable_name":format!("Public Phonebook {title}"), "monitor_type":"keyword", "team_name":"Example","email":true,"check_frequency":180}}
    })).collect();
    let plan = json!({"format_version":"1.2","complete":true,"errored":false,"applyable":true,"variables":{"team":{"value":"Example"}},"resource_changes":rows});
    assert!(accepts(&plan));
    for field in [
        "url",
        "pronounceable_name",
        "team_name",
        "monitor_type",
        "auth_password",
        "id",
    ] {
        let mut wrong = plan.clone();
        wrong["resource_changes"][0]["change"]["after"][field] = json!("another");
        assert!(!accepts(&wrong));
    }
}
