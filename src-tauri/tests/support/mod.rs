use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, State},
    http::{HeaderMap, Method, Response, StatusCode, Uri, header::*},
};
use better_download_manager::engine::*;
use bytes::Bytes;
use futures_util::stream;
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use std::{
    io,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicUsize, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};
use tempfile::TempDir;
use tokio::{net::TcpListener, task::JoinHandle, time::sleep};

pub const MIB: usize = 1024 * 1024;
pub const CHUNK: usize = 64 * 1024;

#[derive(Clone, Debug)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub headers: HeaderMap,
    pub peer: SocketAddr,
    pub range: Option<(usize, usize)>,
    pub at: Instant,
}

impl Request {
    pub fn probe(&self) -> bool {
        self.range == Some((0, 0))
    }
}

pub struct Fixture {
    pub payload: Mutex<Bytes>,
    pub version: AtomicUsize,
    pub delay_ms: AtomicU64,
    pub expired: AtomicU16,
    pub failed_once: AtomicBool,
    slots: Arc<tokio::sync::Semaphore>,
    pub throttled: AtomicUsize,
    pub log: Mutex<Vec<Request>>,
    pub redirect: Mutex<String>,
}

pub struct Server {
    pub state: Arc<Fixture>,
    pub base: String,
    task: JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Server {
    pub async fn new(size: usize, delay_ms: u64) -> Self {
        let state = Arc::new(Fixture {
            payload: Mutex::new(payload(size, 1)),
            version: AtomicUsize::new(1),
            delay_ms: AtomicU64::new(delay_ms),
            expired: AtomicU16::new(0),
            failed_once: AtomicBool::new(false),
            slots: Arc::new(tokio::sync::Semaphore::new(2)),
            throttled: AtomicUsize::new(0),
            log: Mutex::new(Vec::new()),
            redirect: Mutex::new("/file".to_string()),
        });
        let app = Router::new().fallback(handler).with_state(state.clone());
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind local test server");
        let base = format!("http://{}", listener.local_addr().expect("server address"));
        let task = tokio::spawn(async move {
            axum::serve(
                listener,
                app.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .expect("serve test fixture");
        });
        Self { state, base, task }
    }

    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    pub fn request(&self, path: &str) -> AddDownloadRequest {
        AddDownloadRequest {
            url: self.url(path),
            file_name: None,
            save_dir: None,
            headers: None,
            referrer: None,
            speed_limit_bps: None,
            expected_checksum: None,
            kind: DownloadKind::Http,
            start_paused: false,
            priority: Priority::Normal,
            connections: Some(2),
        }
    }

    pub fn log(&self) -> Vec<Request> {
        self.state.log.lock().clone()
    }
    pub fn clear(&self) {
        self.state.log.lock().clear();
    }
    pub fn update(&self, size: usize, version: usize) {
        *self.state.payload.lock() = payload(size, version);
        self.state.version.store(version, SeqCst);
    }

    pub fn verify(&self, download: &Download) -> PathBuf {
        assert_eq!(download.status, DownloadStatus::Completed, "{download:?}");
        let file = Path::new(&download.save_dir).join(&download.file_name);
        let actual = std::fs::read(&file).expect("read completed file");
        let expected = self.state.payload.lock();
        assert_eq!(download.downloaded_bytes, expected.len() as u64);
        assert_eq!(download.total_bytes, Some(expected.len() as u64));
        assert_eq!(actual.len(), expected.len());
        assert_eq!(
            Sha256::digest(&actual),
            Sha256::digest(&*expected),
            "content mismatch"
        );
        assert!(
            !Path::new(&download.save_dir)
                .join(format!("{}.part", download.file_name))
                .exists()
        );
        file
    }
}

fn payload(size: usize, version: usize) -> Bytes {
    // Each 4 KiB block and each generation has a different pattern. A wrong
    // 64 KiB split or a mix of versions cannot pass the digest check.
    let mut bytes = vec![0; size];
    for (i, block) in bytes.chunks_mut(4096).enumerate() {
        block.fill((i * 137 + version * 19) as u8);
        let stamp = i.to_le_bytes();
        let n = stamp.len().min(block.len());
        block[..n].copy_from_slice(&stamp[..n]);
    }
    bytes.into()
}

async fn handler(
    State(state): State<Arc<Fixture>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
) -> Response<Body> {
    let path = uri.path();
    let range = headers.get(RANGE).and_then(|r| {
        let (a, b) = r.to_str().ok()?.strip_prefix("bytes=")?.split_once('-')?;
        Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?))
    });
    let req = Request {
        method,
        path: path.to_owned(),
        peer,
        range,
        headers,
        at: Instant::now(),
    };
    let probe = req.probe();
    let part = range.is_some() && !probe;
    state.log.lock().push(req);
    let response = Response::builder();
    let empty = |code| {
        Response::builder()
            .status(code)
            .body(Body::empty())
            .expect("empty response")
    };
    if path == "/redirect" || path == "/loop" {
        let dest = if path == "/loop" {
            path.to_string()
        } else {
            state.redirect.lock().clone()
        };
        return response
            .status(302)
            .header(LOCATION, dest)
            .body(Body::empty())
            .expect("redirect");
    }
    let expired = state.expired.load(SeqCst);
    if expired != 0 && path != "/fresh" {
        return empty(expired);
    }
    if path == "/forbidden" {
        return empty(403);
    }
    if path == "/recover-job" && state.log.lock().len() <= 5 {
        return response
            .status(503)
            .header(RETRY_AFTER, "0")
            .body(Body::empty())
            .unwrap();
    }
    if path == "/error" {
        return empty(500);
    }
    if (path == "/retry" || path == "/busy" || (path == "/retry-part" && part))
        && !state.failed_once.swap(true, SeqCst)
    {
        return response
            .status(if path == "/busy" { 429 } else { 503 })
            .header(RETRY_AFTER, "1")
            .body(Body::empty())
            .expect("backoff");
    }
    if path == "/wait" {
        return response
            .status(503)
            .header(RETRY_AFTER, "120")
            .body(Body::empty())
            .expect("long backoff");
    }
    // Hold the permit until the body finishes or the client drops it.
    let slot = if part && path == "/capped" {
        let Ok(permit) = state.slots.clone().try_acquire_owned() else {
            state.throttled.fetch_add(1, SeqCst);
            return response
                .status(429)
                .header(RETRY_AFTER, "1")
                .body(Body::empty())
                .unwrap();
        };
        Some(permit)
    } else {
        None
    };
    let payload = state.payload.lock().clone();
    let total = payload.len();
    if part && range.is_some_and(|(start, _)| start != 0 && start != total / 2) {
        match path {
            "/deny-helper" => {
                return response
                    .status(429)
                    .header(RETRY_AFTER, "10")
                    .body(Body::empty())
                    .expect("decline speculative request");
            }
            "/late-helper" => sleep(Duration::from_secs(10)).await,
            _ => {}
        }
    }
    let version = state.version.load(SeqCst);
    let supports = !matches!(path, "/ignore" | "/chunked") && !(path == "/switch" && part);
    if supports
        && let Some((start, end)) = range
        && (start >= total
            || end >= total
            || (part && path == "/unsatisfied")
            || path == "/range416")
    {
        return response
            .status(416)
            .header(CONTENT_RANGE, format!("bytes */{total}"))
            .body(Body::empty())
            .expect("416");
    }

    let mut response = response.header(CONTENT_TYPE, "application/zip").header(
        CONTENT_DISPOSITION,
        "attachment; filename=wrong; filename*=UTF-8''test%20file.zip",
    );
    if path == "/checksum" || path == "/wrong-checksum" {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let hash = Sha256::digest(if path == "/checksum" {
            &payload[..]
        } else {
            b"wrong"
        });
        response = response.header(
            "repr-digest",
            format!("sha-256=:{}:", STANDARD.encode(hash)),
        );
    }
    if path != "/unvalidated" {
        response = response.header(LAST_MODIFIED, "Wed, 21 Oct 2015 07:28:00 GMT");
    }
    if !matches!(path, "/modified" | "/unvalidated") {
        let bad_etag = path == "/etag-mismatch" && part;
        response = response.header(
            ETAG,
            if bad_etag {
                "\"other\"".into()
            } else {
                format!("\"rev-{version}\"")
            },
        );
    }
    let (start, stop) = if let Some((start, end)) = range.filter(|_| supports) {
        let a = if part && path == "/bad" {
            start + 1
        } else {
            start
        };
        let size = if part && path == "/wrong-total" {
            total + 1
        } else {
            total
        };
        response = response
            .status(StatusCode::PARTIAL_CONTENT)
            .header(CONTENT_RANGE, format!("bytes {a}-{end}/{size}"));
        (start, end + 1)
    } else {
        (0, total)
    };
    if path != "/chunked" {
        response = response.header(CONTENT_LENGTH, stop - start);
    }
    let data = payload.slice(start..stop);
    let mut delay = state.delay_ms.load(SeqCst);
    if probe && supports {
        delay = 0;
    }
    if matches!(path, "/skew" | "/deny-helper" | "/late-helper") && part && start == 0 {
        delay = 30;
    }
    let stall = path == "/stall" && part && start == 0 && !state.failed_once.swap(true, SeqCst);
    let reset = path == "/reset" && part && !state.failed_once.swap(true, SeqCst);
    // /tail-stall: whichever response first reaches the final 1.5 MiB stops
    // sending (once). That leaves a lone connection with a tail too small to
    // split, which only zero-progress detection can rescue before the timeout.
    let tail_stall = (path == "/tail-stall").then(|| (start, total, state.clone()));
    if path == "/tail-stall" {
        delay = delay.max(2);
    }
    if delay == 0 && path != "/chunked" && !reset && !stall {
        return response.body(Body::from(data)).expect("full body");
    }
    let stream = stream::unfold((data, 0, slot), move |(data, offset, slot)| {
        let tail_stall = tail_stall.clone();
        async move {
            if offset >= data.len() {
                return None;
            }
            if offset > 0 && reset {
                return Some((
                    Err(io::Error::new(io::ErrorKind::ConnectionReset, "test reset")),
                    (data, usize::MAX, slot),
                ));
            }
            if offset > 0 && stall {
                sleep(Duration::from_secs(60)).await;
            }
            if let Some((start, total, state)) = &tail_stall
                && start + offset >= total - 3 * MIB / 2
                && !state.failed_once.swap(true, SeqCst)
            {
                sleep(Duration::from_secs(60)).await;
            }
            if delay > 0 {
                sleep(Duration::from_millis(delay)).await;
            }
            let end = data.len().min(offset + CHUNK);
            Some((Ok(data.slice(offset..end)), (data, end, slot)))
        }
    });
    response
        .body(Body::from_stream(stream))
        .expect("stream response")
}

pub async fn profile() -> (TempDir, Engine) {
    let temp = tempfile::tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("target"))
        .expect("temporary profile");
    let engine = Engine::open(temp.path()).expect("open engine");
    let mut settings = engine.get_settings().await.expect("settings");
    settings.download_dir = temp.path().join("files").to_string_lossy().into_owned();
    settings.prevent_sleep = false;
    engine
        .update_settings(settings)
        .await
        .expect("save settings");
    (temp, engine)
}

pub async fn wait_until(
    engine: &Engine,
    id: &str,
    condition: impl Fn(&DownloadDetail) -> bool,
) -> DownloadDetail {
    let deadline = Instant::now() + Duration::from_secs(25);
    loop {
        let detail = engine
            .get_download_detail(id.to_owned())
            .await
            .expect("fetch detail");
        if condition(&detail) {
            return detail;
        }
        assert!(
            Instant::now() < deadline
                && !matches!(
                    detail.download.status,
                    DownloadStatus::Error
                        | DownloadStatus::Completed
                        | DownloadStatus::NeedsRefresh
                ),
            "unexpected state or test timeout: {detail:#?}"
        );
        sleep(Duration::from_millis(15)).await;
    }
}

pub async fn completed(engine: &Engine, id: &str) -> Download {
    wait_until(engine, id, |d| {
        d.download.status == DownloadStatus::Completed
    })
    .await
    .download
}

pub async fn paused_part(engine: &Engine, request: AddDownloadRequest) -> DownloadDetail {
    let id = engine.add_download(request).await.expect("add transfer").id;
    wait_until(engine, &id, |d| {
        d.download.downloaded_bytes >= 4 * CHUNK as u64 && d.download.connections > 0
    })
    .await;
    engine
        .pause_download(id.clone())
        .await
        .expect("pause with sync");
    let detail = engine.get_download_detail(id).await.expect("paused detail");
    assert_eq!(detail.download.status, DownloadStatus::Paused);
    assert_eq!(detail.download.connections, 0);
    assert!(detail.download.downloaded_bytes > 0);
    assert_eq!(
        detail.download.downloaded_bytes,
        detail.segments.iter().map(|s| s.downloaded).sum::<u64>()
    );
    detail
}
