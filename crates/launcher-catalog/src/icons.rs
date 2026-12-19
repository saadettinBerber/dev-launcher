use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::CatalogError;
use crate::manifest::{SUPPORTED_ICON_EXTENSIONS, slugify_tool_id};

pub const MAX_ICON_FILE_BYTES: u64 = 5 * 1024 * 1024;
static ICON_IMPORT_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn validate_icon_source(path: &Path) -> Result<String, CatalogError> {
    let metadata = fs::metadata(path).map_err(|err| CatalogError::InvalidIcon {
        path: path.to_path_buf(),
        reason: format!("could not read file metadata: {err}"),
    })?;
    if !metadata.is_file() {
        return Err(CatalogError::InvalidIcon {
            path: path.to_path_buf(),
            reason: "selected path is not a file".to_owned(),
        });
    }
    if metadata.len() > MAX_ICON_FILE_BYTES {
        return Err(CatalogError::InvalidIcon {
            path: path.to_path_buf(),
            reason: "icon file must be at most 5 MB".to_owned(),
        });
    }
    let ext = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_default();
    if !SUPPORTED_ICON_EXTENSIONS.contains(&ext.as_str()) {
        return Err(CatalogError::InvalidIcon {
            path: path.to_path_buf(),
            reason: "supported formats: png, jpg, jpeg, webp, svg".to_owned(),
        });
    }
    Ok(ext)
}

pub fn import_icon_file(
    source: &Path,
    icons_dir: &Path,
    tool_id: &str,
) -> Result<String, CatalogError> {
    let ext = validate_icon_source(source)?;
    fs::create_dir_all(icons_dir).map_err(|source| CatalogError::Io {
        path: icons_dir.to_path_buf(),
        source,
    })?;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let seq = ICON_IMPORT_SEQ.fetch_add(1, Ordering::Relaxed);
    let safe_id = slugify_tool_id(tool_id);
    let prefix = if safe_id.is_empty() { "tool" } else { &safe_id };
    let file_name = format!("{prefix}-{stamp}-{seq}.{ext}");
    let dest = icons_dir.join(&file_name);

    fs::copy(source, &dest).map_err(|err| CatalogError::Io {
        path: dest,
        source: err,
    })?;
    Ok(file_name)
}

#[cfg(test)]
mod tests {
    use super::{import_icon_file, validate_icon_source};
    use crate::error::CatalogError;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn validates_and_imports_unique_icon_files() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "dev-launcher-catalog-icon-{}-{seq}-{unique}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");

        let valid_src = dir.join("logo.SVG");
        let bad_src = dir.join("notes.txt");
        let icons_dir = dir.join("icons");
        fs::write(&valid_src, b"<svg></svg>").expect("write svg");
        fs::write(&bad_src, b"plain").expect("write txt");

        let err = validate_icon_source(&bad_src).expect_err("txt rejected");
        assert!(matches!(err, CatalogError::InvalidIcon { .. }));

        let first = import_icon_file(&valid_src, &icons_dir, "my-app").expect("first import");
        let second = import_icon_file(&valid_src, &icons_dir, "my-app").expect("second import");
        assert_ne!(first, second);
        assert!(first.starts_with("my-app-"));
        assert!(first.ends_with(".svg"));
        assert!(icons_dir.join(&first).is_file());
        assert!(icons_dir.join(&second).is_file());

        let _ = fs::remove_dir_all(&dir);
    }
}
