use super::*;
use librqbit::{AddTorrent, AddTorrentOptions, ListenerOptions, Session, SessionOptions};

const PIECE: usize = 16_384;
const COUNT: usize = 128;

// v1 metadata for a generated, entirely local peer and tracker.
fn metadata(tracker: &str) -> Vec<u8> {
    let mut data = format!("d8:announce{}:{tracker}4:infod6:lengthi{}e4:name8:demo.bin12:piece lengthi{PIECE}e6:pieces{}:",
        tracker.len(), PIECE * COUNT, COUNT * 20).into_bytes();
    let digest: [u8; 20] = [
        134, 211, 178, 46, 227, 117, 81, 191, 250, 92, 167, 243, 43, 110, 13, 186, 142, 212, 154,
        137,
    ];
    for _ in 0..COUNT {
        data.extend(digest);
    }
    data.extend_from_slice(b"ee");
    data
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn loopback_peer_verifies_pauses_reopens_and_removes_only_owned_files() {
    run_peer_case(false).await;
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires an unrestricted Windows connection, uses only loopback peers"]
async fn read_only_seed_serves_a_second_peer_and_stops() {
    run_peer_case(true).await;
}

async fn run_peer_case(share: bool) {
    let (dir, engine) = profile().await;
    let origin = dir.path().join("seed");
    fs::create_dir(&origin).unwrap();
    let bytes = vec![77u8; PIECE * COUNT];
    fs::write(origin.join("demo.bin"), &bytes).unwrap();
    let seed = Session::new_with_opts(
        origin.clone(),
        SessionOptions {
            dht: None,
            disable_local_service_discovery: true,
            disable_trackers: true,
            listen: Some(ListenerOptions {
                listen_addr: "127.0.0.1:0".parse().unwrap(),
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let port = std::sync::Arc::new(std::sync::atomic::AtomicU16::new(
        seed.listen_addr().unwrap().port(),
    ));
    let announced = port.clone();
    let tracker = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let data = metadata(&format!(
        "http://{}/announce",
        tracker.local_addr().unwrap()
    ));
    let route = axum::Router::new().route(
        "/announce",
        axum::routing::get(move || {
            let port = announced.load(SeqCst);
            async move {
                let mut response = b"d8:intervali5e5:peers6:\x7f\x00\x00\x01".to_vec();
                response.extend(port.to_be_bytes());
                response.push(b'e');
                response
            }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(tracker, route).await.unwrap() });
    let handle = seed
        .add_torrent(
            AddTorrent::from_bytes(data.clone()),
            Some(AddTorrentOptions {
                overwrite: true,
                output_folder: Some(origin.display().to_string()),
                disable_trackers: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    handle.wait_until_initialized().await.unwrap();
    handle.wait_until_completed().await.unwrap();
    let path = dir.path().join("demo.torrent");
    fs::write(&path, &data).unwrap();
    let mut request =
        AddDownloadRequest::link(reqwest::Url::from_file_path(&path).unwrap().as_str());
    request.kind = DownloadKind::Torrent;
    request.speed_limit_bps = Some(384 * 1024);
    assert!(
        engine
            .add_download(request.clone())
            .await
            .unwrap_err()
            .contains("Enable")
    );
    let mut settings = engine.get_settings().await.unwrap();
    settings.allow_torrents = true;
    settings.seed_torrents = share;
    settings.torrent_upload_bps = share.then_some(512 * 1024);
    settings.max_concurrent = 1;
    engine.update_settings(settings).await.unwrap();
    let id = engine.add_download(request).await.unwrap().id;
    let active = wait_until(&engine, &id, |d| d.download.downloaded_bytes >= 64 * 1024)
        .await
        .download;
    assert_eq!(active.total_bytes, Some(bytes.len() as u64));
    engine.pause_download(id.clone()).await.unwrap();
    assert_eq!(
        engine
            .get_download_detail(id.clone())
            .await
            .unwrap()
            .download
            .status,
        DownloadStatus::Paused
    );
    engine.shutdown().await.unwrap();
    drop(engine);
    let engine = Engine::open(dir.path()).unwrap();
    let receiver = if share {
        let receiver_dir = dir.path().join("recipient");
        fs::create_dir(&receiver_dir).unwrap();
        let receiver = Session::new_with_opts(
            receiver_dir,
            SessionOptions {
                dht: None,
                disable_local_service_discovery: true,
                disable_trackers: true,
                disable_upload: true,
                listen: Some(ListenerOptions {
                    listen_addr: "127.0.0.1:0".parse().unwrap(),
                    ..Default::default()
                }),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let handle = receiver
            .add_torrent(
                AddTorrent::from_bytes(data.clone()),
                Some(AddTorrentOptions {
                    disable_trackers: true,
                    ..Default::default()
                }),
            )
            .await
            .unwrap()
            .into_handle()
            .unwrap();
        handle.wait_until_initialized().await.unwrap();
        Some((receiver, handle))
    } else {
        None
    };
    engine.resume_download(id.clone()).await.unwrap();
    if let Some((receiver, _)) = &receiver {
        wait_until(&engine, &id, |d| {
            d.download.downloaded_bytes > bytes.len() as u64 / 2
        })
        .await;
        port.store(receiver.listen_addr().unwrap().port(), SeqCst);
    }
    let done = completed(&engine, &id).await;
    assert_eq!(done.seeding, share);
    if let Some((recipient, handle)) = receiver {
        let other = Server::new(4096, 0).await;
        let extra = engine.add_download(other.request("/file")).await.unwrap();
        other.verify(
            &tokio::time::timeout(Duration::from_secs(3), completed(&engine, &extra.id))
                .await
                .unwrap(),
        );
        tokio::time::timeout(Duration::from_secs(18), handle.wait_until_completed())
            .await
            .expect("remote local peer did not finish")
            .unwrap();
        assert_eq!(
            fs::read(dir.path().join("recipient/demo.bin")).unwrap(),
            bytes
        );
        tokio::time::timeout(Duration::from_secs(6), async {
            while engine
                .get_download_detail(id.clone())
                .await
                .unwrap()
                .download
                .seeding
            {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(
            engine
                .get_download_detail(id.clone())
                .await
                .unwrap()
                .download
                .uploaded_bytes,
            bytes.len() as u64
        );
        recipient.stop().await;
    } else {
        assert_eq!(done.uploaded_bytes, 0);
    }
    let root = Path::new(&done.save_dir).join(done.file_name);
    let file = root.join("demo.bin");
    assert_eq!(fs::read(&file).unwrap(), bytes);
    #[cfg(windows)]
    assert!(
        fs::read_to_string(format!("{}:Zone.Identifier", file.display()))
            .unwrap()
            .contains("ZoneId=3")
    );
    fs::write(root.join("keep"), b"other").unwrap();
    engine.remove_download(id, true).await.unwrap();
    assert!(!file.exists());
    assert_eq!(fs::read(root.join("keep")).unwrap(), b"other");
    engine.shutdown().await.unwrap();
    seed.stop().await;
    server.abort();
}

#[tokio::test]
async fn partial_magnets_and_unenforceable_limits_are_rejected_before_start() {
    let (_profile, engine) = profile().await;
    let mut settings = engine.get_settings().await.unwrap();
    settings.allow_torrents = true;
    engine.update_settings(settings).await.unwrap();
    let magnet = format!("magnet:?xt=urn:btih:{}", "a".repeat(40));
    let mut request = AddDownloadRequest::link(&magnet);
    request.kind = DownloadKind::Torrent;
    request.start_paused = true;
    request.url = format!("{magnet}&so=1");
    assert!(engine.add_download(request.clone()).await.is_err());
    request.url = magnet;
    request.speed_limit_bps = Some(1000);
    assert!(engine.add_download(request.clone()).await.is_err());
    request.speed_limit_bps = Some(16_384);
    let job = engine.add_download(request).await.unwrap();
    assert!(engine.set_file_limit(job.id, Some(1)).await.is_err());
    engine.shutdown().await.unwrap();
}
