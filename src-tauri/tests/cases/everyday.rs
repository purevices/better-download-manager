use super::*;
use sha2::{Digest, Sha256, Sha512};

#[tokio::test]
async fn checksums_cover_all_ranges_and_explicit_mismatch_never_publishes() {
    let server = Server::new(3 * MIB + 61, 0).await;
    let (_profile, engine) = profile().await;
    let sha256 = Sha256::digest(&*server.state.payload.lock())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let sha512 = Sha512::digest(&*server.state.payload.lock())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let mut request = server.request("/file");
    request.expected_checksum = Some("garbage".into());
    assert!(engine.add_download(request.clone()).await.is_err());
    request.expected_checksum = Some("00".repeat(32));
    let id = engine.add_download(request.clone()).await.unwrap().id;
    let bad = wait_until(&engine, &id, |d| d.download.status == DownloadStatus::Error)
        .await
        .download;
    assert_eq!(bad.checksum.as_ref(), Some(&sha256));
    assert!(!Path::new(&bad.save_dir).join(bad.file_name).exists());
    assert_eq!(bad.retry_count, 0);
    request.expected_checksum = Some(sha512.to_uppercase());
    let id = engine.add_download(request).await.unwrap().id;
    let done = completed(&engine, &id).await;
    assert_eq!(done.checksum, Some(sha512));
    assert_eq!(
        engine
            .verify_download(id.clone(), sha256.clone())
            .await
            .unwrap(),
        sha256
    );
    assert!(
        engine
            .verify_download(id.clone(), "00".repeat(32))
            .await
            .is_err()
    );
    assert!(
        engine
            .get_download_detail(id.clone())
            .await
            .unwrap()
            .download
            .checksum_warning()
    );
    assert!(engine.file_path(id.clone(), true).await.is_err());
    assert!(engine.file_path(id.clone(), false).await.is_ok());
    engine.shutdown().await.unwrap();
    drop(engine);
    let engine = Engine::open(_profile.path()).unwrap();
    assert!(
        engine
            .get_download_detail(id.clone())
            .await
            .unwrap()
            .download
            .checksum_warning()
    );
    engine
        .verify_download(id.clone(), sha256.clone())
        .await
        .unwrap();
    assert!(
        !engine
            .get_download_detail(id.clone())
            .await
            .unwrap()
            .download
            .checksum_warning()
    );
    assert!(engine.file_path(id, true).await.is_ok());
    for path in ["/checksum", "/wrong-checksum"] {
        let id = engine.add_download(server.request(path)).await.unwrap().id;
        let done = completed(&engine, &id).await;
        assert_eq!(done.checksum.as_ref(), Some(&sha256));
        assert_eq!(done.server_checksum == done.checksum, path == "/checksum");
        server.verify(&done);
    }
    engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn folders_follow_server_filename_unless_overridden_and_live_cap_can_change() {
    let server = Server::new(2 * MIB, 0).await;
    let (root, engine) = profile().await;
    let mut settings = engine.get_settings().await.unwrap();
    let archive = root.path().join("archives").display().to_string();
    settings
        .category_dirs
        .insert(Category::Archive, archive.clone());
    engine.update_settings(settings.clone()).await.unwrap();
    let mut request = server.request("/file");
    request.speed_limit_bps = Some(128 * 1024);
    let id = engine.add_download(request.clone()).await.unwrap().id;
    wait_until(&engine, &id, |d| d.download.downloaded_bytes > 0).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        engine
            .get_download_detail(id.clone())
            .await
            .unwrap()
            .download
            .downloaded_bytes
            < 300 * 1024
    );
    engine.set_file_limit(id.clone(), None).await.unwrap();
    let done = completed(&engine, &id).await;
    assert_eq!(done.save_dir, archive);
    assert_eq!(done.speed_limit_bps, None);
    server.verify(&done);
    request.save_dir = Some(settings.download_dir.clone());
    request.speed_limit_bps = None;
    let id = engine.add_download(request).await.unwrap().id;
    assert_eq!(
        completed(&engine, &id).await.save_dir,
        settings.download_dir
    );
    engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn exhausted_probes_release_the_slot_and_retry_without_intervention() {
    let server = Server::new(4096, 0).await;
    let other = Server::new(4096, 0).await;
    let (_root, engine) = profile().await;
    let mut settings = engine.get_settings().await.unwrap();
    settings.max_concurrent = 1;
    engine.update_settings(settings).await.unwrap();
    let id = engine
        .add_download(server.request("/recover-job"))
        .await
        .unwrap()
        .id;
    let queued = wait_until(&engine, &id, |d| d.download.retry_at.is_some())
        .await
        .download;
    assert_eq!(queued.retry_count, 1);
    assert_eq!(queued.status, DownloadStatus::Queued);
    let next = engine
        .add_download(other.request("/file"))
        .await
        .unwrap()
        .id;
    tokio::time::timeout(Duration::from_secs(3), completed(&engine, &next))
        .await
        .unwrap();
    server.verify(&completed(&engine, &id).await);
    let waiting = engine
        .add_download(server.request("/wait"))
        .await
        .unwrap()
        .id;
    wait_until(&engine, &waiting, |d| d.download.retry_at.is_some()).await;
    engine.pause_download(waiting.clone()).await.unwrap();
    let paused = engine.get_download_detail(waiting).await.unwrap().download;
    assert!(paused.retry_at.is_none());
    assert_eq!(paused.status, DownloadStatus::Paused);
    engine.shutdown().await.unwrap();
}

#[tokio::test]
async fn schedule_queues_active_jobs_across_restart_and_preserves_manual_pause() {
    use chrono::Timelike;
    let server = Server::new(3 * MIB, 15).await;
    let (root, engine) = profile().await;
    let mut settings = engine.get_settings().await.unwrap();
    let time = chrono::Local::now();
    let now = (time.hour() * 60 + time.minute()) as u16;
    let id = engine
        .add_download(server.request("/file"))
        .await
        .unwrap()
        .id;
    wait_until(&engine, &id, |d| d.download.downloaded_bytes > 0).await;
    settings.schedule = Some(Schedule {
        start: (now + 60) % 1440,
        stop: (now + 120) % 1440,
        wake: false,
    });
    engine.update_settings(settings.clone()).await.unwrap();
    wait_until(&engine, &id, |d| {
        d.download.status == DownloadStatus::Queued
    })
    .await;
    let paused = engine.add_download(server.request("/other")).await.unwrap();
    engine.pause_download(paused.id.clone()).await.unwrap();
    engine.shutdown().await.unwrap();
    let engine = Engine::open(root.path()).unwrap();
    assert_eq!(
        engine
            .get_download_detail(id.clone())
            .await
            .unwrap()
            .download
            .status,
        DownloadStatus::Queued
    );
    settings.schedule = None;
    engine.update_settings(settings).await.unwrap();
    server.verify(&completed(&engine, &id).await);
    assert_eq!(
        engine
            .get_download_detail(paused.id)
            .await
            .unwrap()
            .download
            .status,
        DownloadStatus::Paused
    );
    engine.shutdown().await.unwrap();
}
