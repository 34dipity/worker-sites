mod candidate;
mod publication;
mod run;

use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
};
#[derive(Parser)]
#[command(about = "Check existing Worker site infrastructure")]
enum Task {
    #[command(about = "Check site definitions for conflicting destinations")]
    Catalog,
    #[command(about = "Resolve publication settings from the calling workflow")]
    Destination,
    #[command(about = "Check the publication archive and extract regular files")]
    Unpack,
    #[command(about = "Check a static Worker configuration before publication")]
    StaticConfig { worker: String },
    #[command(about = "Plan existing settings without changing state")]
    Plan { workspace: String },
    #[command(about = "Record existing resources in state and verify the result")]
    Adopt { workspace: String },
    #[command(about = "Check a Terraform JSON plan from standard input")]
    Inspect { workspace: String },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Site {
    repository: String,
    environment: Option<String>,
    hostname: String,
    worker: String,
    approval: bool,
    publication: Option<publication::Settings>,
    #[serde(default)]
    can_admins_bypass: bool,
}
fn label(s: &str) -> bool {
    (1..=63).contains(&s.len())
        && !s.starts_with('-')
        && !s.ends_with('-')
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
fn catalog() -> Result<BTreeMap<String, Site>> {
    let mut publishers = BTreeMap::new();
    let mut workers = BTreeSet::new();
    let mut hosts = BTreeSet::new();
    let mut environments = BTreeSet::new();
    for entry in fs::read_dir("catalog")? {
        let entry = entry?;
        let path = entry.path();
        if path.extension() != Some("json".as_ref()) {
            continue;
        }
        ensure!(entry.file_type()?.is_file(), "Expected a regular site file");
        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .context("Invalid site filename")?;
        let s = site(name)?;
        let repo = &s.repository;
        ensure!(
            !repo.is_empty()
                && !matches!(repo.as_str(), "." | "..")
                && repo
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
            "Invalid repository for {name}"
        );
        ensure!(
            label(&s.worker) && workers.insert(s.worker.clone()),
            "Invalid or duplicate Worker for {name}"
        );
        let host = s.hostname.clone();
        ensure!(
            host.len() <= 253
                && host.contains('.')
                && host.split('.').all(label)
                && hosts.insert(host),
            "Invalid or duplicate hostname for {name}"
        );
        if let Some(env) = s.environment.clone() {
            ensure!(
                label(&env) && environments.insert((repo.to_ascii_lowercase(), env)),
                "Invalid or repeated deployment environment for {name}"
            );
        } else {
            ensure!(
                !s.approval && !s.can_admins_bypass,
                "Unexpected approval settings for {name}"
            );
        }
        if let Some(settings) = &s.publication {
            settings.validate()?;
            ensure!(
                s.environment.is_some()
                    && publishers.insert(format!("34dipity/{repo}"), s).is_none(),
                "Invalid or duplicate publisher"
            );
        }
    }
    ensure!(!workers.is_empty(), "Empty site catalog");
    Ok(publishers)
}

fn site(name: &str) -> Result<Site> {
    ensure!(label(name), "Invalid site name");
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
    } else if workspace == "worker-uptime-public-phonebook" {
        let host = site("public-phonebook")?.hostname;
        let team = plan["variables"]["team"]["value"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .context("Missing team")?;
        let mut monitors = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for (key, path, name) in [
            ("top", "/", "top page"),
            (
                "search",
                "/?q=%E6%9D%B1%E4%BA%AC%E9%83%BD%E5%BA%81",
                "search",
            ),
            ("datasets", "/api/datasets", "app data index"),
        ] {
            let address = format!("betteruptime_monitor.page[\"{key}\"]");
            let row = resources
                .iter()
                .find(|row| row["address"] == address)
                .context("Missing monitor")?;
            let change = &row["change"];
            let after = &change["after"];
            let id = after["id"].as_str().context("Missing monitor ID")?;
            ensure!(
                id.parse::<u64>().is_ok_and(|n| n > 0)
                    && ids.insert(id)
                    && change
                        .get("importing")
                        .is_none_or(|object| object["id"] == id)
                    && after["url"] == format!("https://{host}{path}")
                    && after["team_name"] == team
                    && after["pronounceable_name"] == format!("Public Phonebook {name}")
                    && after["monitor_type"] == "keyword"
                    && after["email"] == true
                    && after["check_frequency"] == 180
                    && ["auth_username", "auth_password", "request_body"]
                        .iter()
                        .all(|&key| after[key].is_null() || after[key] == "")
                    && (after["request_headers"].is_null()
                        || after["request_headers"]
                            .as_array()
                            .is_some_and(Vec::is_empty)),
                "Unexpected monitor for {key}"
            );
            monitors.insert(address);
        }
        monitors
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
    let workspace = match Task::parse() {
        Task::Catalog => return catalog().map(drop),
        Task::StaticConfig { worker } => return candidate::config(&worker),
        Task::Unpack => return candidate::unpack(),
        Task::Destination => return publication::destination(),
        Task::Plan { workspace } => return run::execute(&workspace, run::Mode::Preview),
        Task::Adopt { workspace } => return run::execute(&workspace, run::Mode::Adopt),
        Task::Inspect { workspace } => workspace,
    };
    let plan = serde_json::from_reader(io::stdin().lock())
        .map_err(|_| anyhow::anyhow!("Cannot decode plan"))?;
    let count = verify(&workspace, &plan)?;
    println!("{workspace} {count} to import, no remote changes");
    Ok(())
}
