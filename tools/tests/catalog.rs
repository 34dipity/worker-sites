use serde_json::json;
use std::{fs, process::Command};

#[test]
fn third_site_cannot_compete_with_registered_endpoints() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("catalog");
    fs::create_dir(&path).unwrap();
    fs::copy("../catalog/homepage.json", path.join("homepage.json")).unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .arg("catalog")
            .current_dir(dir.path())
            .output()
            .unwrap()
    };
    let third = json!({"repository":"trail","hostname":"trail.example.com","worker":"trail-support","approval":true,"environment":"website-production"});
    let file = path.join("trail.json");
    fs::write(&file, third.to_string()).unwrap();
    let output = run();
    assert_eq!(output.status.code(), Some(0));
    for (key, value) in [
        ("hostname", json!("sakashita.yasunobu.dev")),
        ("worker", json!("yasunobu-homepage")),
        ("repository", json!("../elsewhere")),
        ("environment", json!(null)),
        ("account_id", json!("private")),
        ("hostname", json!("*.example.com")),
    ] {
        let mut bad = third.clone();
        bad[key] = value;
        fs::write(&file, bad.to_string()).unwrap();
        assert!(!run().status.success(), "{key}");
    }
}
