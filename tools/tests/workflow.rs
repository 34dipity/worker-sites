use serde_json::{Value, json};
use std::fs;

fn yaml(name: &str) -> Value {
    let path = format!("../.github/{name}.yml");
    assert!(std::path::Path::new(&path).is_file());
    yaml_serde::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn ordered(steps: &[Value], oidc: bool) -> bool {
    let index = |id: &str| steps.iter().position(|s| s["id"] == id);
    let phases = [
        "download",
        "provenance",
        "unpack",
        "validate",
        "credentials",
        "deploy",
    ];
    let required: Vec<_> = phases
        .iter()
        .filter(|id| oidc || **id != "provenance")
        .collect();
    required
        .windows(2)
        .all(|pair| matches!((index(pair[0]),index(pair[1])),(Some(a),Some(b)) if a<b))
        && steps
            .iter()
            .all(|s| s["continue-on-error"].is_null() && s["if"].is_null())
}

#[test]
fn credentials_follow_verification_in_the_registered_environment() {
    let mut common = None;
    for (file, auth) in [
        ("publish-static-site", "token"),
        ("publish-attested-site", "oidc"),
    ] {
        let oidc = auth == "oidc";
        let workflow = yaml(&format!("workflows/{file}"));
        let input = workflow["on"]["workflow_call"]["inputs"]
            .as_object()
            .unwrap();
        assert_eq!(input.len(), 1);
        assert_eq!(input["artifact"]["required"], true);
        let resolve = &workflow["jobs"]["resolve"];
        assert_eq!(
            resolve["permissions"],
            json!({"actions":"read","contents":"read"})
        );
        assert!(resolve["environment"].is_null());
        assert_eq!(
            resolve["steps"].as_array().unwrap().last().unwrap()["env"]["REQUESTED"],
            auth
        );
        let job = &workflow["jobs"]["publish"];
        assert_eq!(
            job["environment"]["name"],
            "${{ needs.resolve.outputs.environment }}"
        );
        let permissions = if oidc {
            json!({"actions":"read","contents":"read","id-token":"write","attestations":"read"})
        } else {
            json!({"actions":"read","contents":"read"})
        };
        assert_eq!(job["permissions"], permissions);
        let mut steps = job["steps"].as_array().unwrap().clone();
        assert!(ordered(&steps, oidc));
        assert_eq!(steps[0]["with"]["repository"], "34dipity/worker-sites");
        assert_eq!(
            steps[0]["with"]["ref"],
            "${{ needs.resolve.outputs.revision }}"
        );
        assert_eq!(steps[0]["with"]["persist-credentials"], false);
        let position = |id: &str| steps.iter().position(|s| s["id"] == id).unwrap();
        let (a, b) = (position("credentials"), position("validate"));
        assert_eq!(steps[a]["with"]["auth-method"], auth);
        steps.swap(a, b);
        assert!(!ordered(&steps, oidc));
        steps.swap(a, b);
        steps.retain(|s| s["id"] != "provenance" && s["id"] != "credentials");
        if let Some(first) = &common {
            assert_eq!(first, &steps);
        }
        common = Some(steps);
    }
}

#[test]
fn publishers_check_the_download_before_reading_site_files() {
    for file in ["publish-static-site", "publish-attested-site"] {
        let workflow = yaml(&format!("workflows/{file}"));
        let steps = workflow["jobs"]["publish"]["steps"].as_array().unwrap();
        let index = steps.iter().position(|s| s["id"] == "download").unwrap();
        let inputs = &steps[index]["with"];
        assert_eq!(inputs["artifact-ids"], "${{ inputs.artifact }}");
        assert_eq!(inputs["digest-mismatch"], "error");
        assert_eq!(inputs["skip-decompress"], true);
        assert_eq!(inputs["path"], "download");
        assert_eq!(
            steps[index + 1]["run"],
            "tools/target/debug/worker-sites read-artifact"
        );
        let next = if file == "publish-attested-site" {
            "provenance"
        } else {
            "unpack"
        };
        assert_eq!(steps[index + 2]["id"], next);
    }
}

#[test]
fn token_callers_must_bind_the_deployment_secret_by_name() {
    let token = yaml("workflows/publish-static-site");
    let oidc = yaml("workflows/publish-attested-site");
    let secrets = &token["on"]["workflow_call"]["secrets"];
    assert_eq!(secrets["DOPPLER_TOKEN"]["required"], true);
    assert_eq!(secrets.as_object().unwrap().len(), 1);
    assert!(oidc["on"]["workflow_call"]["secrets"].is_null());
    for flow in [token, oidc] {
        let steps = flow["jobs"]["publish"]["steps"].as_array().unwrap();
        let source = steps.iter().find(|s| s["id"] == "credentials").unwrap();
        let inputs = &source["with"];
        if inputs["auth-method"] == "token" {
            assert_eq!(inputs["doppler-token"], "${{ secrets.DOPPLER_TOKEN }}");
        } else {
            assert!(inputs["doppler-token"].is_null());
            assert_eq!(
                inputs["doppler-identity-id"],
                "${{ vars.DOPPLER_IDENTITY_ID }}"
            );
        }
    }
}

#[test]
fn attestation_signer_follows_the_registered_workflow() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("catalog");
    fs::create_dir(&path).unwrap();
    let mut site: Value =
        serde_json::from_slice(&fs::read("../catalog/gymemo.json").unwrap()).unwrap();
    site["publication"]["workflow"] = json!("deploy");
    fs::write(path.join("gymemo.json"), site.to_string()).unwrap();
    let signer = "34dipity/gymemo/.github/workflows/deploy.yml";
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_worker-sites"))
        .current_dir(root.path())
        .arg("destination")
        .env("GITHUB_REPOSITORY", "34dipity/gymemo")
        .env("GITHUB_WORKFLOW_REF", format!("{signer}@refs/heads/main"))
        .env("GITHUB_REF", "refs/heads/main")
        .env("GITHUB_EVENT_NAME", "workflow_dispatch")
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(
        String::from_utf8(result.stdout)
            .unwrap()
            .lines()
            .any(|line| line == format!("signer={signer}"))
    );
    let jobs = &yaml("workflows/publish-attested-site")["jobs"];
    assert_eq!(
        jobs["resolve"]["outputs"]["signer"],
        "${{ steps.site.outputs.signer }}"
    );
    let step = jobs["publish"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "provenance")
        .unwrap();
    assert_eq!(step["env"]["SIGNER"], "${{ needs.resolve.outputs.signer }}");
    let command = step["run"].as_str().unwrap();
    assert!(command.contains(r#"--signer-workflow "$SIGNER""#));
}

#[test]
fn publishers_verify_the_same_environment_before_and_after_admission() {
    for file in ["publish-static-site", "publish-attested-site"] {
        let jobs = &yaml(&format!("workflows/{file}"))["jobs"];
        let resolve = &jobs["resolve"];
        assert_eq!(
            resolve["outputs"]["environment_id"],
            "${{ steps.protection.outputs.environment_id }}"
        );
        for (job, id, prior) in [
            ("resolve", "protection", "site"),
            ("publish", "admitted", "validate"),
        ] {
            let steps = jobs[job]["steps"].as_array().unwrap();
            let position = |name: &str| steps.iter().position(|step| step["id"] == name).unwrap();
            let gate = &steps[position(id)];
            assert!(position(prior) < position(id));
            assert!(gate["if"].is_null() && gate["continue-on-error"].is_null());
            assert_eq!(gate["env"]["GH_TOKEN"], "${{ github.token }}");
            if job == "publish" {
                assert!(position(id) < position("credentials"));
                assert_eq!(
                    gate["env"]["ENVIRONMENT_ID"],
                    "${{ needs.resolve.outputs.environment_id }}"
                );
                assert_eq!(
                    gate["run"],
                    r#"tools/target/debug/worker-sites check-access --admitted "$ENVIRONMENT_ID""#
                );
            } else {
                assert_eq!(
                    gate["run"],
                    r#"tools/target/debug/worker-sites check-access >> "$GITHUB_OUTPUT""#
                );
            }
        }
    }
}
