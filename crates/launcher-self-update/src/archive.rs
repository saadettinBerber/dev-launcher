use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use tar::Archive;
use zip::ZipArchive;

use crate::error::SelfUpdateError;

pub const MAX_BINARY_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct ExtractSpec<'a> {
    pub archive_path: &'a Path,
    pub is_zip: bool,
    pub binary_name: &'a str,
    pub dest_dir: &'a Path,
}

pub fn extract_binary(spec: &ExtractSpec<'_>) -> Result<PathBuf, SelfUpdateError> {
    let dest_path = spec.dest_dir.join(spec.binary_name);
    if spec.is_zip {
        extract_from_zip(spec.archive_path, spec.binary_name, &dest_path)?;
    } else {
        extract_from_tar_gz(spec.archive_path, spec.binary_name, &dest_path)?;
    }
    ensure_executable(&dest_path)?;
    Ok(dest_path)
}

fn validate_safe_entry_path(raw: &Path) -> Result<(), SelfUpdateError> {
    for component in raw.components() {
        match component {
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(SelfUpdateError::ArchiveInvalid(format!(
                    "Güvensiz arşiv yolu: {}",
                    raw.display()
                )));
            }
            Component::CurDir | Component::Normal(_) => {}
        }
    }
    Ok(())
}

fn copy_capped(
    reader: &mut dyn Read,
    dest_path: &Path,
    binary_name: &str,
) -> Result<(), SelfUpdateError> {
    let mut output = File::create(dest_path).map_err(|source| SelfUpdateError::Io {
        path: dest_path.to_path_buf(),
        source,
    })?;
    let mut limited = reader.take(MAX_BINARY_BYTES + 1);
    let copied = io::copy(&mut limited, &mut output).map_err(|source| SelfUpdateError::Io {
        path: dest_path.to_path_buf(),
        source,
    })?;
    if copied > MAX_BINARY_BYTES {
        fs::remove_file(dest_path).ok();
        return Err(SelfUpdateError::ArchiveInvalid(format!(
            "'{binary_name}' izin verilen boyut sınırını aşıyor"
        )));
    }
    Ok(())
}

fn open_archive_file(path: &Path) -> Result<File, SelfUpdateError> {
    File::open(path).map_err(|source| SelfUpdateError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn invalid_archive<E: std::fmt::Display>(err: E) -> SelfUpdateError {
    SelfUpdateError::ArchiveInvalid(err.to_string())
}

fn extract_from_tar_gz(
    archive_path: &Path,
    binary_name: &str,
    dest_path: &Path,
) -> Result<(), SelfUpdateError> {
    let mut archive = Archive::new(GzDecoder::new(open_archive_file(archive_path)?));
    for entry in archive.entries().map_err(invalid_archive)? {
        let mut entry = entry.map_err(invalid_archive)?;
        let path = entry.path().map_err(invalid_archive)?;
        validate_safe_entry_path(&path)?;
        if entry.header().entry_type().is_file() && is_matching_root_file(&path, binary_name) {
            return copy_capped(&mut entry, dest_path, binary_name);
        }
    }
    Err(SelfUpdateError::BinaryNotFound(binary_name.to_owned()))
}

fn extract_from_zip(
    archive_path: &Path,
    binary_name: &str,
    dest_path: &Path,
) -> Result<(), SelfUpdateError> {
    let mut archive = ZipArchive::new(open_archive_file(archive_path)?).map_err(invalid_archive)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(invalid_archive)?;
        let path = entry
            .enclosed_name()
            .ok_or_else(|| invalid_archive("Güvensiz ZIP arşiv yolu"))?;
        if entry.is_file() && !entry.is_symlink() && is_matching_root_file(&path, binary_name) {
            return copy_capped(&mut entry, dest_path, binary_name);
        }
    }
    Err(SelfUpdateError::BinaryNotFound(binary_name.to_owned()))
}

fn is_matching_root_file(path: &Path, binary_name: &str) -> bool {
    let mut normals = path.components().filter_map(|component| match component {
        Component::Normal(part) => Some(part),
        _ => None,
    });
    match (normals.next(), normals.next()) {
        (Some(file), None) => file == binary_name,
        _ => false,
    }
}

#[cfg(unix)]
fn ensure_executable(path: &Path) -> Result<(), SelfUpdateError> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)
        .map_err(|source| SelfUpdateError::Io {
            path: path.to_path_buf(),
            source,
        })?
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).map_err(|source| SelfUpdateError::Io {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(not(unix))]
fn ensure_executable(_path: &Path) -> Result<(), SelfUpdateError> {
    Ok(())
}
