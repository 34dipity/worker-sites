use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

fn fixture() -> (tempfile::TempDir, Command, Value, Value) {
    let tmp = tempfile::tempdir().unwrap();
    let gh = tmp.path().join("gh");
    fs::write(&gh,r#"#!/bin/sh
case "$4" in
repos/34dipity/gymemo/environments/website-production) printf '%s' "$PROTECTION";;
repos/34dipity/gymemo/environments/website-production/deployment-branch-policies) printf '%s' "$RULES";;
repos/34dipity/gymemo/actions/runs/42/approvals) printf '%s' "$HISTORY";;
*) exit 2;;
esac
"#).unwrap();
    fs::set_permissions(gh, fs::Permissions::from_mode(0o700)).unwrap();
    let env = json!({"id":7,"name":"website-production","can_admins_bypass":false,"deployment_branch_policy":{"custom_branch_policies":true,"protected_branches":false},"protection_rules":[{"type":"required_reviewers","prevent_self_review":false,"reviewers":[{"type":"User","reviewer":{"login":"34dipity"}}]}]});
    let branch = json!({"total_count":1,"branch_policies":[{"name":"main","type":"branch"}]});
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_worker-sites"));
    cmd.current_dir("..")
        .env_clear()
        .env("PATH", tmp.path())
        .env("GITHUB_REPOSITORY", "34dipity/gymemo")
        .arg("check-access");
    (tmp, cmd, env, branch)
}

#[test]
fn publication_requires_the_registered_live_reviewer_and_main_policy() {
    let (_dir, mut cmd, env, branch) = fixture();
    let mut check = |e: &Value, b: &Value| {
        cmd.env("PROTECTION", e.to_string())
            .env("RULES", b.to_string())
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(check(&env, &branch));
    for (path, v) in [
        ("/name", json!("other")),
        ("/can_admins_bypass", json!(true)),
        ("/protection_rules", json!([])),
        (
            "/protection_rules/0/reviewers/0/reviewer/login",
            json!("other"),
        ),
    ] {
        let mut bad = env.clone();
        *bad.pointer_mut(path).unwrap() = v;
        assert!(!check(&bad, &branch));
    }
    assert!(!check(
        &env,
        &json!({"total_count":1,"branch_policies":[{"name":"main","type":"tag"}]})
    ));
}

#[test]
fn approval_covers_the_current_workflow_run_and_environment() {
    let (_dir, mut cmd, env, branch) = fixture();
    cmd.env("PROTECTION", env.to_string())
        .env("RULES", branch.to_string());
    let before = cmd.output().unwrap();
    assert!(before.status.success());
    assert_eq!(before.stdout, b"environment_id=7\n");
    cmd.args(["--admitted", "7"]).env("GITHUB_RUN_ID", "42");
    let reviews = json!([{"state":"approved","user":{"login":"34dipity"},"environments":[{"id":7,"name":"website-production"}]}]);
    let mut check = |v: &Value| {
        cmd.env("HISTORY", v.to_string())
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(check(&reviews));
    assert!(!check(&json!([])));
    for (key, value) in [
        ("/0/state", json!("rejected")),
        ("/0/user/login", json!("other")),
        ("/0/environments/0/id", json!(8)),
        ("/0/environments/0/name", json!("other")),
    ] {
        let mut wrong = reviews.clone();
        *wrong.pointer_mut(key).unwrap() = value;
        assert!(!check(&wrong));
    }
    let mut recreated = env;
    recreated["id"] = json!(8);
    let mut changed = reviews;
    changed[0]["environments"][0]["id"] = json!(8);
    assert!(
        !cmd.env("PROTECTION", recreated.to_string())
            .env("HISTORY", changed.to_string())
            .output()
            .unwrap()
            .status
            .success()
    );
}
