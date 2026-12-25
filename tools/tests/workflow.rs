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
        assert_eq!(resolve["permissions"], json!({"contents":"read"}));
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
            json!({"contents":"read","id-token":"write","attestations":"read"})
        } else {
            json!({"contents":"read"})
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
