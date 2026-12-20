#[path = "cases/control.rs"]
mod control;
#[path = "cases/everyday.rs"]
mod everyday;
#[cfg(all(windows, feature = "desktop"))]
#[path = "cases/extension.rs"]
mod extension;
#[path = "cases/media.rs"]
mod media;
#[path = "cases/recovery.rs"]
mod recovery;
#[path = "cases/resilience.rs"]
mod resilience;
mod support;
#[path = "cases/throughput.rs"]
mod throughput;
#[cfg(feature = "torrents")]
#[path = "cases/torrents.rs"]
mod torrents;

use better_download_manager::engine::*;
use reqwest::header::*;
use rusqlite::Connection as Db;
use std::{
    collections::HashSet,
    fs,
    path::Path,
    sync::atomic::Ordering::SeqCst,
    time::{Duration, Instant},
};
use support::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn segmented_work_stealing_and_digest() {
    let server = Server::new(12 * MIB + 37, 4).await;
    let (_dir, engine) = profile().await;
    let mut req = server.request("/skew");
    req.referrer = Some(server.url("/page"));
    let id = engine.add_download(req).await.expect("add").id;
    let detail = wait_until(&engine, &id, |d| {
        d.download.connections == 2 && d.connections.iter().all(|c| c.speed_bps > 0)
    })
    .await;
    assert_eq!(detail.connections.len(), 2);
    assert!(detail.download.speed_bps > 0);
    for c in &detail.connections {
        assert_eq!(c.state, ConnectionState::Active);
        assert!(c.bytes > 0);
        assert_eq!(c.host, "127.0.0.1");
        assert_eq!(
            c.remote_addr.as_deref(),
            server.base.strip_prefix("http://")
        );
        assert!(
            detail
                .segments
                .iter()
                .any(|s| s.state == SegmentState::Active && s.speed_bps == c.speed_bps)
        );
    }
    let done = completed(&engine, &id).await;
    assert_eq!(done.file_name, "test file.zip");
    assert_eq!(done.category, Category::Archive);
    let file = server.verify(&done);
    let detail = engine.get_download_detail(id).await.expect("detail");
    // Only two slots were allowed, so a third segment proves a worker stole
    // part of the slow first half, independent of the adaptive ramp.
    assert!(detail.segments.len() >= 3);
    let mut cursor = 0;
    for s in &detail.segments {
        assert_eq!(s.start, cursor);
        assert_eq!(s.state, SegmentState::Done);
        assert_eq!(s.downloaded, s.end - s.start + 1);
        assert!(s.start.is_multiple_of(CHUNK as u64));
        cursor = s.end + 1;
    }
    assert_eq!(cursor, 12 * MIB as u64 + 37);
    let log = server.log();
    assert!(log[0].probe());
    assert!(
        log.iter()
            .all(|r| r.method == "GET" && r.headers[ACCEPT_ENCODING] == "identity")
    );
    let data: Vec<_> = log.iter().filter(|r| !r.probe()).collect();
    assert!(data.len() >= 3);
    assert!(data.iter().all(|r| r.headers[IF_RANGE] == "\"rev-1\""));
    assert!(data.iter().map(|r| r.peer).collect::<HashSet<_>>().len() >= 2);
    assert!(
        data.iter()
            .any(|r| r.range.is_some_and(|(a, b)| a > 0 && b < 6 * MIB))
    );
    #[cfg(windows)]
    {
        let mark = fs::read_to_string(format!("{}:Zone.Identifier", file.display())).expect("MOTW");
        assert!(mark.contains("ZoneId=3"));
        assert!(mark.contains(&format!("HostUrl={}/skew", server.base)));
        assert!(mark.contains(&format!("ReferrerUrl={}/page", server.base)));
    }
    assert!(file.is_file());
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn single_stream_and_retried_range_report_the_live_peer_and_rate() {
    let server = Server::new(4 * MIB, 24).await;
    let (_dir, engine) = profile().await;
    for path in ["/ignore", "/retry-part"] {
        let mut req = server.request(path);
        req.connections = Some(1);
        let id = engine.add_download(req).await.expect("add").id;
        if path == "/retry-part" {
            let waiting = wait_until(&engine, &id, |d| {
                d.connections
                    .iter()
                    .any(|c| c.state == ConnectionState::Failed)
            })
            .await;
            assert_eq!(waiting.download.connections, 0);
            assert_eq!(waiting.download.speed_bps, 0);
            assert_eq!(waiting.connections[0].speed_bps, 0);
            assert_eq!(waiting.download.eta_secs, None);
        }
        let first = wait_until(&engine, &id, |d| {
            d.download.speed_bps > 0 && d.download.connections == 1
        })
        .await;
        let later = wait_until(&engine, &id, |d| d.download.eta_secs.is_some()).await;
        assert_eq!(later.download.connections, 1);
        assert_eq!(later.connections.len(), 1);
        let c = &later.connections[0];
        assert_eq!(c.state, ConnectionState::Active);
        assert_eq!(
            c.remote_addr.as_deref(),
            server.base.strip_prefix("http://")
        );
        assert!(c.bytes > first.connections[0].bytes);
        assert!(c.speed_bps > 0);
        assert_eq!(later.segments[0].speed_bps, c.speed_bps);
        server.verify(&completed(&engine, &id).await);
        let done = engine.get_download_detail(id).await.expect("detail");
        assert!(done.connections.is_empty());
        assert_eq!(done.download.connections, 0);
        assert_eq!(done.download.eta_secs, None);
    }
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn pause_and_resume_from_wal_with_if_range() {
    let server = Server::new(6 * MIB + 3, 10).await;
    let (dir, engine) = profile().await;
    let mut req = server.request("/file");
    req.headers = Some(Headers::from([
        ("Cookie".into(), "test-private=12345".into()),
        ("Accept-Encoding".into(), "gzip".into()),
        ("Range".into(), "bytes=20-40".into()),
    ]));
    let paused = paused_part(&engine, req).await;
    let d = &paused.download;
    let part = Path::new(&d.save_dir).join(format!("{}.part", d.file_name));
    assert_eq!(
        fs::metadata(&part).expect("partial file").len(),
        d.total_bytes.expect("length")
    );
    let id = d.id.clone();
    engine
        .set_priority(id.clone(), Priority::High)
        .await
        .expect("raise priority");
    engine.shutdown().await.expect("clean shutdown");
    {
        let db = Db::open(dir.path().join("downloads.sqlite3")).expect("database");
        let journal: String = db
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .expect("journal");
        assert_eq!(journal, "wal");
        let sum: u64 = db
            .query_row(
                "SELECT sum(written) FROM segments WHERE download_id=?",
                [&id],
                |r| r.get(0),
            )
            .expect("segments");
        assert_eq!(sum, d.downloaded_bytes);
        #[cfg(windows)]
        {
            let blob: Vec<u8> = db
                .query_row("SELECT headers FROM downloads WHERE id=?", [&id], |r| {
                    r.get(0)
                })
                .expect("header blob");
            assert!(!String::from_utf8_lossy(&blob).contains("test-private"));
        }
    }
    server.clear();
    server.state.delay_ms.store(0, SeqCst);
    let restored = Engine::open(dir.path()).expect("reopen profile");
    assert!(
        !restored
            .get_settings()
            .await
            .expect("restored settings")
            .prevent_sleep
    );
    let info = restored
        .get_download_detail(id.clone())
        .await
        .expect("restored detail");
    assert_eq!(info.download.status, DownloadStatus::Paused);
    assert_eq!(info.download.priority, Priority::High);
    assert_eq!(info.download.downloaded_bytes, d.downloaded_bytes);
    restored.resume_download(id.clone()).await.expect("resume");
    let done = completed(&restored, &id).await;
    server.verify(&done);
    let log = server.log();
    assert!(log[0].probe());
    assert!(
        log.iter().all(|r| r.headers[COOKIE] == "test-private=12345"
            && r.headers[ACCEPT_ENCODING] == "identity")
    );
    for segment in paused
        .segments
        .iter()
        .filter(|s| s.downloaded < s.end - s.start + 1)
    {
        assert!(
            log.iter().any(|r| {
                !r.probe()
                    && r.range
                        .is_some_and(|(a, _)| a as u64 == segment.start + segment.downloaded)
                    && r.headers[IF_RANGE] == "\"rev-1\""
            }),
            "missing resume for segment {segment:?} in {log:#?}"
        );
    }
    restored.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn changed_etag_invalidates_all_old_spans_even_at_identical_length() {
    let server = Server::new(5 * MIB, 10).await;
    let (_dir, engine) = profile().await;
    let paused = paused_part(&engine, server.request("/file")).await;
    let id = paused.download.id;
    server.update(5 * MIB, 2);
    server.clear();
    server.state.delay_ms.store(0, SeqCst);
    engine.resume_download(id.clone()).await.expect("resume");
    let done = completed(&engine, &id).await;
    server.verify(&done);
    assert!(server.log().iter().any(|r| !r.probe()
        && r.range.is_some_and(|(a, _)| a == 0)
        && r.headers[IF_RANGE] == "\"rev-2\""));
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn expired_links_preserve_progress_and_accept_a_fresh_url() {
    for code in [403, 410] {
        let server = Server::new(4 * MIB, 10).await;
        let (_dir, engine) = profile().await;
        let paused = paused_part(&engine, server.request("/file")).await;
        let id = paused.download.id;
        server.state.expired.store(code, SeqCst);
        engine.resume_download(id.clone()).await.expect("resume");
        let expired = wait_until(&engine, &id, |d| {
            d.download.status == DownloadStatus::NeedsRefresh
        })
        .await
        .download;
        assert_eq!(expired.http_status, Some(code));
        assert_eq!(expired.downloaded_bytes, paused.download.downloaded_bytes);
        assert!(
            expired
                .error
                .as_deref()
                .is_some_and(|e| e.starts_with(&format!("HTTP {code} ")))
        );
        server.clear();
        server.state.delay_ms.store(0, SeqCst);
        engine
            .refresh_url(id.clone(), server.url("/fresh"))
            .await
            .expect("refresh");
        let done = completed(&engine, &id).await;
        assert_eq!(done.url, server.url("/fresh"));
        server.verify(&done);
        assert!(server.log().iter().all(|r| r.path == "/fresh"));
        assert!(
            server
                .log()
                .iter()
                .any(|r| !r.probe() && r.range.is_some_and(|(a, _)| a > 0 && a < 2 * MIB))
        );
        engine.shutdown().await.expect("shutdown");
    }
}

#[tokio::test]
async fn single_stream_unknown_length_and_ignored_range_fallbacks() {
    let server = Server::new(2 * MIB + 177, 0).await;
    let (_dir, engine) = profile().await;
    for path in [
        "/ignore",
        "/chunked",
        "/switch",
        "/unsatisfied",
        "/etag-mismatch",
    ] {
        server.clear();
        let id = engine
            .add_download(server.request(path))
            .await
            .expect("add")
            .id;
        let done = completed(&engine, &id).await;
        server.verify(&done);
        assert!(!done.resumable);
        let log = server.log();
        assert!(log[0].probe());
        if matches!(path, "/ignore" | "/chunked") {
            assert_eq!(log.len(), 1, "probe body should be consumed directly");
        } else {
            assert!(log.iter().any(|r| r.range.is_none()));
        }
    }
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn global_token_bucket_is_shared_across_simultaneous_downloads() {
    let server = Server::new(MIB, 0).await;
    let (_dir, engine) = profile().await;
    let mut settings = engine.get_settings().await.expect("settings");
    settings.speed_limit_bps = Some(MIB as u64);
    settings.speed_limit_enabled = true;
    engine
        .update_settings(settings)
        .await
        .expect("enable limiter");
    let start = Instant::now();
    let first = engine
        .add_download(server.request("/one"))
        .await
        .expect("first");
    let second = engine
        .add_download(server.request("/two"))
        .await
        .expect("second");
    let (a, b) = tokio::join!(
        completed(&engine, &first.id),
        completed(&engine, &second.id)
    );
    let elapsed = start.elapsed().as_secs_f64();
    assert!(
        (1.75..3.5).contains(&elapsed),
        "2 MiB at 1 MiB/s took {elapsed}s"
    );
    assert_ne!(a.file_name, b.file_name);
    server.verify(&a);
    server.verify(&b);
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn obeys_retry_after_for_probe_and_worker_then_recovers() {
    for path in ["/retry", "/retry-part", "/busy"] {
        let server = Server::new(MIB / 2, 0).await;
        let (_dir, engine) = profile().await;
        let id = engine
            .add_download(server.request(path))
            .await
            .expect("add")
            .id;
        let done = completed(&engine, &id).await;
        server.verify(&done);
        let log = server.log();
        let first = usize::from(path == "/retry-part");
        assert!(
            log[first + 1].at.duration_since(log[first].at) >= Duration::from_millis(975),
            "Retry-After ignored"
        );
        engine.shutdown().await.expect("shutdown");
    }
}
