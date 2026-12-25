use std::process::Command;

#[test]
fn recipes_check_the_catalog_and_reject_unknown_workspaces() {
    assert!(std::path::Path::new("../justfile").exists());
    let run = |args: &[&str]| {
        Command::new("just")
            .current_dir("..")
            .args(args)
            .env_remove("TF_CLOUD_ORGANIZATION")
            .output()
            .unwrap()
    };
    let catalog = run(&["catalog"]);
    assert!(
        catalog.status.success(),
        "{}",
        String::from_utf8_lossy(&catalog.stderr)
    );
    for mode in ["plan", "adopt"] {
        let malformed = run(&[mode, "worker-site-$(echo homepage)"]);
        assert!(!malformed.status.success());
        assert!(String::from_utf8_lossy(&malformed.stderr).contains("Invalid site name"));
        let result = run(&[mode, "worker-site-missing"]);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("Unregistered site"));
    }
}
