use std::path::{Path, PathBuf};

use crate::archive::write_zip_single_file;
use crate::metadata::{APP_BINARY, CLI_BINARY, binary_filename};

pub fn package_windows_archives(
    release_dir: &Path,
    target: &str,
    dist_dir: &Path,
) -> Result<Vec<PathBuf>, String> {
    let app_bin_name = binary_filename(APP_BINARY, target);
    let cli_bin_name = binary_filename(CLI_BINARY, target);

    let app_archive = dist_dir.join(format!("{APP_BINARY}-{target}.zip"));
    let cli_archive = dist_dir.join(format!("{CLI_BINARY}-{target}.zip"));

    write_zip_single_file(
        &release_dir.join(&app_bin_name),
        &app_bin_name,
        &app_archive,
    )?;
    write_zip_single_file(
        &release_dir.join(&cli_bin_name),
        &cli_bin_name,
        &cli_archive,
    )?;

    Ok(vec![app_archive, cli_archive])
}
