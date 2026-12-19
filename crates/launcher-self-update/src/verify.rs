use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::SelfUpdateError;

const SHA256_HEX_LEN: usize = 64;
const HASH_BUFFER_BYTES: usize = 64 * 1024;

pub fn parse_sha256_sums(contents: &str, asset_name: &str) -> Option<String> {
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((digest, raw_name)) = split_checksum_line(trimmed) else {
            continue;
        };
        let normalized_name = raw_name.trim_start_matches('*').trim_start_matches("./");
        if normalized_name == asset_name && is_valid_sha256_hex(digest) {
            return Some(digest.to_ascii_lowercase());
        }
    }
    None
}

fn split_checksum_line(line: &str) -> Option<(&str, &str)> {
    let (digest, rest) = line.split_once(char::is_whitespace)?;
    let name = rest.trim_start();
    (!name.is_empty()).then_some((digest, name))
}

fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == SHA256_HEX_LEN && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub fn compute_file_sha256(path: &Path) -> Result<String, SelfUpdateError> {
    let file = File::open(path).map_err(|source| SelfUpdateError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = vec![0_u8; HASH_BUFFER_BYTES];
    loop {
        let count = reader
            .read(&mut buf)
            .map_err(|source| SelfUpdateError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if count == 0 {
            break;
        }
        hasher.update(&buf[..count]);
    }
    Ok(format_hex_lower(&hasher.finalize()))
}

fn format_hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(hex_nibble(byte >> 4));
        out.push(hex_nibble(byte & 0x0f));
    }
    out
}

fn hex_nibble(value: u8) -> char {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    HEX[usize::from(value)] as char
}

pub fn verify_file_sha256(
    path: &Path,
    asset_name: &str,
    expected_hex: &str,
) -> Result<(), SelfUpdateError> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    let actual = compute_file_sha256(path)?;
    if !constant_time_eq(actual.as_bytes(), expected.as_bytes()) {
        return Err(SelfUpdateError::ChecksumMismatch {
            asset: asset_name.to_owned(),
            expected,
            actual,
        });
    }
    Ok(())
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}
