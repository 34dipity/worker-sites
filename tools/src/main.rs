mod artifact;
mod candidate;
mod protection;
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
    #[command(about = "Validate the site catalog and list Terraform workspaces")]
    Catalog,
    #[command(about = "Resolve publication settings from the calling workflow")]
    Destination,
    #[command(about = "Check the live deployment rules for the calling site")]
    CheckAccess {
        #[arg(long)]
        admitted: Option<u64>,
    },
    #[command(about = "Read the site and checksum from one downloaded artifact")]
    ReadArtifact,
    #[command(about = "Check the publication archive and extract regular files")]
    Unpack,
    #[command(about = "Check a static Worker configuration before publication")]
    StaticConfig { worker: String },
    #[command(about = "Require an empty plan in every registered workspace")]
    CheckLive,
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
struct Catalog {
    publishers: BTreeMap<String, Site>,
    workspaces: BTreeSet<String>,
}

fn catalog() -> Result<Catalog> {
    let mut workspaces = BTreeSet::from(["worker-account-alerts".to_owned()]);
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
        workspaces.insert(format!("worker-site-{name}"));
        if let Some(env) = s.environment.clone() {
            workspaces.insert(format!("worker-access-{name}"));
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
    Ok(Catalog {
        publishers,
        workspaces,
    })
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
        Task::Catalog => {
            for workspace in catalog()?.workspaces {
                println!("{workspace}");
            }
            return Ok(());
        }
        Task::StaticConfig { worker } => return candidate::config(&worker),
        Task::ReadArtifact => return artifact::read(),
        Task::Unpack => return candidate::unpack(),
        Task::Destination => return publication::destination(),
        Task::CheckAccess { admitted } => return protection::check(admitted),
        Task::CheckLive => return run::check_live(),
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
