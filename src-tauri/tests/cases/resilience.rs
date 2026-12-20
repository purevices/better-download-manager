use crate::support::*;
use better_download_manager::engine::*;
use reqwest::header::*;
use rusqlite::Connection;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::Ordering::SeqCst,
    time::{Duration, Instant},
};

#[tokio::test]
async fn probe_redirects_preserve_range_and_protect_private_headers() {
    let first = Server::new(1, 0).await;
    let target = Server::new(194_123, 0).await;
    *first.state.redirect.lock() = target.url("/file");
    let (_profile, engine) = profile().await;
    let url = first.url("/redirect");
    let result = engine
        .probe_url(
            url.clone(),
            Some(Headers::from([
                ("Cookie".into(), "fixture-cookie".into()),
                ("Authorization".into(), "Bearer fixture-only".into()),
                ("X-Private".into(), "private-header".into()),
            ])),
        )
        .await
        .expect("probe");
    assert_eq!(result.url, url);
    assert_eq!(result.final_url, target.url("/file"));
    assert_eq!(result.file_name, "test file.zip");
    assert_eq!(result.total_bytes, Some(194_123));
    assert_eq!(result.mime.as_deref(), Some("application/zip"));
    assert!(result.resumable);
    let sent = first.log();
    assert_eq!(sent[0].headers[COOKIE], "fixture-cookie");
    let redirected = target.log();
    assert!(redirected[0].probe());
    assert_eq!(redirected[0].headers[ACCEPT_ENCODING], "identity");
    for header in ["cookie", "authorization", "x-private"] {
        assert!(redirected[0].headers.get(header).is_none());
    }
    first.clear();
    assert!(
        engine
            .probe_url(first.url("/loop"), None)
            .await
            .expect_err("redirect loop")
            .contains("10")
    );
    assert_eq!(first.log().len(), 11);
    for invalid in [
        "file:///temp/a",
        "ftp://example.org/file",
        "javascript:alert(1)",
        "not a URL",
    ] {
        assert!(engine.probe_url(invalid.into(), None).await.is_err());
    }
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn bad_partial_responses_are_never_published_and_first_403_is_an_error() {
    let server = Server::new(MIB, 0).await;
    let (_profile, engine) = profile().await;
    for path in ["/bad", "/wrong-total", "/forbidden"] {
        let id = engine
            .add_download(server.request(path))
            .await
            .expect("add")
            .id;
        let result = wait_until(&engine, &id, |d| d.download.status == DownloadStatus::Error)
            .await
            .download;
        assert!(!Path::new(&result.save_dir).join(&result.file_name).exists());
        assert_eq!(result.downloaded_bytes, 0);
        if path == "/forbidden" {
            assert_eq!(result.error.as_deref(), Some("HTTP 403 Forbidden"));
            assert_eq!(result.http_status, Some(403));
        } else {
            assert!(result.error.as_deref().is_some_and(|s| s.contains("range")));
        }
        engine.remove_download(id, true).await.expect("clean up");
    }
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn transient_failures_retry_five_times_and_pause_interrupts_a_long_backoff() {
    let server = Server::new(1024, 0).await;
    let (_profile, engine) = profile().await;
    // Isolate request-level retry from the optional job-level retry policy.
    let mut settings = engine.get_settings().await.unwrap();
    settings.max_retries = 0;
    engine.update_settings(settings).await.unwrap();
    let id = engine
        .add_download(server.request("/error"))
        .await
        .expect("start")
        .id;
    let error = wait_until(&engine, &id, |d| d.download.status == DownloadStatus::Error)
        .await
        .download;
    assert_eq!(error.http_status, Some(500));
    assert_eq!(server.log().len(), 5);
    let log = server.log();
    for (attempt, pair) in log.windows(2).enumerate() {
        assert!(
            pair[1].at.duration_since(pair[0].at)
                >= Duration::from_millis((300_u64 << attempt) - 20)
        );
    }
    // A long Retry-After now moves into the delayed job queue. Enable the
    // queue retry policy for this part and make sure Pause clears its timer.
    let mut settings = engine.get_settings().await.unwrap();
    settings.max_retries = 6;
    engine.update_settings(settings).await.unwrap();
    let id = engine
        .add_download(server.request("/wait"))
        .await
        .expect("start")
        .id;
    wait_until(&engine, &id, |d| d.download.retry_at.is_some()).await;
    tokio::time::timeout(Duration::from_secs(2), engine.pause_download(id.clone()))
        .await
        .expect("pause cannot wait for Retry-After")
        .expect("pause");
    assert_eq!(
        engine
            .get_download_detail(id)
            .await
            .expect("detail")
            .download
            .status,
        DownloadStatus::Paused
    );
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn interrupted_body_is_retried_and_last_modified_can_validate_a_resume() {
    let server = Server::new(3 * MIB, 8).await;
    let (_profile, engine) = profile().await;
    let id = engine
        .add_download(server.request("/reset"))
        .await
        .expect("start")
        .id;
    server.verify(&completed(&engine, &id).await);
    assert!(server.log().iter().filter(|r| !r.probe()).count() >= 3);
    let paused = paused_part(&engine, server.request("/modified")).await;
    server.clear();
    engine
        .resume_download(paused.download.id.clone())
        .await
        .expect("resume");
    server.verify(&completed(&engine, &paused.download.id).await);
    assert!(
        server
            .log()
            .iter()
            .filter(|r| !r.probe())
            .all(|r| r.headers[IF_RANGE] == "Wed, 21 Oct 2015 07:28:00 GMT")
    );
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn empty_files_and_size_changes_cannot_be_mistaken_for_complete_partials() {
    let server = Server::new(0, 0).await;
    let (_profile, engine) = profile().await;
    let id = engine
        .add_download(server.request("/file"))
        .await
        .expect("empty file")
        .id;
    server.verify(&completed(&engine, &id).await);
    server.update(4 * MIB, 1);
    server.state.delay_ms.store(10, SeqCst);
    let paused = paused_part(&engine, server.request("/file")).await;
    let id = paused.download.id;
    server.clear();
    server.update(2 * MIB + 19, 1);
    server.state.delay_ms.store(0, SeqCst);
    engine.resume_download(id.clone()).await.expect("resume");
    server.verify(&completed(&engine, &id).await);
    assert!(
        server
            .log()
            .iter()
            .any(|r| !r.probe() && r.range.is_some_and(|(a, _)| a == 0))
    );
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn a_rejected_or_delayed_helper_cannot_block_the_original_stream() {
    for path in ["/deny-helper", "/late-helper"] {
        let server = Server::new(8 * MIB, 4).await;
        let (_profile, engine) = profile().await;
        let id = engine
            .add_download(server.request(path))
            .await
            .expect("start")
            .id;
        let done = tokio::time::timeout(Duration::from_secs(6), completed(&engine, &id))
            .await
            .expect("a helper must not delay delivery by 10 seconds");
        server.verify(&done);
        let detail = engine.get_download_detail(id).await.expect("detail");
        assert_eq!(
            detail.segments.len(),
            2,
            "unconfirmed splits must never be persisted"
        );
        let log = server.log();
        assert_eq!(log.len(), 4, "probe, original pair and one optional GET");
        assert!(
            log[3]
                .range
                .is_some_and(|(start, _)| start > 0 && start < 4 * MIB)
        );
        engine.shutdown().await.expect("shutdown");
    }
}

#[tokio::test]
async fn adaptive_ramp_opens_an_extra_connection_on_a_throttled_origin() {
    let server = Server::new(16 * MIB, 32).await;
    let (_profile, engine) = profile().await;
    let mut req = server.request("/file");
    req.connections = Some(4);
    let id = engine.add_download(req).await.expect("start").id;
    let first = wait_until(&engine, &id, |d| d.download.connections == 2).await;
    assert_eq!(first.segments.len(), 2);
    let expanded = wait_until(&engine, &id, |d| d.download.connections >= 3).await;
    assert!(expanded.segments.len() >= 3);
    assert!(expanded.download.connections <= 4);
    server.verify(&completed(&engine, &id).await);
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_stalled_worker_is_replaced_at_its_actual_next_byte() {
    let server = Server::new(16 * MIB, 55).await;
    let (_profile, engine) = profile().await;
    let id = engine
        .add_download(server.request("/stall"))
        .await
        .expect("start")
        .id;
    let started = Instant::now();
    let result = tokio::time::timeout(Duration::from_secs(17), completed(&engine, &id))
        .await
        .expect("a stalled connection must be replaced before socket timeout");
    assert!(started.elapsed() >= Duration::from_secs(4));
    let log = server.log();
    let original = log
        .iter()
        .find(|r| !r.probe() && r.range.is_some_and(|(a, _)| a == 0))
        .expect("original");
    let replacement = log
        .iter()
        .find(|r| r.range.is_some_and(|(a, _)| a == CHUNK))
        .expect("resumed after first chunk");
    assert_ne!(original.peer, replacement.peer);
    server.verify(&result);
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_lone_stalled_tail_is_reconnected_long_before_the_read_timeout() {
    // 16 MiB at 2 ms per 64 KiB chunk: ~0.5 s of streaming per 8 MiB half.
    let server = Server::new(16 * MIB, 0).await;
    let (_profile, engine) = profile().await;
    let id = engine
        .add_download(server.request("/tail-stall"))
        .await
        .expect("start")
        .id;
    let started = Instant::now();
    let result = tokio::time::timeout(Duration::from_secs(12), completed(&engine, &id))
        .await
        .expect("a lone stalled tail must be reconnected well before the 30 s read timeout");
    assert!(
        started.elapsed() >= Duration::from_secs(3),
        "the stall must actually have happened"
    );
    server.verify(&result);
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn shutdown_saves_running_work_and_releases_the_profile() {
    let server = Server::new(4 * MIB, 18).await;
    let (profile, engine) = profile().await;
    let id = engine
        .add_download(server.request("/file"))
        .await
        .expect("start")
        .id;
    let before = wait_until(&engine, &id, |d| {
        d.download.downloaded_bytes >= 2 * CHUNK as u64
    })
    .await;
    assert!(
        Engine::open(profile.path()).is_err(),
        "a second scheduler cannot own the same files"
    );
    engine.shutdown().await.expect("quit");
    let reopened = Engine::open(profile.path()).expect("open after quit");
    let restored = reopened
        .get_download_detail(id.clone())
        .await
        .expect("detail");
    assert_eq!(restored.download.status, DownloadStatus::Paused);
    assert!(restored.download.downloaded_bytes >= before.download.downloaded_bytes);
    reopened.resume_download(id.clone()).await.expect("resume");
    server.verify(&completed(&reopened, &id).await);
    reopened.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn process_loss_recovers_only_flushed_bytes() {
    // Launch the same test case as a child so the parent can keep the HTTP
    // server alive and inspect the actual WAL after abrupt process exit.
    const CHILD: &str = "BDM_CRASH_TEST_PROFILE";
    if let Some(path) = std::env::var_os(CHILD) {
        let dir = PathBuf::from(path);
        let engine = Engine::open(&dir).expect("child engine");
        let request = AddDownloadRequest {
            url: std::env::var("BDM_CRASH_TEST_URL").expect("child URL"),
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
        };
        let id = engine
            .add_download(request)
            .await
            .expect("child transfer")
            .id;
        let db = Connection::open(dir.join("downloads.sqlite3")).expect("child DB reader");
        wait_until(&engine, &id, |_| {
            let saved: u64 = db
                .query_row("SELECT coalesce(sum(written),0) FROM segments", [], |r| {
                    r.get(0)
                })
                .expect("child progress");
            saved > 0
        })
        .await;
        std::process::exit(41);
    }

    let server = Server::new(12 * MIB, 50).await;
    let (profile, engine) = profile().await;
    engine.shutdown().await.expect("close initial profile");
    let path = profile.path().to_owned();
    let url = server.url("/file");
    let output = tokio::task::spawn_blocking(move || {
        Command::new(std::env::current_exe().expect("test executable"))
            .args([
                "--exact",
                "resilience::process_loss_recovers_only_flushed_bytes",
                "--nocapture",
            ])
            .env(CHILD, path)
            .env("BDM_CRASH_TEST_URL", url)
            .output()
            .expect("child process")
    })
    .await
    .expect("child join");
    assert_eq!(
        output.status.code(),
        Some(41),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let restored = Engine::open(profile.path()).expect("recover after process loss");
    let row = restored
        .list_downloads()
        .await
        .expect("recovered rows")
        .remove(0);
    assert_eq!(row.status, DownloadStatus::Paused);
    assert!(row.downloaded_bytes > 0 && row.downloaded_bytes < 12 * MIB as u64);
    let partial = fs::read(Path::new(&row.save_dir).join(format!("{}.part", row.file_name)))
        .expect("recovered part");
    let detail = restored
        .get_download_detail(row.id.clone())
        .await
        .expect("recovered segments");
    for seg in detail.segments {
        let bytes = seg.start as usize..(seg.start + seg.downloaded) as usize;
        assert_eq!(partial[bytes.clone()], server.state.payload.lock()[bytes]);
    }
    server.state.delay_ms.store(0, SeqCst);
    restored
        .resume_download(row.id.clone())
        .await
        .expect("resume");
    server.verify(&completed(&restored, &row.id).await);
    restored.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn two_connection_origin_keeps_the_original_streams_when_a_helper_gets_429() {
    let server = Server::new(16 * MIB, 32).await;
    let (_profile, engine) = profile().await;
    let mut req = server.request("/capped");
    req.connections = Some(8);
    let start = Instant::now();
    let id = engine.add_download(req).await.unwrap().id;
    let download = completed(&engine, &id).await;
    let elapsed = start.elapsed();
    let rejected = server.state.throttled.load(SeqCst);
    assert!(rejected > 0, "fixture never reached its two-stream ceiling");
    assert!(
        rejected <= 4,
        "excessive retries after throttling: {rejected}"
    );
    assert_eq!(download.retry_count, 0);
    server.verify(&download);
    eprintln!(
        "Capped origin, 16 MiB in {elapsed:.2?}, {rejected} rejected helpers, SHA-256 matched"
    );
    engine.shutdown().await.unwrap();
}
