use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    fs::Permissions,
    os::unix::fs::PermissionsExt,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
};

static STOP: AtomicBool = AtomicBool::new(false);

enum Provider {
    Uptime,
    Doppler(&'static str, &'static str),
    GitHub { repo: String, environment: String },
}

fn gh(args: &[&str]) -> Result<String> {
    let out = Command::new("gh")
        .args(args)
        .output()
        .context("GitHub CLI")?;
    ensure!(
        out.status.success(),
        "GitHub CLI exited with {}",
        out.status
    );
    let value = std::str::from_utf8(&out.stdout)?.trim();
    ensure!(!value.is_empty(), "Missing GitHub response");
    Ok(value.to_owned())
}

pub enum Mode {
    Preview,
    Adopt,
}

pub fn execute(workspace: &str, mode: Mode) -> Result<()> {
    super::catalog()?;
    let (root, provider) = if workspace == "worker-account-alerts" {
        (
            "account",
            Provider::Doppler(
                "prd_notifications",
                "CLOUDFLARE_API_TOKEN,TF_VAR_account_id,TF_VAR_email",
            ),
        )
    } else if workspace == "worker-uptime-public-phonebook" {
        ("sites/uptime", Provider::Uptime)
    } else if let Some(name) = workspace.strip_prefix("worker-site-") {
        super::site(name)?;
        (
            "sites",
            Provider::Doppler("prd_domains", "CLOUDFLARE_API_TOKEN,TF_VAR_account_id"),
        )
    } else if let Some(name) = workspace.strip_prefix("worker-access-") {
        let site = super::site(name)?;
        (
            "access",
            Provider::GitHub {
                repo: site.repository,
                environment: site.environment.context("No deployment environment")?,
            },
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
        let mut cmd = Command::new("terraform");
        if matches!(op, "plan" | "apply")
            && let Provider::Doppler(config, keys) = &provider
        {
            cmd = Command::new("doppler");
            cmd.args(["run", "--no-fallback", "--project", "worker-sites"])
                .args([
                    "--config",
                    config,
                    "--only-secrets",
                    keys,
                    "--",
                    "terraform",
                ]);
        }
        if matches!(op, "plan" | "apply") && matches!(provider, Provider::Uptime) {
            cmd = Command::new("doppler");
            cmd.args([
                "run",
                "--no-fallback",
                "--project",
                "public-phonebook",
                "--config",
                "ci_operations_preview",
                "--only-secrets",
                "BETTER_STACK_API_TOKEN,BETTER_STACK_TEAM",
                "--",
                "sh",
                "-euc",
                r#"case "$BETTER_STACK_API_TOKEN $BETTER_STACK_TEAM" in *\$\{*) exit 1 ;; esac
export BETTERUPTIME_API_TOKEN="${BETTER_STACK_API_TOKEN:?}"
export TF_VAR_team="${BETTER_STACK_TEAM:?}"
unset BETTER_STACK_API_TOKEN BETTER_STACK_TEAM
exec terraform "$@""#,
                "terraform",
            ]);
        }
        cmd.env_clear()
            .env("PATH", env::var_os("PATH").context("Missing PATH")?)
            .env("HOME", env::var_os("HOME").context("Missing HOME")?)
            .env("TF_DATA_DIR", dir.path().join("terraform"))
            .env("TF_CLOUD_ORGANIZATION", &org)
            .env("TF_CLOUD_PROJECT", "Worker sites")
            .env("TF_WORKSPACE", workspace)
            .env("TF_IN_AUTOMATION", "1");
        if matches!(op, "plan" | "apply")
            && let Provider::GitHub { repo, environment } = &provider
        {
            let path = format!(
                "repos/34dipity/{repo}/environments/{environment}/deployment-branch-policies"
            );
            let id=gh(&["api","--hostname","github.com",&path,"--jq",r#"select(.total_count == 1) | .branch_policies[] | select(.name == "main" and .type == "branch") | .id"#])?.parse::<u64>()?;
            cmd.env("TF_VAR_policy_id", id.to_string()).env(
                "GITHUB_TOKEN",
                gh(&["auth", "token", "--hostname", "github.com"])?,
            );
        }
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
    let review = || -> Result<(Vec<u8>, usize)> {
        run("plan", &["-input=false", "-lock-timeout=30s", "-out", file])?;
        let bytes = std::fs::read(&path)?;
        let data = run("show", &["-json", file])?;
        let count = super::verify(workspace, &serde_json::from_slice(&data)?)?;
        Ok((bytes, count))
    };
    let (bytes, count) = review()?;
    println!("{workspace} {count} to import, no remote changes");
    if let Mode::Adopt = mode
        && count > 0
    {
        import(
            &path,
            &bytes,
            || run("apply", &["-input=false", "-lock-timeout=30s", file]).map(drop),
            || review().map(|(_, n)| n),
        )?;
        println!("{workspace} imported {count}, follow-up plan empty");
    }
    dir.close()?;
    Ok(())
}

fn import(
    path: &std::path::Path,
    bytes: &[u8],
    apply: impl FnOnce() -> Result<()>,
    check: impl FnOnce() -> Result<usize>,
) -> Result<()> {
    ensure!(
        std::fs::read(path)? == bytes,
        "The plan changed after inspection"
    );
    apply().context("Check state before retrying the import")?;
    ensure!(
        check().context("Verify the imported state")? == 0,
        "Imports remain after applying the plan"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::import;
    use std::fs;
    #[test]
    fn apply_requires_the_checked_bytes_and_an_empty_followup() {
        let dir = tempfile::tempdir().unwrap();
        let plan = dir.path().join("plan");
        fs::write(&plan, b"reviewed").unwrap();
        for (bytes, after, applies, success) in [
            (b"tampered".as_slice(), 0, 0, false),
            (b"reviewed", 1, 1, false),
            (b"reviewed", 0, 1, true),
        ] {
            let mut count = 0;
            let result = import(
                &plan,
                bytes,
                || {
                    count += 1;
                    Ok(())
                },
                || Ok(after),
            );
            assert_eq!(result.is_ok(), success);
            assert_eq!(count, applies);
        }
        assert!(
            import(
                &plan,
                b"reviewed",
                || anyhow::bail!("interrupted"),
                || panic!()
            )
            .is_err()
        );
    }
}
