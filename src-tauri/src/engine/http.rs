use super::{
    Headers, ProbeResult,
    hosts::{Hosts, Lease},
    names,
};
use reqwest::{Client, Response, StatusCode, Url, header::*};
use serde::{Deserialize, Serialize};
use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};

pub(super) const TRIES: u32 = 5;

#[derive(Debug, Clone, Copy)]
pub(super) enum Kind {
    Fatal,
    Retry(Option<Duration>),
    RangeIgnored,
    Unsatisfied(Option<u64>),
    Cancelled,
}

#[derive(Debug)]
pub(super) struct Failure {
    pub kind: Kind,
    pub message: String,
    pub code: Option<u16>,
}

impl Failure {
    pub fn fatal(message: impl Into<String>) -> Self {
        Self {
            kind: Kind::Fatal,
            message: message.into(),
            code: None,
        }
    }

    pub fn cancelled() -> Self {
        Self {
            kind: Kind::Cancelled,
            message: "Download paused".into(),
            code: None,
        }
    }

    pub fn transient(message: impl Into<String>) -> Self {
        Self {
            kind: Kind::Retry(None),
            message: message.into(),
            code: None,
        }
    }

    pub fn delay(&self, attempt: u32) -> Option<Duration> {
        let delay = match self.kind {
            // A long wait belongs in the job queue, not in a worker slot.
            Kind::Retry(Some(d)) if d > Duration::from_secs(10) => return None,
            Kind::Retry(Some(d)) => d + Duration::from_millis(rand::random_range(0..=150)),
            Kind::Retry(None) => {
                Duration::from_millis((300_u64 << attempt.min(4)) + rand::random_range(0..=200))
            }
            _ => return None,
        };
        transfer_log!(
            "retry #{} after {delay:?} status={:?}",
            attempt + 1,
            self.code
        );
        Some(delay)
    }

    fn status(status: StatusCode, kind: Kind) -> Self {
        Self {
            kind,
            code: Some(status.as_u16()),
            message: format!("HTTP {status}"),
        }
    }
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::fatal(message)
    }
}

impl From<std::io::Error> for Failure {
    fn from(error: std::io::Error) -> Self {
        Self::fatal(format!("File error: {error}"))
    }
}

impl From<reqwest::Error> for Failure {
    fn from(error: reqwest::Error) -> Self {
        // Signed URLs and their query tokens do not belong in human errors.
        if error.is_timeout() {
            Self::transient("The server timed out.")
        } else if error.is_connect() {
            Self::transient(
                "Could not connect to the server. Check the address and your connection.",
            )
        } else if error.is_builder() || error.is_redirect() {
            Self::fatal(error.without_url().to_string())
        } else {
            Self::transient(format!("Connection interrupted: {}", error.without_url()))
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Validators {
    pub etag: Option<String>,
    pub modified: Option<String>,
}

impl Validators {
    fn from_headers(headers: &HeaderMap) -> Self {
        Self {
            etag: value(headers, ETAG),
            modified: value(headers, LAST_MODIFIED),
        }
    }

    pub fn if_range(&self) -> Option<&str> {
        self.etag
            .as_deref()
            .filter(|s| !s.starts_with("W/"))
            .or(self.modified.as_deref())
    }

    pub fn matches(&self, other: &Self) -> bool {
        self.etag == other.etag && self.if_range().is_some() && self.if_range() == other.if_range()
    }

    fn validate(&self, headers: &HeaderMap) -> Result<(), Failure> {
        let actual = Self::from_headers(headers);
        if (self.etag.is_some() && self.etag != actual.etag)
            || (self.etag.as_deref().is_none_or(|v| v.starts_with("W/"))
                && self.modified.is_some()
                && self.modified != actual.modified)
        {
            return Err(Failure {
                kind: Kind::RangeIgnored,
                message: "The server changed the file during transfer.".into(),
                code: Some(206),
            });
        }
        Ok(())
    }
}

fn value(headers: &HeaderMap, name: HeaderName) -> Option<String> {
    headers.get(name)?.to_str().ok().map(str::to_string)
}

pub(super) fn parse_url(input: &str) -> Result<Url, String> {
    let url = Url::parse(input.trim()).map_err(|_| "Enter a valid HTTP or HTTPS URL.")?;
    if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
        return Err("Only HTTP and HTTPS downloads are supported.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Use an Authorization header instead of credentials in the URL.".into());
    }
    Ok(url)
}

pub(super) fn headers(
    input: Option<&Headers>,
    referrer: Option<&str>,
) -> Result<HeaderMap, String> {
    let mut map = HeaderMap::new();
    if let Some(headers) = input {
        for (key, val) in headers {
            let name = HeaderName::try_from(key).map_err(|_| "Invalid HTTP header name.")?;
            if matches!(
                name,
                RANGE
                    | IF_RANGE
                    | ACCEPT_ENCODING
                    | CONTENT_LENGTH
                    | TRANSFER_ENCODING
                    | HOST
                    | CONNECTION
                    | PROXY_AUTHORIZATION
                    | UPGRADE
                    | TE
                    | TRAILER
                    | IF_MATCH
                    | IF_NONE_MATCH
                    | IF_MODIFIED_SINCE
                    | IF_UNMODIFIED_SINCE
            ) {
                continue;
            }
            let mut value = HeaderValue::from_str(val)
                .map_err(|_| format!("Invalid value for header {key}."))?;
            value.set_sensitive(true);
            map.insert(name, value);
        }
    }
    if let Some(referrer) = referrer.filter(|s| !s.trim().is_empty()) {
        let url = parse_url(referrer)?;
        map.insert(
            REFERER,
            HeaderValue::from_str(url.as_str()).map_err(|_| "Invalid referrer.")?,
        );
    }
    Ok(map)
}

pub(super) fn client() -> Result<Client, Failure> {
    // A separate pool per worker keeps HTTP/2 streams on independent TCP flows.
    Ok(Client::builder()
        .user_agent(concat!("BetterDownloadManager/", env!("CARGO_PKG_VERSION")))
        .no_gzip()
        .no_deflate()
        .no_brotli()
        .no_zstd()
        .http2_adaptive_window(true)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .pool_idle_timeout(Duration::from_secs(45))
        .retry(reqwest::retry::never())
        .redirect(reqwest::redirect::Policy::none())
        .build()?)
}

#[derive(Clone)]
pub(super) struct Source {
    pub url: Url,
    pub headers: HeaderMap,
    pub cookies: Arc<Vec<super::DownloadCookie>>,
    pub hosts: Arc<Hosts>,
    pub ceiling: u32,
}

pub(super) struct Reply {
    pub response: Response,
    pub lease: Lease,
}

pub(super) struct Probe {
    pub result: ProbeResult,
    pub server_checksum: Option<String>,
    pub validators: Validators,
    pub status: u16,
    // Reuse the probe's full body for servers without range support. Some
    // signed URLs are single use, and an extra GET can invalidate the link.
    pub stream: Option<Reply>,
}

impl Source {
    pub async fn get(
        &self,
        client: &Client,
        range: Option<(u64, u64)>,
        if_range: Option<&str>,
    ) -> Result<Reply, Failure> {
        let mut url = self.url.clone();
        let mut headers = self.headers.clone();
        for hop in 0..=10 {
            let lease = self.hosts.acquire(&url, self.ceiling).await;
            transfer_log!(
                "connect host={} range={range:?}",
                url.host_str().unwrap_or_default()
            );
            let mut req = client
                .get(url.clone())
                .headers(headers.clone())
                .header(ACCEPT_ENCODING, "identity");
            if !self.cookies.is_empty()
                && url.origin() == self.url.origin()
                && let Some(cookie) = super::cookies::header(&self.cookies, &url)
            {
                req = req.header(COOKIE, cookie);
            }
            if let Some((start, end)) = range {
                req = req.header(RANGE, format!("bytes={start}-{end}"));
                if let Some(tag) = if_range {
                    req = req.header(IF_RANGE, tag);
                }
            }
            let response = req.send().await.inspect_err(|e| {
                if e.is_connect() || e.is_timeout() {
                    lease.back_off(Duration::from_millis(300));
                }
            })?;
            let status = response.status();
            transfer_log!(
                "response {:?} {status} remote={:?} range={range:?}",
                response.version(),
                response.remote_addr()
            );
            if matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
                if hop == 10 {
                    return Err(Failure::fatal("Too many redirects (maximum 10)."));
                }
                let location = value(response.headers(), LOCATION)
                    .ok_or_else(|| Failure::fatal("Redirect has no Location header."))?;
                let next = url
                    .join(&location)
                    .map_err(|_| Failure::fatal("Invalid redirect location."))?;
                if url.origin() != next.origin() {
                    // Never forward cookies, authorization or arbitrary private
                    // headers supplied by the caller to a different origin.
                    headers.clear();
                }
                url = parse_url(next.as_str())?;
                continue;
            }
            if matches!(status.as_u16(), 429 | 503) {
                let delay = value(response.headers(), RETRY_AFTER)
                    .as_deref()
                    .and_then(retry_after);
                lease.back_off(delay.unwrap_or(Duration::from_millis(500)));
                return Err(Failure::status(status, Kind::Retry(delay)));
            }
            if status == StatusCode::RANGE_NOT_SATISFIABLE {
                let total = value(response.headers(), CONTENT_RANGE)
                    .and_then(|v| v.strip_prefix("bytes */")?.parse().ok());
                return Err(Failure::status(status, Kind::Unsatisfied(total)));
            }
            if status.is_server_error() || status == StatusCode::REQUEST_TIMEOUT {
                return Err(Failure::status(status, Kind::Retry(None)));
            }
            if !matches!(status.as_u16(), 200 | 206) {
                return Err(Failure::status(status, Kind::Fatal));
            }
            if response
                .headers()
                .get(CONTENT_ENCODING)
                .is_some_and(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
            {
                return Err(Failure::fatal(
                    "The server ignored Accept-Encoding: identity.",
                ));
            }
            return Ok(Reply { response, lease });
        }
        Err(Failure::fatal("Too many redirects."))
    }

    pub async fn probe(&self, client: &Client, single: bool) -> Result<Probe, Failure> {
        for attempt in 0..TRIES {
            match self.probe_once(client, single).await {
                Err(e) if attempt + 1 < TRIES => {
                    let Some(delay) = e.delay(attempt) else {
                        return Err(e);
                    };
                    tokio::time::sleep(delay).await;
                }
                result => return result,
            }
        }
        Err(Failure::fatal("Retry limit reached."))
    }

    async fn probe_once(&self, client: &Client, single: bool) -> Result<Probe, Failure> {
        let mut reply = self.get(client, (!single).then_some((0, 0)), None).await?;
        let response = &mut reply.response;
        let status = response.status();
        let resumable = status == StatusCode::PARTIAL_CONTENT;
        let total_bytes = if resumable {
            if single {
                return Err(Failure::fatal(
                    "Server sent a partial response to a full request.",
                ));
            }
            Some(check_range(response, 0, 0, None, None)?)
        } else {
            response.content_length()
        };
        if total_bytes.is_some_and(|n| n > i64::MAX as u64) {
            return Err(Failure::fatal("File is too large for the filesystem."));
        }
        let validators = Validators::from_headers(response.headers());
        let file_name = names::filename(
            response.url(),
            value(response.headers(), CONTENT_DISPOSITION).as_deref(),
        );
        let mime = value(response.headers(), CONTENT_TYPE).map(|m| {
            m.split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
        });
        let result = ProbeResult {
            url: self.url.to_string(),
            final_url: response.url().to_string(),
            category: names::category(&file_name, mime.as_deref()),
            mime,
            file_name,
            total_bytes,
            resumable,
        };
        if resumable && response.chunk().await?.is_none_or(|c| c.len() != 1) {
            return Err(Failure::transient(
                "The server returned an incomplete range probe.",
            ));
        }
        Ok(Probe {
            server_checksum: super::checksum::from_headers(response.headers(), !resumable),
            result,
            validators,
            status: status.as_u16(),
            stream: (!resumable).then_some(reply),
        })
    }
}

fn retry_after(value: &str) -> Option<Duration> {
    let value = value.trim();
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    httpdate::parse_http_date(value)
        .ok()
        .map(|date| date.duration_since(SystemTime::now()).unwrap_or_default())
}

pub(super) fn check_range(
    response: &Response,
    start: u64,
    end: u64,
    total: Option<u64>,
    validators: Option<&Validators>,
) -> Result<u64, Failure> {
    if response.status() == StatusCode::OK {
        return Err(Failure {
            kind: Kind::RangeIgnored,
            code: Some(200),
            message: "Server stopped supporting ranges.".into(),
        });
    }
    let range = value(response.headers(), CONTENT_RANGE).and_then(|v| parse_range(&v));
    let Some((a, b, size)) = range else {
        return Err(Failure::fatal(
            "Invalid Content-Range on a partial response.",
        ));
    };
    if a != start
        || b != end
        || b >= size
        || total.is_some_and(|n| size != n)
        || response.content_length().is_some_and(|n| n != b - a + 1)
    {
        return Err(Failure::fatal(
            "The server returned a different byte range or file size.",
        ));
    }
    if let Some(v) = validators {
        v.validate(response.headers())?;
    }
    transfer_log!("206 validated bytes={start}-{end}/{size}");
    Ok(size)
}

fn parse_range(header: &str) -> Option<(u64, u64, u64)> {
    let (unit, interval) = header.trim().split_once(' ')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (range, total) = interval.split_once('/')?;
    let (a, b) = range.split_once('-')?;
    let (a, b, total) = (a.parse().ok()?, b.parse().ok()?, total.parse().ok()?);
    (a <= b && b < total).then_some((a, b, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn range_request_over_http2() {
        use axum::{Router, body::Body, http::Version};
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test server");
        let url = Url::parse(&format!(
            "http://{}/file",
            socket.local_addr().expect("address")
        ))
        .expect("URL");
        let app = Router::new().fallback(|version: Version, headers: HeaderMap| async move {
            assert_eq!(version, Version::HTTP_2);
            assert_eq!(headers[ACCEPT_ENCODING], "identity");
            assert_eq!(headers[RANGE], "bytes=0-0");
            axum::http::Response::builder()
                .status(206)
                .header(CONTENT_RANGE, "bytes 0-0/5")
                .header(ETAG, "\"h2\"")
                .body(Body::from("h"))
                .expect("response")
        });
        let server = tokio::spawn(async move { axum::serve(socket, app).await.expect("serve") });
        // Cleartext prior knowledge is strictly for this loopback fixture.
        // Production uses rustls ALPN for HTTPS and keeps HTTP/1.1 enabled.
        let client = Client::builder()
            .http2_prior_knowledge()
            .build()
            .expect("HTTP/2 client");
        let source = Source {
            url,
            headers: HeaderMap::new(),
            cookies: Arc::default(),
            hosts: Arc::default(),
            ceiling: 8,
        };
        let result = source
            .probe(&client, false)
            .await
            .expect("HTTP/2 range probe");
        assert!(result.result.resumable);
        assert_eq!(result.result.total_bytes, Some(5));
        assert_eq!(result.validators.if_range(), Some("\"h2\""));
        server.abort();
    }

    #[test]
    fn strict_ranges_and_validators() {
        assert_eq!(parse_range("bytes 0-0/123"), Some((0, 0, 123)));
        for bad in [
            "bytes 1-0/2",
            "bytes 2-3/3",
            "bytes 1-1/*",
            "bytes */12",
            "other 0-1/2",
        ] {
            assert!(parse_range(bad).is_none());
        }
        let mut weak = Validators {
            etag: Some("W/\"v1\"".into()),
            modified: None,
        };
        assert!(weak.if_range().is_none());
        weak.modified = Some("Wed, 21 Oct 2015 07:28:00 GMT".into());
        assert!(weak.matches(&weak));
        assert_eq!(retry_after("12"), Some(Duration::from_secs(12)));
        assert_eq!(
            retry_after("Wed, 21 Oct 2015 07:28:00 GMT"),
            Some(Duration::ZERO)
        );
    }
}
