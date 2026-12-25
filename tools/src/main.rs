use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, fs, io};
#[derive(Parser)]
#[command(about = "Check existing Worker site infrastructure")]
enum Task {
    #[command(about = "Check a Terraform JSON plan from standard input")]
    Inspect { workspace: String },
}
#[derive(Deserialize)]
struct Site {
    repository: String,
    environment: Option<String>,
    hostname: String,
    worker: String,
}
fn site(name: &str) -> Result<Site> {
    ensure!(
        !name.is_empty()
            && name
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'),
        "Invalid site name"
    );
    Ok(serde_json::from_slice(
        &fs::read(format!("catalog/{name}.json")).context("Unregistered site")?,
    )?)
}
fn verify(workspace: &str, plan: &Value) -> Result<usize> {
    let resources = plan["resource_changes"]
        .as_array()
        .context("Missing changes")?;
    let expected = if let Some(name) = workspace.strip_prefix("worker-site-") {
        let site = site(name)?;
        for row in resources {
            let after = &row["change"]["after"];
            ensure!(
                after["hostname"] == site.hostname && after["service"] == site.worker,
                "Wrong domain or Worker"
            );
        }
        ["module.domain.cloudflare_workers_custom_domain.site".to_owned()].into()
    } else if let Some(name) = workspace.strip_prefix("worker-access-") {
        let site = site(name)?;
        let env = site.environment.context("No deployment environment")?;
        for row in resources {
            let after = &row["change"]["after"];
            ensure!(
                after["repository"] == site.repository && after["environment"] == env,
                "Wrong deployment environment"
            );
        }
        [
            "module.publication.github_repository_environment.site".to_owned(),
            "module.publication.github_repository_environment_deployment_policy.main".to_owned(),
        ]
        .into()
    } else if workspace == "worker-account-alerts" {
        let policies: BTreeMap<String, Value> =
            serde_json::from_slice(&fs::read("account/policies.json")?)?;
        policies
            .keys()
            .map(|name| {
                format!("cloudflare_notification_policy.account[\"Public Phonebook {name}\"]")
            })
            .collect()
    } else {
        bail!("Unrecognized workspace")
    };
    worker_sites::inspect(plan, &expected)
}
fn main() -> Result<()> {
    let Task::Inspect { workspace } = Task::parse();
    let plan = serde_json::from_reader(io::stdin().lock())
        .map_err(|_| anyhow::anyhow!("Cannot decode plan"))?;
    let count = verify(&workspace, &plan)?;
    println!("{workspace} {count} to import, no remote changes");
    Ok(())
}
