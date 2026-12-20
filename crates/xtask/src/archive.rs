use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use flate2::Compression;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};
use tar::{Builder, EntryType, Header};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub struct ArchiveEntry<'a> {
    pub name: &'a str,
    pub bytes: &'a [u8],
    pub mode: u32,
}

pub fn write_tar_gz_single_file(
    src: &Path,
    entry_name: &str,
    mode: u32,
    dest: &Path,
) -> Result<(), String> {
    let bytes = read_file_bytes(src)?;
    let entry = ArchiveEntry {
        name: entry_name,
        bytes: &bytes,
        mode,
    };
    write_tar_gz_bytes(&[entry], dest)
}

pub fn write_tar_gz_bytes(entries: &[ArchiveEntry<'_>], dest: &Path) -> Result<(), String> {
    let file = create_output_file(dest)?;
    let encoder = GzEncoder::new(file, Compression::default());
    let mut builder = Builder::new(encoder);

    for entry in entries {
        append_regular_bytes(&mut builder, entry.name, entry.bytes, entry.mode)?;
    }

    finish_tar_gz(builder, dest)
}

pub fn write_tar_gz_dir(
    src_dir: &Path,
    archive_root_name: &str,
    dest: &Path,
) -> Result<(), String> {
    if !src_dir.is_dir() {
        return Err(format!(
            "Source directory does not exist: {}",
            src_dir.display()
        ));
    }

    let file = create_output_file(dest)?;
    let encoder = GzEncoder::new(file, Compression::default());
    let mut builder = Builder::new(encoder);

    let root = archive_root_name.trim_end_matches('/');
    append_dir_header(&mut builder, root)?;
    append_dir_recursive(&mut builder, src_dir, root)?;

    finish_tar_gz(builder, dest)
}

pub fn write_zip_single_file(src: &Path, entry_name: &str, dest: &Path) -> Result<(), String> {
    let bytes = read_file_bytes(src)?;
    let entry = ArchiveEntry {
        name: entry_name,
        bytes: &bytes,
        mode: 0o644,
    };
    write_zip_bytes(&[entry], dest)
}

pub fn write_zip_bytes(entries: &[ArchiveEntry<'_>], dest: &Path) -> Result<(), String> {
    let file = create_output_file(dest)?;
    let mut writer = ZipWriter::new(file);

    for entry in entries {
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .unix_permissions(entry.mode);
        writer
            .start_file(entry.name, options)
            .map_err(|err| format!("Failed to start zip entry '{}': {err}", entry.name))?;
        writer
            .write_all(entry.bytes)
            .map_err(|err| format!("Failed to write zip entry '{}': {err}", entry.name))?;
    }

    writer
        .finish()
        .map_err(|err| format!("Failed to finalize {}: {err}", dest.display()))?;

    Ok(())
}

fn generate_checksums_content(dist_dir: &Path, names: &[String]) -> Result<String, String> {
    let mut content = String::new();
    for name in names {
        let digest = sha256_hex(&dist_dir.join(name))?;
        writeln!(content, "{digest}  {name}")
            .map_err(|err| format!("Failed to format checksum line: {err}"))?;
    }
    Ok(content)
}

pub fn generate_checksums(dist_dir: &Path, output_file: &Path) -> Result<String, String> {
    let mut names = collect_archive_names(dist_dir)?;
    if names.is_empty() {
        return Err(format!(
            "No release artifacts (.tar.gz, .zip, .dmg, .deb, .AppImage, .exe) found in {}",
            dist_dir.display()
        ));
    }
    names.sort();

    let content = generate_checksums_content(dist_dir, &names)?;
    ensure_parent_dir(output_file)?;
    fs::write(output_file, &content)
        .map_err(|err| format!("Failed to write {}: {err}", output_file.display()))?;
    Ok(content)
}

fn append_dir_recursive<W: Write>(
    builder: &mut Builder<W>,
    disk_dir: &Path,
    archive_prefix: &str,
) -> Result<(), String> {
    let entries = sorted_dir_entries(disk_dir)?;
    for entry in entries {
        append_dir_entry(builder, &entry, archive_prefix)?;
    }
    Ok(())
}

fn sorted_dir_entries(disk_dir: &Path) -> Result<Vec<fs::DirEntry>, String> {
    let mut entries = Vec::new();
    let dir_iter = fs::read_dir(disk_dir)
        .map_err(|err| format!("Failed to read directory {}: {err}", disk_dir.display()))?;
    for item in dir_iter {
        let entry = item.map_err(|err| {
            format!(
                "Failed to read directory entry in {}: {err}",
                disk_dir.display()
            )
        })?;
        entries.push(entry);
    }
    entries.sort_by_key(fs::DirEntry::file_name);
    Ok(entries)
}

fn append_dir_entry<W: Write>(
    builder: &mut Builder<W>,
    entry: &fs::DirEntry,
    archive_prefix: &str,
) -> Result<(), String> {
    let file_name = entry.file_name().to_string_lossy().into_owned();
    let entry_path = entry.path();
    let archive_path = format!("{archive_prefix}/{file_name}");
    let metadata = fs::symlink_metadata(&entry_path)
        .map_err(|err| format!("Failed to stat {}: {err}", entry_path.display()))?;
    let file_type = metadata.file_type();

    if file_type.is_symlink() {
        append_symlink(builder, &entry_path, &archive_path)
    } else if file_type.is_dir() {
        append_dir_header(builder, &archive_path)?;
        append_dir_recursive(builder, &entry_path, &archive_path)
    } else if file_type.is_file() {
        let bytes = read_file_bytes(&entry_path)?;
        append_regular_bytes(builder, &archive_path, &bytes, file_mode(&metadata))
    } else {
        Ok(())
    }
}

fn append_symlink<W: Write>(
    builder: &mut Builder<W>,
    entry_path: &Path,
    archive_path: &str,
) -> Result<(), String> {
    let link_target = fs::read_link(entry_path)
        .map_err(|err| format!("Failed to read symlink {}: {err}", entry_path.display()))?;
    let mut header = Header::new_gnu();
    header.set_entry_type(EntryType::Symlink);
    header.set_size(0);
    header.set_mode(0o777);
    header.set_cksum();
    builder
        .append_link(&mut header, archive_path, &link_target)
        .map_err(|err| format!("Failed to add symlink '{archive_path}': {err}"))
}

fn append_dir_header<W: Write>(builder: &mut Builder<W>, name: &str) -> Result<(), String> {
    let mut header = Header::new_gnu();
    header.set_entry_type(EntryType::Directory);
    header.set_size(0);
    header.set_mode(0o755);
    header.set_cksum();
    builder
        .append_data(&mut header, name, std::io::empty())
        .map_err(|err| format!("Failed to add directory '{name}': {err}"))
}

fn append_regular_bytes<W: Write>(
    builder: &mut Builder<W>,
    name: &str,
    bytes: &[u8],
    mode: u32,
) -> Result<(), String> {
    let mut header = Header::new_gnu();
    header.set_entry_type(EntryType::Regular);
    header.set_size(bytes.len() as u64);
    header.set_mode(mode);
    header.set_cksum();
    builder
        .append_data(&mut header, name, bytes)
        .map_err(|err| format!("Failed to add entry '{name}': {err}"))
}

fn finish_tar_gz(builder: Builder<GzEncoder<File>>, dest: &Path) -> Result<(), String> {
    let encoder = builder.into_inner().map_err(|err| {
        format!(
            "Failed to finalize tar stream for {}: {err}",
            dest.display()
        )
    })?;
    encoder.finish().map_err(|err| {
        format!(
            "Failed to finalize gzip stream for {}: {err}",
            dest.display()
        )
    })?;
    Ok(())
}

fn ensure_parent_dir(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Failed to create {}: {err}", parent.display()))?;
    }
    Ok(())
}

fn create_output_file(dest: &Path) -> Result<File, String> {
    ensure_parent_dir(dest)?;
    File::create(dest).map_err(|err| format!("Failed to create {}: {err}", dest.display()))
}

fn read_file_bytes(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))
}

#[cfg(unix)]
fn file_mode(metadata: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    let mode = metadata.permissions().mode() & 0o777;
    if mode & 0o111 != 0 { 0o755 } else { 0o644 }
}

#[cfg(not(unix))]
fn file_mode(_metadata: &fs::Metadata) -> u32 {
    0o644
}

fn collect_archive_names(dist_dir: &Path) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    for entry in sorted_dir_entries(dist_dir)? {
        if !entry.path().is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if is_release_asset_filename(&name) {
            names.push(name);
        }
    }
    Ok(names)
}

fn is_release_asset_filename(name: &str) -> bool {
    [".tar.gz", ".zip", ".dmg", ".deb", ".AppImage", ".exe"]
        .iter()
        .any(|ext| name.ends_with(ext))
}

fn sha256_hex(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|err| format!("Failed to open {}: {err}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        write!(hex, "{byte:02x}").map_err(|err| format!("Failed to format sha256 hex: {err}"))?;
    }
    Ok(hex)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::GzDecoder;
    use tar::Archive;
    use tempfile::TempDir;
    use zip::ZipArchive;

    #[test]
    fn tar_gz_single_file_preserves_content_and_executable_mode() {
        let temp = TempDir::new().expect("tempdir");
        let src = temp.path().join("bin");
        let dest = temp.path().join("out/launcher-app.tar.gz");
        fs::write(&src, b"binary-bytes").expect("write source");

        write_tar_gz_single_file(&src, "launcher-app", 0o755, &dest).expect("write tar.gz");

        let file = File::open(&dest).expect("open archive");
        let mut archive = Archive::new(GzDecoder::new(file));
        let mut entries = archive.entries().expect("entries");
        let mut entry = entries.next().expect("entry").expect("read entry");
        let path = entry.path().expect("path").to_string_lossy().into_owned();
        let mode = entry.header().mode().expect("mode");
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents).expect("read contents");

        assert_eq!(path, "launcher-app");
        assert_eq!(mode & 0o777, 0o755);
        assert_eq!(contents, b"binary-bytes");
        assert!(entries.next().is_none());
    }

    #[test]
    fn tar_gz_dir_writes_nested_structure_in_deterministic_order() {
        let temp = TempDir::new().expect("tempdir");
        let bundle = temp.path().join("stage/Dev Launcher.app");
        let macos = bundle.join("Contents/MacOS");
        let resources = bundle.join("Contents/Resources");
        fs::create_dir_all(&macos).expect("create macos");
        fs::create_dir_all(&resources).expect("create resources");
        fs::write(bundle.join("Contents/Info.plist"), b"<plist/>").expect("write plist");
        fs::write(resources.join("AppIcon.icns"), b"icns").expect("write icon");
        let binary = macos.join("launcher-app");
        fs::write(&binary, b"app-bin").expect("write binary");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&binary).expect("meta").permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&binary, perms).expect("chmod");
        }

        let dest = temp.path().join("dev-launcher-app.tar.gz");
        write_tar_gz_dir(&bundle, "Dev Launcher.app", &dest).expect("write dir archive");

        let file = File::open(&dest).expect("open archive");
        let mut archive = Archive::new(GzDecoder::new(file));
        let mut recorded = Vec::new();
        for entry in archive.entries().expect("entries") {
            let entry = entry.expect("entry");
            let name = entry.path().expect("path").to_string_lossy().into_owned();
            let mode = entry.header().mode().expect("mode") & 0o777;
            recorded.push((name, mode));
        }

        let names: Vec<&str> = recorded.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Dev Launcher.app",
                "Dev Launcher.app/Contents",
                "Dev Launcher.app/Contents/Info.plist",
                "Dev Launcher.app/Contents/MacOS",
                "Dev Launcher.app/Contents/MacOS/launcher-app",
                "Dev Launcher.app/Contents/Resources",
                "Dev Launcher.app/Contents/Resources/AppIcon.icns",
            ]
        );
        #[cfg(unix)]
        {
            let bin_mode = recorded
                .iter()
                .find(|(name, _)| name.ends_with("Contents/MacOS/launcher-app"))
                .expect("binary entry")
                .1;
            assert_eq!(bin_mode, 0o755);
        }
    }

    #[cfg(unix)]
    #[test]
    fn tar_gz_dir_preserves_relative_symlink_without_dereferencing() {
        let temp = TempDir::new().expect("tempdir");
        let bundle = temp.path().join("stage/Dev Launcher.app");
        let macos = bundle.join("Contents/MacOS");
        fs::create_dir_all(&macos).expect("create macos");
        fs::write(macos.join("launcher-app"), b"bin").expect("write binary");
        std::os::unix::fs::symlink("launcher-app", macos.join("current")).expect("create symlink");

        let dest = temp.path().join("symlink.tar.gz");
        write_tar_gz_dir(&bundle, "Dev Launcher.app", &dest).expect("write dir archive");

        let file = File::open(&dest).expect("open archive");
        let mut archive = Archive::new(GzDecoder::new(file));
        let link = archive
            .entries()
            .expect("entries")
            .map(|entry| entry.expect("entry"))
            .find(|entry| {
                entry
                    .path()
                    .expect("path")
                    .to_string_lossy()
                    .ends_with("Contents/MacOS/current")
            })
            .expect("symlink entry");

        assert_eq!(link.header().entry_type(), EntryType::Symlink);
        assert_eq!(
            link.link_name().expect("link_name").as_deref(),
            Some(Path::new("launcher-app"))
        );
    }

    #[test]
    fn zip_single_file_round_trips_content() {
        let temp = TempDir::new().expect("tempdir");
        let src = temp.path().join("launcher-app.exe");
        let dest = temp.path().join("out/launcher-app-windows.zip");
        fs::write(&src, b"windows-pe").expect("write source");

        write_zip_single_file(&src, "launcher-app.exe", &dest).expect("write zip");

        let file = File::open(&dest).expect("open zip");
        let mut archive = ZipArchive::new(file).expect("read zip");
        assert_eq!(archive.len(), 1);
        let mut entry = archive.by_index(0).expect("entry 0");
        assert_eq!(entry.name().expect("entry name"), "launcher-app.exe");
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents).expect("read contents");
        assert_eq!(contents, b"windows-pe");
    }

    #[test]
    fn generate_checksums_sorts_archives_and_ignores_other_files() {
        let temp = TempDir::new().expect("tempdir");
        let dist = temp.path().join("dist");
        fs::create_dir_all(&dist).expect("create dist");
        fs::write(dist.join("z-last.zip"), b"zzz").expect("write z");
        fs::write(dist.join("a-first.tar.gz"), b"aaa").expect("write a");
        fs::write(dist.join("app.dmg"), b"dmg").expect("write dmg");
        fs::write(dist.join("app.deb"), b"deb").expect("write deb");
        fs::write(dist.join("app.AppImage"), b"appimage").expect("write appimage");
        fs::write(dist.join("setup.exe"), b"exe").expect("write exe");
        fs::write(dist.join("notes.txt"), b"ignore").expect("write notes");
        fs::write(dist.join("README.md"), b"ignore").expect("write readme");
        fs::create_dir_all(dist.join("nested.tar.gz")).expect("create dir");
        let output = dist.join("SHA256SUMS.txt");

        let text = generate_checksums(&dist, &output).expect("generate checksums");
        let disk_text = fs::read_to_string(&output).expect("read checksums");

        assert_eq!(text, disk_text);
        let lines: Vec<&str> = text.lines().collect();
        let expected_names = [
            "a-first.tar.gz",
            "app.AppImage",
            "app.deb",
            "app.dmg",
            "setup.exe",
            "z-last.zip",
        ];
        assert_eq!(lines.len(), expected_names.len());
        for (line, name) in lines.iter().zip(expected_names.iter()) {
            assert_eq!(
                *line,
                format!("{}  {name}", sha256_hex(&dist.join(name)).expect("hash"))
            );
        }
        let (digest, _) = lines[0].split_once("  ").expect("two-space separator");
        assert_eq!(digest.len(), 64);
        assert!(
            digest
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }

    #[test]
    fn generate_checksums_errors_when_no_archives_exist() {
        let temp = TempDir::new().expect("tempdir");
        let dist = temp.path().join("empty");
        fs::create_dir_all(&dist).expect("create dist");
        fs::write(dist.join("README.md"), b"not an archive").expect("write readme");

        assert!(generate_checksums(&dist, &dist.join("SHA256SUMS.txt")).is_err());
    }
}
