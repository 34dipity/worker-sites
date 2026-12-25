use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::env::var;

fn read(path: &str) -> Result<Value> {
    Ok(serde_json::from_str(&super::run::gh(&[
        "api",
        "--hostname",
        "github.com",
        path,
    ])?)?)
}

pub fn check(admitted: Option<u64>) -> Result<()> {
    let repo = var("GITHUB_REPOSITORY")?;
    let site = super::catalog()?
        .publishers
        .remove(&repo)
        .context("Unknown publisher")?;
    let name = site.environment.context("Missing environment")?;
    let path = format!("repos/{repo}/environments/{name}");
    let live = read(&path)?;
    let id = live["id"].as_u64().context("Missing environment ID")?;
    ensure!(
        live["name"] == name
            && id > 0
            && live["can_admins_bypass"] == site.can_admins_bypass
            && live["deployment_branch_policy"]["custom_branch_policies"] == true
            && live["deployment_branch_policy"]["protected_branches"] == false,
        "Unexpected environment protection"
    );
    let reviewers: Vec<_> = live["protection_rules"]
        .as_array()
        .context("Missing protection rules")?
        .iter()
        .filter(|r| r["type"] == "required_reviewers")
        .collect();
    if site.approval {
        ensure!(
            reviewers.len() == 1
                && reviewers[0]["prevent_self_review"] == false
                && reviewers[0]["reviewers"]
                    .as_array()
                    .is_some_and(|rs| rs.len() == 1
                        && rs[0]["type"] == "User"
                        && rs[0]["reviewer"]["login"] == "34dipity"),
            "Unexpected deployment reviewer"
        );
    } else {
        ensure!(reviewers.is_empty(), "Unexpected deployment review rule");
    }
    let rules = read(&format!("{path}/deployment-branch-policies"))?;
    ensure!(
        rules["total_count"] == 1
            && rules["branch_policies"]
                .as_array()
                .is_some_and(|items| items.len() == 1
                    && items[0]["name"] == "main"
                    && items[0]["type"] == "branch"),
        "Expected one deployment branch for main"
    );
    if let Some(expected) = admitted {
        ensure!(id == expected, "Deployment environment changed");
        if site.approval {
            let run = var("GITHUB_RUN_ID")?.parse::<u64>()?;
            let history = read(&format!("repos/{repo}/actions/runs/{run}/approvals"))?;
            ensure!(
                history
                    .as_array()
                    .is_some_and(|items| items.iter().any(|item| item["state"] == "approved"
                        && item["user"]["login"] == "34dipity"
                        && item["environments"].as_array().is_some_and(|envs| envs
                            .iter()
                            .any(|e| e["id"] == id && e["name"] == name)))),
                "Missing approval for this deployment"
            );
        }
    } else {
        println!("environment_id={id}");
    }
    Ok(())
}
