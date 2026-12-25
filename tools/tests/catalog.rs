use serde_json::json;
use std::{fs, process::Command};

#[test]
fn third_site_cannot_compete_with_registered_endpoints() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("catalog");
    fs::create_dir(&path).unwrap();
    fs::copy("../catalog/homepage.json", path.join("homepage.json")).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .arg("catalog")
            .current_dir(dir.path())
            .output()
            .unwrap()
    };
    let third = json!({"repository":"trail","hostname":"trail.example.com","worker":"trail-support","approval":true,"environment":"website-production"});
    let file = path.join("trail.json");
    fs::write(&file, third.to_string()).unwrap();
    let output = run();
    assert_eq!(output.status.code(), Some(0));
    for (key, value) in [
        ("hostname", json!("sakashita.yasunobu.dev")),
        ("worker", json!("yasunobu-homepage")),
        ("repository", json!("../elsewhere")),
        ("environment", json!(null)),
        ("account_id", json!("private")),
        ("hostname", json!("*.example.com")),
    ] {
        let mut bad = third.clone();
        bad[key] = value;
        fs::write(&file, bad.to_string()).unwrap();
        assert!(!run().status.success(), "{key}");
    }
}

#[test]
fn destination_requires_a_registered_workflow_on_main() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("catalog")).unwrap();
    let def = json!({"repository":"trail","hostname":"trail.example.com","worker":"trail-support","approval":false,"environment":"website-production","publication":{"auth":"token","workflow":"website","project":"trail","config":"ci_website"}});
    fs::write(dir.path().join("catalog/trail.json"), def.to_string()).unwrap();
    let run = |repo: &str, workflow: &str, event: &str| {
        Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .current_dir(dir.path())
            .arg("destination")
            .env("GITHUB_REPOSITORY", repo)
            .env("GITHUB_REF", "refs/heads/main")
            .env(
                "GITHUB_WORKFLOW_REF",
                format!("{repo}/.github/workflows/{workflow}.yml@refs/heads/main"),
            )
            .env("GITHUB_EVENT_NAME", event)
            .output()
            .unwrap()
    };
    let good = run("34dipity/trail", "website", "push");
    assert_eq!(good.status.code(), Some(0));
    let output = String::from_utf8(good.stdout).unwrap();
    assert!(output.contains("auth=token\n") && output.contains("worker=trail-support\n"));
    assert!(!run("else/trail", "website", "push").status.success());
    assert!(!run("34dipity/trail", "tests", "push").status.success());
    assert!(
        !run("34dipity/trail", "website", "pull_request")
            .status
            .success()
    );
}

#[test]
fn only_static_sites_keep_their_publication_credentials() {
    let destination = |name: &str, event: &str| {
        let repo = format!("34dipity/{name}");
        let workflow = if name == "yasunobu.dev" {
            "deploy"
        } else {
            "website"
        };
        Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .current_dir("..")
            .arg("destination")
            .env("GITHUB_REPOSITORY", &repo)
            .env("GITHUB_REF", "refs/heads/main")
            .env("GITHUB_EVENT_NAME", event)
            .env(
                "GITHUB_WORKFLOW_REF",
                format!("{repo}/.github/workflows/{workflow}.yml@refs/heads/main"),
            )
            .output()
            .unwrap()
    };
    for (repo, auth, project, config) in [
        ("gymemo", "oidc", "gymemo", "ci_website"),
        (
            "assets-management",
            "token",
            "assets-management",
            "ci_website",
        ),
        ("yasunobu.dev", "token", "yasunobu-dev", "prd"),
    ] {
        let result = destination(repo, "workflow_dispatch");
        assert_eq!(result.status.code(), Some(0));
        let output = String::from_utf8(result.stdout).unwrap();
        for pair in [
            format!("auth={auth}"),
            format!("project={project}"),
            format!("config={config}"),
        ] {
            assert!(output.lines().any(|l| l == pair));
        }
        assert_eq!(destination(repo, "push").status.success(), auth == "token");
    }
    for repo in ["Hellooo", "public-phonebook"] {
        assert!(!destination(repo, "workflow_dispatch").status.success());
    }
}

#[test]
fn catalog_lists_each_domain_configured_environment_and_shared_account_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("catalog");
    fs::create_dir(&path).unwrap();
    for (name, env) in [("zebra", None), ("alpine", Some("production"))] {
        let site = json!({
            "repository":name, "environment":env, "worker":name,
            "hostname":format!("{name}.example.com"), "approval":false
        });
        fs::write(path.join(format!("{name}.json")), site.to_string()).unwrap();
    }
    let out = Command::new(env!("CARGO_BIN_EXE_worker-sites"))
        .arg("catalog")
        .current_dir(dir.path())
        .env_clear()
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "worker-access-alpine\nworker-account-alerts\nworker-site-alpine\nworker-site-zebra\n"
    );
}
