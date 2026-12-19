use super::Category;
use percent_encoding::percent_decode_str;
use reqwest::Url;
use std::path::Path;

pub(super) fn category(name: &str, mime: Option<&str>) -> Category {
    use Category::*;
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e)
        .unwrap_or_default()
        .to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "mpg" | "mpeg" | "wmv" | "flv" | "ts" => {
            Video
        }
        "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" | "wma" | "aiff" => Audio,
        "zip" | "7z" | "rar" | "gz" | "xz" | "bz2" | "tar" | "tgz" | "zst" | "iso" | "cab" => {
            Archive
        }
        "exe" | "msi" | "msix" | "appx" | "apk" | "dmg" | "deb" | "rpm" | "bat" | "cmd" | "jar"
        | "ps1" => Program,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "rtf"
        | "epub" | "md" | "odt" => Document,
        "jpg" | "jpeg" | "png" | "bmp" | "gif" | "webp" | "svg" | "avif" | "heic" | "tif"
        | "tiff" | "ico" => Image,
        _ => match mime
            .unwrap_or_default()
            .split(';')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            m if m.starts_with("video/") => Video,
            m if m.starts_with("audio/") => Audio,
            m if m.starts_with("image/") => Image,
            m if m.starts_with("text/") || m.contains("officedocument") => Document,
            "application/pdf" | "application/msword" | "application/epub+zip" => Document,
            "application/zip"
            | "application/x-7z-compressed"
            | "application/gzip"
            | "application/x-rar-compressed"
            | "application/x-tar" => Archive,
            "application/x-msdownload" | "application/vnd.microsoft.portable-executable" => Program,
            _ => Other,
        },
    }
}

// Discard path components from *untrusted* server and UI suggestions, forbid
// NTFS streams, and leave room for " (123).part" in a Windows path component.
pub(super) fn safe_name(input: &str) -> String {
    let leaf = input.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut name: String = leaf
        .chars()
        .map(|c| match c {
            '<'
            | '>'
            | ':'
            | '"'
            | '|'
            | '?'
            | '*'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => '_',
            _ if c.is_control() => '_',
            _ => c,
        })
        .collect();
    name = name.trim().trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() {
        return "download".into();
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let numbered = base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"));
    if matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || numbered.is_some_and(|s| {
        matches!(
            s,
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
        )
    }) {
        name.insert(0, '_');
    }
    if name.len() > 228 {
        let suffix = name
            .rfind('.')
            .filter(|&i| name.len() - i <= 24)
            .map(|i| name[i..].to_string())
            .unwrap_or_default();
        name.truncate(name.floor_char_boundary(228 - suffix.len()));
        name.push_str(&suffix);
    }
    name.trim_end_matches(['.', ' ']).to_string()
}

pub(super) fn numbered(name: &str, n: u32) -> String {
    if n == 0 {
        return name.to_string();
    }
    let path = Path::new(name);
    match (
        path.file_stem().and_then(|s| s.to_str()),
        path.extension().and_then(|s| s.to_str()),
    ) {
        (Some(stem), Some(ext)) => format!("{stem} ({n}).{ext}"),
        _ => format!("{name} ({n})"),
    }
}

pub(super) fn filename(url: &Url, disposition: Option<&str>) -> String {
    if let Some(name) = disposition.and_then(disposition_name) {
        return safe_name(&name);
    }
    let last = url
        .path_segments()
        .and_then(|mut s| s.next_back())
        .unwrap_or_default();
    safe_name(&percent_decode_str(last).decode_utf8_lossy())
}

fn extended_name(value: &str) -> Option<String> {
    let (charset, rest) = value.split_once('\'')?;
    let (_, data) = rest.split_once('\'')?;
    let decoded = percent_decode_str(data);
    match charset.to_ascii_lowercase().as_str() {
        "utf-8" => decoded.decode_utf8().ok().map(|s| s.into_owned()),
        "iso-8859-1" => Some(decoded.map(char::from).collect()),
        _ => None,
    }
}

// RFC 6266 quoted strings may contain semicolons and escaped quotes. The
// RFC 5987 extended parameter wins even if a plain fallback appeared first.
fn disposition_name(header: &str) -> Option<String> {
    let mut fallback = None;
    let mut quoted = false;
    let mut escaped = false;
    let mut param = String::new();
    for c in header.chars().chain(std::iter::once(';')) {
        match c {
            _ if escaped => {
                param.push(c);
                escaped = false;
            }
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ';' if !quoted => {
                if let Some((key, value)) = param.split_once('=') {
                    let key = key.trim();
                    let value = value.trim();
                    if key.eq_ignore_ascii_case("filename*") {
                        if let Some(name) = extended_name(value).filter(|s| !s.trim().is_empty()) {
                            return Some(name);
                        }
                    } else if key.eq_ignore_ascii_case("filename") && !value.is_empty() {
                        fallback = Some(value.to_string());
                    }
                }
                param.clear();
            }
            _ => param.push(c),
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_leaf_only_and_windows_safe() {
        assert_eq!(safe_name(r"..\path\file:name?.zip "), "file_name_.zip");
        assert_eq!(safe_name("..."), "download");
        assert_eq!(safe_name("lpt².txt"), "_lpt².txt");
        assert_eq!(safe_name("NuL .exe"), "_NuL .exe");
        assert_eq!(numbered("a.b.mp4", 3), "a.b (3).mp4");
        assert!(safe_name(&format!("{}.pdf", "é".repeat(200))).ends_with(".pdf"));
    }

    #[test]
    fn disposition_and_url_decoding() {
        let url = Url::parse("https://example.org/a%20b.jpg?test=1").expect("URL");
        assert_eq!(
            filename(&url, Some("attachment; filename=\"a;b.txt\"")),
            "a;b.txt"
        );
        assert_eq!(
            filename(
                &url,
                Some("inline; filename=old; FILENAME*=UTF-8'en'%E2%9C%93.zip")
            ),
            "✓.zip"
        );
        assert_eq!(
            filename(&url, Some("attachment; filename*=ISO-8859-1''caf%E9")),
            "café"
        );
        assert_eq!(filename(&url, None), "a b.jpg");
    }
}
