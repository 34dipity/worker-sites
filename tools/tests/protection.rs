use serde_json::{Value, json};
use std::{fs, os::unix::fs::PermissionsExt, process::Command};
#[test]
fn publication_requires_the_registered_live_reviewer_and_main_policy() {
    let tmp = tempfile::tempdir().unwrap();
    let gh = tmp.path().join("gh");
    fs::write(&gh,r#"#!/bin/sh
case "$4" in
repos/34dipity/gymemo/environments/website-production) printf '%s' "$PROTECTION";;
repos/34dipity/gymemo/environments/website-production/deployment-branch-policies) printf '%s' "$RULES";;
*) exit 2;;
esac
"#).unwrap();
    fs::set_permissions(gh, fs::Permissions::from_mode(0o700)).unwrap();
    let env = json!({"id":7,"name":"website-production","can_admins_bypass":false,"deployment_branch_policy":{"custom_branch_policies":true,"protected_branches":false},"protection_rules":[{"type":"required_reviewers","prevent_self_review":false,"reviewers":[{"type":"User","reviewer":{"login":"34dipity"}}]}]});
    let branch = json!({"total_count":1,"branch_policies":[{"name":"main","type":"branch"}]});
    let check = |e: &Value, b: &Value| {
        Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .current_dir("..")
            .env_clear()
            .env("PATH", tmp.path())
            .env("GITHUB_REPOSITORY", "34dipity/gymemo")
            .env("PROTECTION", e.to_string())
            .env("RULES", b.to_string())
            .arg("check-access")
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
