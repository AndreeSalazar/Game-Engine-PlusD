//! Shared by both application entry points. The caller supplies a canonical project root.
use std::{
    error::Error,
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

const MAX_JSON_BYTES: u64 = 64 * 1024;
pub(super) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, Box<dyn Error>> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    parse_json(file, path)
}

pub(super) fn parse_json<T: serde::de::DeserializeOwned>(
    file: File,
    path: &Path,
) -> Result<T, Box<dyn Error>> {
    let mut bytes = Vec::new();
    file.take(MAX_JSON_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    if bytes.len() as u64 > MAX_JSON_BYTES {
        return Err(format!("{}: JSON exceeds 64 KiB", path.display()).into());
    }
    serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()).into())
}

pub(super) fn asset_path(root: &Path, relative: &Path) -> Result<PathBuf, Box<dyn Error>> {
    if !relative.starts_with("Assets")
        || relative == Path::new("Assets")
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(format!(
            "{}: expected a project-relative path inside Assets",
            relative.display()
        )
        .into());
    }
    let path = root.join(relative);
    let resolved =
        fs::canonicalize(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    if !resolved.starts_with(root.join("Assets")) || !resolved.is_file() {
        return Err(format!("{}: expected a file inside project Assets", path.display()).into());
    }
    Ok(resolved)
}
