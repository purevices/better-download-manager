use crate::support::*;
use better_download_manager::engine::*;
use serde_json::json;
use std::{
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};
use tokio::sync::mpsc;

#[tokio::test]
async fn fifo_within_priority_pause_and_resume_all() {
    let server = Server::new(2 * MIB, 12).await;
    let (_profile, engine) = profile().await;
    let mut settings = engine.get_settings().await.expect("settings");
    settings.max_concurrent = 1;
    settings.max_connections_per_download = 99;
    let saved = engine.update_settings(settings).await.expect("settings");
    assert_eq!(saved.max_connections_per_download, 16);
    let mut ids = Vec::new();
    for (path, priority) in [
        ("/low", Priority::Low),
        ("/normal1", Priority::Normal),
        ("/normal2", Priority::Normal),
        ("/high", Priority::Low),
    ] {
        let mut request = server.request(path);
        request.start_paused = true;
        request.priority = priority;
        ids.push(engine.add_download(request).await.expect("add").id);
    }
    engine
        .set_priority(ids[3].clone(), Priority::High)
        .await
        .expect("prioritize");
    assert!(server.log().is_empty());
    engine.resume_all().await.expect("resume all");
    wait_until(&engine, &ids[3], |d| d.download.downloaded_bytes > 0).await;
    let rows = engine.list_downloads().await.expect("list");
    assert_eq!(
        rows.iter()
            .filter(|d| d.status == DownloadStatus::Queued)
            .count(),
        3
    );
    assert!(server.log().iter().all(|r| r.path == "/high"));
    engine.pause_all().await.expect("pause all");
    assert!(
        engine
            .list_downloads()
            .await
            .expect("list")
            .iter()
            .all(|d| d.status == DownloadStatus::Paused)
    );
    server.clear();
    server.state.delay_ms.store(0, SeqCst);
    engine.resume_all().await.expect("resume queue");
    completed(&engine, &ids[0]).await;
    assert!(
        engine
            .list_downloads()
            .await
            .expect("list")
            .iter()
            .all(|d| d.status == DownloadStatus::Completed)
    );
    let order: Vec<_> = server
        .log()
        .into_iter()
        .filter(Request::probe)
        .map(|r| r.path)
        .collect();
    assert_eq!(order, ["/high", "/normal1", "/normal2", "/low"]);
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn snapshots_precede_deltas_and_dead_channels_are_pruned() {
    let server = Server::new(4 * MIB, 15).await;
    let (_dir, engine) = profile().await;
    let (tx, mut rx) = mpsc::unbounded_channel();
    engine
        .subscribe(move |e| tx.send(e).is_ok())
        .await
        .expect("subscribe");
    let first = rx.try_recv().expect("immediate snapshot");
    assert_eq!(
        serde_json::to_value(first).expect("serialize"),
        json!({"type":"snapshot","downloads":[]})
    );
    let sends = Arc::new(AtomicUsize::new(0));
    let sink = sends.clone();
    engine
        .subscribe(move |_| sink.fetch_add(1, SeqCst) == 0)
        .await
        .expect("temporary subscriber");
    let mut other = server.request("/idle");
    other.start_paused = true;
    engine.add_download(other).await.expect("inactive row");
    let d = engine
        .add_download(server.request("/file"))
        .await
        .expect("add");
    let (tx2, mut rx2) = mpsc::unbounded_channel();
    engine
        .subscribe(move |e| tx2.send(e).is_ok())
        .await
        .expect("second channel");
    assert!(
        matches!(rx2.try_recv(), Ok(EngineEvent::Snapshot { downloads }) if downloads.len() == 2)
    );
    wait_until(&engine, &d.id, |info| info.download.speed_bps > 0).await;
    engine.pause_download(d.id.clone()).await.expect("pause");
    tokio::time::sleep(Duration::from_millis(225)).await;
    engine
        .remove_download(d.id.clone(), true)
        .await
        .expect("remove");
    assert_eq!(sends.load(SeqCst), 2);
    for channel in [&mut rx, &mut rx2] {
        let mut saw_live = false;
        let mut saw_idle = false;
        let mut saw_pause = false;
        let mut saw_removal = false;
        while let Ok(event) = channel.try_recv() {
            let wire = serde_json::to_value(&event).expect("wire event");
            match event {
                EngineEvent::Added { .. } => {
                    assert!(
                        wire["download"]
                            .get("finalUrl")
                            .is_some_and(serde_json::Value::is_null)
                    );
                    assert!(
                        wire["download"]
                            .get("totalBytes")
                            .is_some_and(serde_json::Value::is_null)
                    );
                    assert!(
                        wire["download"]
                            .get("addedAt")
                            .is_some_and(serde_json::Value::is_u64)
                    );
                }
                EngineEvent::Progress {
                    updates,
                    global_down_bps,
                    global_up_bps,
                } => {
                    assert_eq!(wire["globalUpBps"], 0);
                    assert_eq!(wire["globalDownBps"], global_down_bps);
                    assert_eq!(global_up_bps, 0);
                    assert!(updates.iter().all(|u| u.id == d.id));
                    saw_live |= global_down_bps > 0 && updates.len() == 1;
                    saw_idle |= saw_pause && updates.is_empty() && global_down_bps == 0;
                }
                EngineEvent::Updated { download } => {
                    saw_pause |= download.status == DownloadStatus::Paused && download.id == d.id;
                }
                EngineEvent::Removed { id } => saw_removal |= id == d.id,
                EngineEvent::SettingsChanged { .. } => {}
                EngineEvent::Snapshot { .. } => panic!("duplicate snapshot"),
            }
        }
        assert!(saw_live && saw_idle && saw_pause && saw_removal);
    }
    assert_eq!(
        serde_json::to_value(DownloadStatus::NeedsRefresh).expect("status"),
        "needs_refresh"
    );
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn collision_during_transfer_and_remove_respect_file_ownership() {
    let server = Server::new(2 * MIB, 18).await;
    let (profile, engine) = profile().await;
    let folder = profile.path().join("files");
    fs::create_dir_all(&folder).expect("test folder");
    let old_part = folder.join("asset.zip.part");
    fs::write(&old_part, b"pre-existing").expect("create unrelated partial");
    let mut req = server.request("/file");
    req.file_name = Some("../asset.zip".into());
    let id = engine.add_download(req).await.expect("add").id;
    let info = wait_until(&engine, &id, |d| d.download.downloaded_bytes > 0).await;
    assert_eq!(info.download.file_name, "asset (1).zip");
    assert!(engine.file_path(id.clone(), true).await.is_err());
    assert!(
        engine
            .file_path(id.clone(), false)
            .await
            .expect("part path")
            .ends_with("asset (1).zip.part")
    );
    let conflict = folder.join("asset (1).zip");
    fs::write(&conflict, b"existing final").expect("create final during transfer");
    let done = completed(&engine, &id).await;
    assert_eq!(done.file_name, "asset (2).zip");
    let file = server.verify(&done);
    assert_eq!(
        engine
            .file_path(id.clone(), true)
            .await
            .expect("completed path"),
        file
    );
    assert_eq!(
        fs::read(&old_part).expect("old partial survives"),
        b"pre-existing"
    );
    assert_eq!(
        fs::read(&conflict).expect("collision survives"),
        b"existing final"
    );
    engine.remove_download(id, true).await.expect("delete file");
    assert!(!file.exists());

    let mut paused = server.request("/file");
    paused.file_name = Some("asset (1).zip".into());
    paused.start_paused = true;
    let row = engine.add_download(paused).await.expect("paused");
    engine
        .remove_download(row.id, true)
        .await
        .expect("remove unstarted row");
    assert!(conflict.is_file());
    let paused = paused_part(&engine, server.request("/file")).await;
    let part =
        Path::new(&paused.download.save_dir).join(format!("{}.part", paused.download.file_name));
    fs::rename(&part, folder.join("moved-away")).expect("move owned part");
    fs::write(&part, b"not owned").expect("replace path");
    engine
        .remove_download(paused.download.id, true)
        .await
        .expect("remove record");
    assert_eq!(fs::read(part).expect("replacement survives"), b"not owned");
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn disabling_a_tiny_limit_wakes_every_pending_worker() {
    let server = Server::new(4 * MIB, 0).await;
    let (_profile, engine) = profile().await;
    let mut settings = engine.get_settings().await.expect("settings");
    settings.speed_limit_bps = Some(1);
    settings.speed_limit_enabled = true;
    engine
        .update_settings(settings.clone())
        .await
        .expect("limit");
    let id = engine
        .add_download(server.request("/file"))
        .await
        .expect("add")
        .id;
    wait_until(&engine, &id, |d| d.download.connections == 2).await;
    settings.speed_limit_enabled = false;
    engine
        .update_settings(settings)
        .await
        .expect("remove limit");
    let download = tokio::time::timeout(Duration::from_secs(4), completed(&engine, &id))
        .await
        .expect("prompt wakeup");
    server.verify(&download);
    engine
        .remove_download(id, false)
        .await
        .expect("remove record only");
    server.verify(&download);
    engine.shutdown().await.expect("shutdown");
}
