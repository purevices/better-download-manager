//! Convert static playlists to an ordered list of ordinary HTTP requests.
//! Never give a network playlist, key URI, or extracted command to FFmpeg.
use super::{Failure, Source, http};
use reqwest::{
    Url,
    header::{ACCEPT, ACCEPT_LANGUAGE, HeaderValue, ORIGIN, REFERER, USER_AGENT},
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};

const MAX_PARTS: usize = 100_000;

#[derive(Deserialize)]
pub(super) struct Video {
    pub title: Option<String>,
    pub is_live: Option<bool>,
    pub live_status: Option<String>,
    pub requested_formats: Option<Vec<Format>>,
    #[serde(flatten)]
    pub format: Format,
}

#[derive(Deserialize)]
pub(super) struct Format {
    protocol: Option<String>,
    url: Option<String>,
    fragment_base_url: Option<String>,
    fragments: Option<Vec<Part>>,
    has_drm: Option<serde_json::Value>,
    http_headers: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize)]
struct Part {
    url: Option<String>,
    path: Option<String>,
}

#[derive(Clone)]
pub(super) struct Fragment {
    pub url: Url,
    pub range: Option<(u64, u64)>,
}

pub(super) struct Track {
    pub source: Source,
    pub fragments: Vec<Fragment>,
}

pub(super) fn target(base: &Source, url: Url) -> Source {
    let mut result = base.clone();
    if url.origin() != base.url.origin() {
        result.cookies = Arc::default();
        result
            .headers
            .retain(|name, _| matches!(*name, USER_AGENT | ACCEPT | ACCEPT_LANGUAGE));
    }
    result.url = url;
    result
}

fn resolve(base: &Url, relative: &str) -> Result<Url, Failure> {
    let url = base
        .join(relative)
        .map_err(|_| Failure::fatal("Invalid media fragment URL."))?;
    Ok(http::parse_url(url.as_str())?)
}

impl Format {
    pub async fn track(self, original: &Source) -> Result<Track, Failure> {
        if self
            .has_drm
            .is_some_and(|value| value != false && !value.is_null())
        {
            return Err(Failure::fatal("Protected media is not supported."));
        }
        let url = http::parse_url(
            self.url
                .as_deref()
                .ok_or_else(|| Failure::fatal("No playable media URL was found."))?,
        )?;
        let mut source = target(original, url.clone());
        if let Some(headers) = self.http_headers {
            for name in [USER_AGENT, ACCEPT, ACCEPT_LANGUAGE, REFERER, ORIGIN] {
                if let Some((_, value)) = headers
                    .iter()
                    .find(|(key, _)| name.as_str().eq_ignore_ascii_case(key))
                    && let Ok(value) = HeaderValue::try_from(value)
                {
                    source.headers.insert(name, value);
                }
            }
        }
        let fragments = match self.protocol.as_deref() {
            Some("m3u8" | "m3u8_native") => {
                let (base, body) = super::fetch::playlist(&source).await?;
                hls(&base, &body)?
            }
            Some("http_dash_segments") => {
                let base = self
                    .fragment_base_url
                    .as_deref()
                    .map(http::parse_url)
                    .transpose()?
                    .unwrap_or(url);
                let parts = self
                    .fragments
                    .ok_or_else(|| Failure::fatal("This DASH manifest has no static fragments."))?;
                if parts.len() > MAX_PARTS {
                    return Err(too_many());
                }
                parts
                    .into_iter()
                    .map(|part| {
                        let path = part
                            .url
                            .or(part.path)
                            .ok_or_else(|| Failure::fatal("Invalid DASH fragment URL."))?;
                        Ok(Fragment {
                            url: resolve(&base, &path)?,
                            range: None,
                        })
                    })
                    .collect::<Result<Vec<_>, Failure>>()?
            }
            Some("http" | "https") => vec![Fragment { url, range: None }],
            _ => {
                return Err(Failure::fatal(
                    "Choose an HTTP video or an unencrypted HLS or DASH stream.",
                ));
            }
        };
        if fragments.is_empty() {
            return Err(Failure::fatal("The media playlist is empty."));
        }
        Ok(Track { source, fragments })
    }
}

fn too_many() -> Failure {
    Failure::fatal("This playlist has too many fragments.")
}
fn malformed() -> Failure {
    Failure::fatal("Invalid or unsupported HLS playlist.")
}

// RFC 8216 quoted strings may contain commas, including signed map URLs.
fn attribute<'a>(mut input: &'a str, key: &str) -> Option<&'a str> {
    while !input.is_empty() {
        let (name, rest) = input.split_once('=')?;
        let (value, next) = if let Some(quoted) = rest.strip_prefix('"') {
            let (value, suffix) = quoted.split_once('"')?;
            (value, suffix.strip_prefix(',').unwrap_or_default())
        } else {
            rest.split_once(',').unwrap_or((rest, ""))
        };
        if name.trim() == key {
            return Some(value);
        }
        input = next;
    }
    None
}

fn parse_range(spec: &str, implicit: Option<u64>) -> Result<(u64, u64), Failure> {
    let (len, start) = if let Some((len, start)) = spec.split_once('@') {
        (len, start.parse().map_err(|_| malformed())?)
    } else {
        (spec, implicit.ok_or_else(malformed)?)
    };
    let len = len.parse::<u64>().map_err(|_| malformed())?;
    Ok((
        start,
        start
            .checked_add(len.checked_sub(1).ok_or_else(malformed)?)
            .ok_or_else(malformed)?,
    ))
}

fn hls(base: &Url, body: &str) -> Result<Vec<Fragment>, Failure> {
    let mut lines = body.trim_start_matches('\u{feff}').lines().map(str::trim);
    if lines.next() != Some("#EXTM3U") {
        return Err(malformed());
    }
    let mut result: Vec<Fragment> = Vec::new();
    let mut end = false;
    let mut pending_range = None;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        if line == "#EXT-X-ENDLIST" {
            end = true;
            continue;
        }
        if let Some(args) = line
            .strip_prefix("#EXT-X-KEY:")
            .or_else(|| line.strip_prefix("#EXT-X-SESSION-KEY:"))
        {
            if attribute(args, "METHOD") != Some("NONE") {
                return Err(Failure::fatal("Encrypted HLS playlists are not supported."));
            }
        } else if let Some(args) = line.strip_prefix("#EXT-X-MAP:") {
            let url = resolve(base, attribute(args, "URI").ok_or_else(malformed)?)?;
            let range = attribute(args, "BYTERANGE")
                .map(|s| parse_range(s, None))
                .transpose()?;
            result.push(Fragment { url, range });
        } else if let Some(spec) = line.strip_prefix("#EXT-X-BYTERANGE:") {
            if pending_range.replace(spec).is_some() {
                return Err(malformed());
            }
        } else if line.starts_with("#EXT-X-STREAM-INF:") || line.starts_with("#EXT-X-GAP") {
            return Err(malformed());
        } else if !line.starts_with('#') {
            if end {
                return Err(malformed());
            }
            let url = resolve(base, line)?;
            let implicit = result
                .last()
                .filter(|last| last.url == url)
                .and_then(|last| last.range)
                .and_then(|(_, end)| end.checked_add(1));
            let range = pending_range
                .take()
                .map(|s| parse_range(s, implicit))
                .transpose()?;
            result.push(Fragment { url, range });
        }
        if result.len() > MAX_PARTS {
            return Err(too_many());
        }
    }
    if pending_range.is_some() {
        return Err(malformed());
    }
    if !end {
        return Err(Failure::fatal(
            "Live HLS streams cannot be saved. Choose a finished video.",
        ));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn media_ranges_maps_and_rejections() {
        let base = Url::parse("https://example.org/m/list").unwrap();
        let parts = hls(&base,"#EXTM3U\n#EXT-X-MAP:URI=\"init?a=x,y\",BYTERANGE=\"8@1\"\n#EXT-X-BYTERANGE:7@3\nstream\n#EXT-X-BYTERANGE:10\nstream\n#EXT-X-ENDLIST").unwrap();
        assert_eq!(parts[0].url.as_str(), "https://example.org/m/init?a=x,y");
        assert_eq!(parts[0].range, Some((1, 8)));
        assert_eq!(parts[1].range, Some((3, 9)));
        assert_eq!(parts[2].range, Some((10, 19)));
        for body in [
            "#EXTM3U\nstill-live.ts",
            "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128\nx\n#EXT-X-ENDLIST",
            "#EXTM3U\nfile:///C:/no\n#EXT-X-ENDLIST",
            "#EXTM3U\n#EXT-X-BYTERANGE:7\nx\n#EXT-X-ENDLIST",
            "#EXTM3U\n#EXT-X-BYTERANGE:2@18446744073709551615\nx\n#EXT-X-ENDLIST",
        ] {
            assert!(hls(&base, body).is_err());
        }
    }
}
