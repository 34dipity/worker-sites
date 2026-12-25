use serde_json::json;
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn checks_registered_workspaces_without_applying_any_plan() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    for name in ["account", "catalog", "sites"] {
        fs::create_dir(dir.join(name)).unwrap();
    }
    fs::write(dir.join("account/policies.json"), r#"{"Usage":{}}"#).unwrap();
    let site = json!({"worker":"trail", "hostname":"trail.example.com",
        "repository":"trail", "approval":false, "environment":null});
    fs::write(dir.join("catalog/trail.json"), site.to_string()).unwrap();
    let fake = |name: &str, body: &str| {
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    };
    let forward = r#"while [ "$1" != -- ]; do shift; done; shift; exec "$@""#;
    fake("doppler", forward);
    fake(
        "terraform",
        r#"case "$1" in
        init) echo "$TF_WORKSPACE" >> "$HOME/visited" ;;
        plan) : > "$5" ;;
        show) /bin/cat "$HOME/$TF_WORKSPACE" ;;
        *) : > "$HOME/unexpected"; exit 1 ;;
    esac"#,
    );
    let plan = |address: &str| {
        json!({
            "format_version":"1.2","complete":true,"errored":false,"applyable":false,
            "resource_changes":[{"address":address,"mode":"managed","change":{
                "actions":["no-op"],"after":{"hostname":"trail.example.com","service":"trail"}
            }}]
        })
    };
    let site = plan("module.domain.cloudflare_workers_custom_domain.site");
    fs::write(dir.join("worker-site-trail"), site.to_string()).unwrap();
    let mut account = plan(r#"cloudflare_notification_policy.account["Public Phonebook Usage"]"#);
    let run = |data: &serde_json::Value, success: bool, visited: &str| {
        fs::write(dir.join("worker-account-alerts"), data.to_string()).unwrap();
        fs::write(dir.join("visited"), "").unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .arg("check-live")
            .current_dir(dir)
            .env_clear()
            .env("PATH", dir)
            .env("HOME", dir)
            .env("TF_CLOUD_ORGANIZATION", "example")
            .output()
            .unwrap();
        let err = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.success(), success, "{err}");
        assert!(success || err.contains("worker-account-alerts"));
        assert!(!err.contains("private-diagnostic"));
        assert!(!String::from_utf8_lossy(&out.stdout).contains("private-diagnostic"));
        assert_eq!(fs::read_to_string(dir.join("visited")).unwrap(), visited);
        assert!(!dir.join("unexpected").exists());
    };
    run(&account, true, "worker-account-alerts\nworker-site-trail\n");
    fake("doppler", "echo private-diagnostic >&2; exit 1");
    run(&account, false, "worker-account-alerts\n");
    fake("doppler", forward);
    account["applyable"] = json!(true);
    account["resource_changes"][0]["change"]["importing"] = json!({"id":"pending"});
    run(&account, false, "worker-account-alerts\n");
    account["resource_changes"][0]["change"] = json!({"actions":["delete"]});
    run(&account, false, "worker-account-alerts\n");
}
