use anyhow::{Result, ensure};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};
use zip::ZipArchive;

const SITE: &str = "website-candidate.tar";
const CHECKSUM: &str = "website-candidate.sha256";
const SITE_LIMIT: u64 = 128 * 1024 * 1024;

pub fn read() -> Result<()> {
    let source = Path::new("download");
    ensure!(source.symlink_metadata()?.is_dir(), "Invalid download");
    let entries = fs::read_dir(source)?.collect::<io::Result<Vec<_>>>()?;
    let [file] = entries.as_slice() else {
        anyhow::bail!("Expected one downloaded artifact");
    };
    ensure!(file.file_type()?.is_file(), "Expected a regular ZIP file");
    let mut zip = ZipArchive::new(File::open(file.path())?)?;
    zip.validate_header_consistency()?;
    ensure!(zip.len() == 2, "Expected the site and checksum");
    let out = tempfile::tempdir_in(".")?;
    for (name, limit) in [(SITE, SITE_LIMIT), (CHECKSUM, 128)] {
        let entry = zip.by_name(name)?;
        ensure!(
            entry.is_file() && entry.name_raw() == name.as_bytes(),
            "Invalid artifact entry for {name}"
        );
        let size = entry.size();
        ensure!((1..=limit).contains(&size), "Invalid size for {name}");
        let mut target = File::create_new(out.path().join(name))?;
        let copied = io::copy(&mut entry.take(size + 1), &mut target)?;
        ensure!(copied == size, "Incomplete artifact entry for {name}");
    }
    ensure!(!Path::new("candidate").try_exists()?, "Candidate exists");
    fs::rename(out.path(), "candidate")?;
    Ok(())
}
