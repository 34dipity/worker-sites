use super::catalog;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::env::var;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    auth: Method,
    project: String,
    config: String,
    workflow: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Method {
    Token,
    AttestedOidc,
}

impl Settings {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            super::label(&self.workflow)
                && super::label(&self.project)
                && super::label(&self.config.replace('_', "-")),
            "Invalid workflow or credential location"
        );
        Ok(())
    }
}

pub fn destination() -> Result<()> {
    let repo = var("GITHUB_REPOSITORY")?;
    let site = catalog()?
        .publishers
        .remove(&repo)
        .context("Unknown publisher")?;
    let settings = site.publication.context("Publication unavailable")?;
    let workflow = settings.workflow;
    let signer = format!("{repo}/.github/workflows/{workflow}.yml");
    ensure!(
        var("GITHUB_REF")? == "refs/heads/main"
            && var("GITHUB_WORKFLOW_REF")? == format!("{signer}@refs/heads/main"),
        "Unexpected source workflow or ref"
    );
    let event = var("GITHUB_EVENT_NAME")?;
    let auth = match settings.auth {
        Method::Token => "token",
        Method::AttestedOidc => "oidc",
    };
    ensure!(
        event == "workflow_dispatch" || (event == "push" && auth == "token"),
        "Unexpected publication event"
    );
    let env = site.environment.context("Missing environment")?;
    println!("signer={signer}");
    println!("environment={env}");
    println!("url=https://{}", site.hostname);
    println!("worker={}\nauth={auth}", site.worker);
    println!("project={}\nconfig={}", settings.project, settings.config);
    Ok(())
}
