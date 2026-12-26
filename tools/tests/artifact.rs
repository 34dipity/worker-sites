use std::{fs, io::Write, process::Command};
use zip::{ZipWriter, write::SimpleFileOptions};

const SITE: &str = "website-candidate.tar";
const SUM: &str = "website-candidate.sha256";

fn artifact(files: &[&str]) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for file in files {
        zip.start_file(*file, SimpleFileOptions::default()).unwrap();
        zip.write_all(file.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[test]
fn read_only_the_site_and_checksum_from_one_download() {
    let check = |bytes: &[u8], second: bool, success: bool| {
        let root = tempfile::tempdir().unwrap();
        let download = root.path().join("download");
        fs::create_dir(&download).unwrap();
        fs::write(download.join("artifact"), bytes).unwrap();
        if second {
            fs::write(download.join("other.zip"), bytes).unwrap();
        }
        let output = Command::new(env!("CARGO_BIN_EXE_worker-sites"))
            .arg("read-artifact")
            .current_dir(root.path())
            .output()
            .unwrap();
        assert_eq!(
            output.status.success(),
            success,
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let candidate = root.path().join("candidate");
        assert_eq!(candidate.exists(), success);
        assert!(!root.path().join("escape").exists());
        if success {
            for name in [SITE, SUM] {
                assert_eq!(fs::read(candidate.join(name)).unwrap(), name.as_bytes());
            }
        }
    };
    let good = artifact(&[SITE, SUM]);
    check(&good, false, true);
    check(&good, true, false);
    check(b"invalid", false, false);
    check(&artifact(&[SITE]), false, false);
    check(&artifact(&[SITE, SUM, "extra"]), false, false);
    check(&artifact(&[SITE, "../escape"]), false, false);
    let mut changed = good;
    let index = changed
        .windows(SITE.len())
        .position(|window| window == SITE.as_bytes())
        .unwrap();
    changed[index] = b'x';
    check(&changed, false, false);
}
