use super::{http::Failure, store::Record};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::header::HeaderMap;
use sha2::{Digest, Sha256, Sha512};
use std::{fs::File, io::Read};
use tokio_util::sync::CancellationToken;

pub fn normalize(input: &str) -> Result<String, String> {
    let text = input.trim();
    if !matches!(text.len(), 64 | 128) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Enter a SHA-256 or SHA-512 checksum in hexadecimal.".into());
    }
    Ok(text.to_ascii_lowercase())
}

pub(super) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(result, "{b:02x}");
    }
    result
}

// Content-Digest on a 206 describes just the range. Repr-Digest is defined
// over the whole representation, including when this is a one-byte probe.
pub fn from_headers(headers: &HeaderMap, full: bool) -> Option<String> {
    for field in ["repr-digest", "digest", "content-digest"] {
        if field == "content-digest" && !full {
            continue;
        }
        for header in headers.get_all(field) {
            let Ok(text) = header.to_str() else { continue };
            for item in text.split(',') {
                let Some((alg, value)) = item.trim().split_once('=') else {
                    continue;
                };
                let size = match alg.trim().to_ascii_lowercase().as_str() {
                    "sha-256" => 32,
                    "sha-512" => 64,
                    _ => continue,
                };
                if let Ok(bytes) = STANDARD.decode(value.trim().trim_matches(':'))
                    && bytes.len() == size
                {
                    return Some(hex(&bytes));
                }
            }
        }
    }
    for (key, len) in [
        ("x-checksum-sha256", 64),
        ("x-checksum-sha512", 128),
        ("x-linked-etag", 64),
    ] {
        if let Some(raw) = headers.get(key).and_then(|v| v.to_str().ok())
            && let Ok(digest) = normalize(raw.trim_matches('"'))
            && digest.len() == len
        {
            return Some(digest);
        }
    }
    None
}

pub fn digest(
    record: &Record,
    completed: bool,
    length: usize,
    stop: &CancellationToken,
) -> Result<String, Failure> {
    let d = &record.download;
    let path = if completed { d.path() } else { d.part() };
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
    }
    let mut file = options.open(path)?;
    if Some(crate::platform::file_id(&file)?) != record.file_id
        || Some(file.metadata()?.len()) != d.total_bytes
    {
        return Err(Failure::fatal("The file was replaced or its size changed."));
    }
    fn hash<D: Digest>(
        mut hasher: D,
        file: &mut File,
        stop: &CancellationToken,
    ) -> Result<String, Failure> {
        let mut buf = vec![0; 1024 * 1024];
        loop {
            if stop.is_cancelled() {
                return Err(Failure::cancelled());
            }
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hex(&hasher.finalize()))
    }
    if length == 128 {
        hash(Sha512::new(), &mut file, stop)
    } else {
        hash(Sha256::new(), &mut file, stop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn range_hashes_are_not_whole_file_checksums() {
        let mut h = HeaderMap::new();
        let digest = format!("sha-256=:{}:", STANDARD.encode([0xab; 32]));
        h.insert("content-digest", digest.parse().unwrap());
        assert_eq!(from_headers(&h, false), None);
        assert_eq!(from_headers(&h, true), Some("ab".repeat(32)));
        h.insert("repr-digest", digest.parse().unwrap());
        assert_eq!(from_headers(&h, false), Some("ab".repeat(32)));
        assert!(normalize(&"z".repeat(64)).is_err());
    }
}
