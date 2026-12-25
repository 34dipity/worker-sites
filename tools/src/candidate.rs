use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs, io,
    path::{Component, Path},
};

pub fn unpack() -> Result<()> {
    let path = Path::new("candidate/website-candidate.tar");
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Expected a regular archive"
    );
    let bytes = fs::read(path)?;
    let hash = hex::encode(Sha256::digest(&bytes));
    let recorded = fs::read_to_string("candidate/website-candidate.sha256")?;
    ensure!(
        recorded.trim_end() == format!("{hash}  website-candidate.tar"),
        "Archive checksum mismatch"
    );
    let out = tempfile::tempdir_in(".")?;
    let mut seen = BTreeSet::new();
    for entry in tar::Archive::new(&bytes[..]).entries()? {
        let mut entry = entry?;
        let relative = entry.path()?.into_owned();
        let assets = relative.starts_with("dist") || relative.starts_with("public");
        let metadata = relative == Path::new("wrangler.jsonc")
            || relative == Path::new("website-sbom.cdx.json");
        ensure!(
            (assets || metadata)
                && relative
                    .components()
                    .all(|p| matches!(p, Component::Normal(_)))
                && seen.insert(relative.clone()),
            "Invalid or duplicate archive path"
        );
        let dest = out.path().join(&relative);
        if assets && entry.header().entry_type().is_dir() {
            fs::create_dir_all(dest)?;
            continue;
        }
        ensure!(
            entry.header().entry_type().is_file(),
            "Expected a regular file"
        );
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = fs::File::create_new(dest)?;
        let size = entry.size();
        ensure!(io::copy(&mut entry, &mut file)? == size, "Incomplete file");
    }
    ensure!(
        !seen.is_empty() && !Path::new("release").try_exists()?,
        "Need a fresh publication directory and a nonempty archive"
    );
    fs::rename(out.path(), "release")?;
    Ok(())
}
