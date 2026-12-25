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
