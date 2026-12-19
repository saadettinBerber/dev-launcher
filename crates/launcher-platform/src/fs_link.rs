use std::fs;
use std::path::Path;

use crate::error::PlatformError;

pub fn ensure_dir(path: &Path) -> Result<(), PlatformError> {
    fs::create_dir_all(path).map_err(|source| PlatformError::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub fn sync_directory_link(target: &Path, link_path: &Path) -> Result<(), PlatformError> {
    if !target.exists() {
        return Err(PlatformError::TargetNotFound(target.to_path_buf()));
    }
    if !target.is_dir() {
        return Err(PlatformError::TargetNotDirectory(target.to_path_buf()));
    }

    if let Some(parent) = link_path.parent() {
        ensure_dir(parent)?;
    }

    match fs::symlink_metadata(link_path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            let existing = fs::read_link(link_path).map_err(|source| PlatformError::Io {
                path: link_path.to_path_buf(),
                source,
            })?;
            if existing == target {
                return Ok(());
            }
            remove_symlink(link_path)?;
        }
        Ok(_) => return Err(PlatformError::LinkTargetOccupied(link_path.to_path_buf())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(PlatformError::Io {
                path: link_path.to_path_buf(),
                source,
            });
        }
    }

    create_directory_symlink(target, link_path)
}

pub fn remove_directory_link(link_path: &Path) -> Result<bool, PlatformError> {
    match fs::symlink_metadata(link_path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            remove_symlink(link_path)?;
            Ok(true)
        }
        Ok(_) => Err(PlatformError::LinkTargetOccupied(link_path.to_path_buf())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(source) => Err(PlatformError::Io {
            path: link_path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(unix)]
fn create_directory_symlink(target: &Path, link_path: &Path) -> Result<(), PlatformError> {
    std::os::unix::fs::symlink(target, link_path).map_err(|source| PlatformError::Io {
        path: link_path.to_path_buf(),
        source,
    })
}

#[cfg(windows)]
fn create_directory_symlink(target: &Path, link_path: &Path) -> Result<(), PlatformError> {
    std::os::windows::fs::symlink_dir(target, link_path).map_err(|source| PlatformError::Io {
        path: link_path.to_path_buf(),
        source,
    })
}

#[cfg(unix)]
fn remove_symlink(link_path: &Path) -> Result<(), PlatformError> {
    fs::remove_file(link_path).map_err(|source| PlatformError::Io {
        path: link_path.to_path_buf(),
        source,
    })
}

#[cfg(windows)]
fn remove_symlink(link_path: &Path) -> Result<(), PlatformError> {
    fs::remove_dir(link_path).map_err(|source| PlatformError::Io {
        path: link_path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::{remove_directory_link, sync_directory_link};
    use crate::error::PlatformError;
    use crate::test_support::TempDir;
    use std::fs;

    #[test]
    fn creates_updates_and_preserves_directory_symlink() {
        let root = TempDir::new("link-cycle");
        let target_one = root.0.join("repo-v1");
        let target_two = root.0.join("repo-v2");
        let link = root.0.join("links").join("coding-principles");
        fs::create_dir_all(&target_one).expect("create target_one");
        fs::create_dir_all(&target_two).expect("create target_two");

        sync_directory_link(&target_one, &link).expect("initial symlink");
        assert_eq!(fs::read_link(&link).expect("read link"), target_one);

        sync_directory_link(&target_one, &link).expect("idempotent symlink");
        assert_eq!(fs::read_link(&link).expect("read link"), target_one);

        sync_directory_link(&target_two, &link).expect("retarget symlink");
        assert_eq!(fs::read_link(&link).expect("read link"), target_two);
    }

    #[test]
    fn refuses_to_overwrite_real_directory_or_file() {
        let root = TempDir::new("occupied");
        let target = root.0.join("repo");
        let real_dir = root.0.join("existing-dir");
        let real_file = root.0.join("existing-file");
        fs::create_dir_all(&target).expect("create target");
        fs::create_dir_all(&real_dir).expect("create real dir");
        fs::write(&real_file, b"data").expect("create real file");

        let dir_err = sync_directory_link(&target, &real_dir).expect_err("should reject dir");
        assert!(matches!(dir_err, PlatformError::LinkTargetOccupied(_)));

        let file_err = sync_directory_link(&target, &real_file).expect_err("should reject file");
        assert!(matches!(file_err, PlatformError::LinkTargetOccupied(_)));
    }

    #[test]
    fn errors_when_target_does_not_exist() {
        let root = TempDir::new("missing");
        let missing = root.0.join("does-not-exist");
        let link = root.0.join("link");

        let err = sync_directory_link(&missing, &link).expect_err("should reject missing target");
        assert!(matches!(err, PlatformError::TargetNotFound(_)));
    }

    #[test]
    fn removes_directory_symlink_and_refuses_real_directory() {
        let root = TempDir::new("remove-link");
        let target = root.0.join("repo");
        let link = root.0.join("links").join("my-repo");
        let real_dir = root.0.join("real-dir");
        fs::create_dir_all(&target).expect("create target");
        fs::create_dir_all(&real_dir).expect("create real dir");

        assert!(!remove_directory_link(&link).expect("missing link returns false"));

        sync_directory_link(&target, &link).expect("create symlink");
        assert!(remove_directory_link(&link).expect("remove symlink returns true"));
        assert!(fs::symlink_metadata(&link).is_err());
        assert!(target.is_dir());

        let err = remove_directory_link(&real_dir).expect_err("should refuse real dir");
        assert!(matches!(err, PlatformError::LinkTargetOccupied(_)));
        assert!(real_dir.is_dir());
    }
}
