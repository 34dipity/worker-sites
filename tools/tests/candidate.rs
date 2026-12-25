use sha2::{Digest, Sha256};
use std::{fs, process::Command};

fn pack(name: &str, bytes: &[u8], kind: tar::EntryType) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o644);
    header.set_entry_type(kind);
    tar.append_data(&mut header, name, bytes).unwrap();
    tar.into_inner().unwrap()
}
#[test]
fn publish_only_verified_regular_files() {
    let run = |archive: &[u8], digest: &[u8]| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("candidate");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("website-candidate.tar"), archive).unwrap();
        fs::write(
            path.join("website-candidate.sha256"),
            format!(
                "{}  website-candidate.tar\n",
                hex::encode(Sha256::digest(digest))
            ),
        )
        .unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .arg("unpack")
            .current_dir(dir.path())
            .output()
            .unwrap();
        let file = dir.path().join("release/dist/index.html");
        assert_eq!(file.exists(), result.status.success());
        if result.status.success() {
            assert_eq!(fs::read(file).unwrap(), b"verified");
        }
        result.status.code()
    };
    let good = pack("dist/index.html", b"verified", tar::EntryType::Regular);
    assert_eq!(run(&good, &good), Some(0));
    assert_eq!(run(&good, b"different"), Some(1));
    for bad in [
        pack(".env", b"bad", tar::EntryType::Regular),
        pack("dist/link", b"", tar::EntryType::Symlink),
    ] {
        assert_eq!(run(&bad, &bad), Some(1));
    }
}

#[test]
fn static_publication_checks_the_worker_and_excludes_routes() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("release/dist")).unwrap();
    fs::write(dir.path().join("release/dist/index.html"), b"static").unwrap();
    let run = |config: &serde_json::Value| {
        fs::write(
            dir.path().join("release/wrangler.jsonc"),
            config.to_string(),
        )
        .unwrap();
        Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .current_dir(dir.path())
            .args(["static-config", "example"])
            .output()
            .unwrap()
            .status
            .code()
    };
    let config = serde_json::json!({"name":"example","compatibility_date":"2026-11-08","assets":{"directory":"./dist"},"preview_urls":false,"workers_dev":false});
    assert_eq!(run(&config), Some(0));
    for (key, value) in [
        ("name", serde_json::json!("other")),
        ("route", serde_json::json!("example.com")),
        ("routes", serde_json::json!([])),
        ("build", serde_json::json!({})),
        ("main", serde_json::json!("entry.js")),
        ("workers_dev", serde_json::json!(true)),
        ("assets", serde_json::json!({"directory":".."})),
    ] {
        let mut rejected = config.clone();
        rejected[key] = value;
        assert_eq!(run(&rejected), Some(1), "{key}");
    }
}
