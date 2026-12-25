use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    fs::Permissions,
    os::unix::fs::PermissionsExt,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
};

static STOP: AtomicBool = AtomicBool::new(false);

pub fn plan(workspace: &str) -> Result<()> {
    super::catalog()?;
    let (root, config, keys) = if workspace == "worker-account-alerts" {
        (
            "account",
            "prd_notifications",
            "CLOUDFLARE_API_TOKEN,TF_VAR_account_id,TF_VAR_email",
        )
    } else if let Some(name) = workspace.strip_prefix("worker-site-") {
        super::site(name)?;
        (
            "sites",
            "prd_domains",
            "CLOUDFLARE_API_TOKEN,TF_VAR_account_id",
        )
    } else {
        bail!("Unrecognized workspace")
    };
    let org = env::var("TF_CLOUD_ORGANIZATION").context("Set TF_CLOUD_ORGANIZATION")?;
    ensure!(!org.trim().is_empty(), "Set TF_CLOUD_ORGANIZATION");
    ctrlc::set_handler(|| STOP.store(true, Ordering::SeqCst))?;
    let dir = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let path = dir.path().join("candidate.tfplan");
    let run = |op: &str, args: &[&str]| -> Result<Vec<u8>> {
        let mut cmd = if op == "plan" {
            let mut provider = Command::new("doppler");
            provider
                .args(["run", "--no-fallback", "--project", "worker-sites"])
                .args([
                    "--config",
                    config,
                    "--only-secrets",
                    keys,
                    "--",
                    "terraform",
                ]);
            provider
        } else {
            Command::new("terraform")
        };
        cmd.env_clear()
            .env("PATH", env::var_os("PATH").context("Missing PATH")?)
            .env("HOME", env::var_os("HOME").context("Missing HOME")?)
            .env("TF_DATA_DIR", dir.path().join("terraform"))
            .env("TF_CLOUD_ORGANIZATION", &org)
            .env("TF_CLOUD_PROJECT", "Worker sites")
            .env("TF_WORKSPACE", workspace)
            .env("TF_IN_AUTOMATION", "1");
        ensure!(!STOP.load(Ordering::SeqCst), "Interrupted");
        let out = cmd
            .current_dir(root)
            .arg(op)
            .args(args)
            .output()
            .with_context(|| format!("terraform {op}"))?;
        ensure!(
            out.status.success(),
            "terraform {op} failed for {workspace} ({})",
            out.status
        );
        Ok(out.stdout)
    };
    let file = path.to_str().context("Invalid temporary path")?;
    run("init", &["-input=false", "-lockfile=readonly"])?;
    run("plan", &["-input=false", "-lock-timeout=30s", "-out", file])?;
    let data = run("show", &["-json", file])?;
    let count = super::verify(workspace, &serde_json::from_slice(&data)?)?;
    println!("{workspace} {count} to import, no remote changes");
    dir.close()?;
    Ok(())
}
