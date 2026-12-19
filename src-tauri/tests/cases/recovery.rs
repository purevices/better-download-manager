use crate::support::*;
use better_download_manager::engine::*;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::{fs, path::Path, sync::atomic::Ordering::SeqCst};

#[tokio::test]
async fn the_add_sheet_can_keep_a_probed_name_without_starting_a_paused_transfer() {
    let server = Server::new(MIB, 0).await;
    let (_profile, engine) = profile().await;
    let mut request = server.request("/opaque-id");
    request.start_paused = true;
    let preview = engine
        .probe_url(request.url.clone(), None)
        .await
        .expect("preview");
    let row = engine.add_download(request).await.expect("add");
    assert_eq!(row.status, DownloadStatus::Paused);
    assert_eq!(row.file_name, preview.file_name);
    assert_eq!(row.total_bytes, preview.total_bytes);
    assert!(row.resumable);
    assert_eq!(server.log().len(), 1);
    server.update(MIB + 77, 2);
    engine
        .resume_download(row.id.clone())
        .await
        .expect("resume");
    server.verify(&completed(&engine, &row.id).await);
    assert_eq!(server.log().iter().filter(|r| r.probe()).count(), 2);
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn no_validator_does_not_mix_responses_or_resume_stale_bytes() {
    let server = Server::new(4 * MIB, 10).await;
    let (_profile, engine) = profile().await;
    let paused = paused_part(&engine, server.request("/unvalidated")).await;
    assert_eq!(paused.segments.len(), 1);
    server.update(4 * MIB, 2);
    server.state.delay_ms.store(0, SeqCst);
    server.clear();
    engine
        .resume_download(paused.download.id.clone())
        .await
        .expect("resume");
    server.verify(&completed(&engine, &paused.download.id).await);
    let log = server.log();
    assert_eq!(log.len(), 2);
    assert_eq!(log[1].range, Some((0, 4 * MIB - 1)));
    engine.shutdown().await.expect("shutdown");
}

fn edit_row(dir: &Path, id: &str, update: impl FnOnce(&mut Value)) {
    let db = Connection::open(dir.join("downloads.sqlite3")).expect("fixture DB");
    let data: String = db
        .query_row("SELECT data FROM downloads WHERE id=?", [id], |row| {
            row.get(0)
        })
        .expect("read record");
    let mut record: Value = serde_json::from_str(&data).expect("record");
    update(&mut record);
    db.execute(
        "UPDATE downloads SET data=? WHERE id=?",
        params![record.to_string(), id],
    )
    .expect("prepare recovery boundary");
}

#[tokio::test]
async fn startup_reconciles_a_crash_between_atomic_rename_and_completed_commit() {
    let server = Server::new(MIB, 0).await;
    let (profile, engine) = profile().await;
    let id = engine
        .add_download(server.request("/file"))
        .await
        .expect("add")
        .id;
    let done = completed(&engine, &id).await;
    let path = server.verify(&done);
    engine.shutdown().await.expect("close");
    edit_row(profile.path(), &id, |r| {
        r["download"]["status"] = json!("verifying");
        r["download"]["completedAt"] = Value::Null;
        r["pendingName"] = json!(done.file_name);
    });
    #[cfg(windows)]
    fs::remove_file(format!("{}:Zone.Identifier", path.display())).expect("simulate unmarked file");
    server.clear();
    let engine = Engine::open(profile.path()).expect("restore");
    let result = engine
        .get_download_detail(id)
        .await
        .expect("detail")
        .download;
    assert!(result.completed_at.is_some());
    assert_eq!(server.verify(&result), path);
    #[cfg(windows)]
    assert!(
        fs::read_to_string(format!("{}:Zone.Identifier", path.display()))
            .expect("restored ADS")
            .contains("ZoneId=3")
    );
    assert!(server.log().is_empty());
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn a_416_can_finalize_a_fully_flushed_file_without_downloading_it_again() {
    let server = Server::new(2 * MIB, 0).await;
    let (profile, engine) = profile().await;
    let id = engine
        .add_download(server.request("/file"))
        .await
        .expect("add")
        .id;
    let done = completed(&engine, &id).await;
    let path = server.verify(&done);
    engine.shutdown().await.expect("close");
    let part = path.with_file_name(format!("{}.part", done.file_name));
    fs::rename(&path, part).expect("prepare completed partial");
    edit_row(profile.path(), &id, |r| {
        r["download"]["url"] = json!(server.url("/range416"));
        r["download"]["status"] = json!("paused");
        r["download"]["completedAt"] = Value::Null;
    });
    server.clear();
    let engine = Engine::open(profile.path()).expect("reopen");
    engine.resume_download(id.clone()).await.expect("resume");
    server.verify(&completed(&engine, &id).await);
    assert_eq!(server.log().len(), 1);
    assert!(server.log()[0].probe());
    engine.shutdown().await.expect("shutdown");
}

#[cfg(windows)]
#[tokio::test]
async fn sharing_violations_do_not_lose_completed_downloads() {
    use std::{os::windows::fs::OpenOptionsExt, time::Duration};
    use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

    let server = Server::new(2 * MIB, 28).await;
    let (_profile, engine) = profile().await;
    let id = engine
        .add_download(server.request("/file"))
        .await
        .expect("add")
        .id;
    wait_until(&engine, &id, |d| d.download.downloaded_bytes > 0).await;
    let partial = engine.file_path(id.clone(), false).await.expect("path");
    // Allow read/write but deliberately deny sharing for rename/delete.
    let scanner = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .open(&partial)
        .expect("hold scan handle");
    wait_until(&engine, &id, |d| {
        d.download.status == DownloadStatus::Verifying
    })
    .await;
    tokio::time::sleep(Duration::from_millis(160)).await;
    assert!(partial.exists());
    drop(scanner);
    server.verify(&completed(&engine, &id).await);
    engine.shutdown().await.expect("shutdown");
}

#[tokio::test]
async fn a_queued_record_failure_cannot_prevent_other_final_flushes() {
    let server = Server::new(5 * MIB, 15).await;
    let (profile, engine) = profile().await;
    let mut settings = engine.get_settings().await.expect("settings");
    settings.max_concurrent = 1;
    engine.update_settings(settings).await.expect("one slot");
    let mut req = server.request("/queued");
    req.start_paused = true;
    let queued = engine.add_download(req).await.expect("queued job");
    let active = engine
        .add_download(server.request("/active"))
        .await
        .expect("active job");
    engine
        .resume_download(queued.id.clone())
        .await
        .expect("enqueue");
    wait_until(&engine, &active.id, |d| d.download.downloaded_bytes > 0).await;
    let db = Connection::open(profile.path().join("downloads.sqlite3")).expect("fixture db");
    // Fail the first queued job on pause while the next job is actively writing.
    db.execute_batch(
        "CREATE TRIGGER fail_queue BEFORE UPDATE ON downloads
        WHEN json_extract(OLD.data, '$.download.status') = 'queued'
        BEGIN SELECT RAISE(ABORT, 'simulated queued update error'); END;",
    )
    .expect("fault injection");
    let error = engine
        .shutdown()
        .await
        .expect_err("report failed queued row");
    assert!(error.contains("simulated queued update error"));
    let saved: u64 = db
        .query_row(
            "SELECT sum(written) FROM segments WHERE download_id=?",
            [&active.id],
            |r| r.get(0),
        )
        .expect("active bytes");
    assert!(saved > 0);
    db.execute_batch("DROP TRIGGER fail_queue")
        .expect("clear fixture");
    drop(db);
    let reopened = Engine::open(profile.path()).expect("lock released");
    let rows = reopened.list_downloads().await.expect("recover");
    assert!(rows.iter().all(|r| r.status == DownloadStatus::Paused));
    reopened.shutdown().await.expect("shutdown");
}

#[cfg(windows)]
#[tokio::test]
async fn long_unicode_paths_survive_preallocation_rename_and_marking() {
    let server = Server::new(120_155, 0).await;
    let (profile, engine) = profile().await;
    let mut req = server.request("/file");
    let dir = profile
        .path()
        .join("directory-".repeat(12))
        .join("long-".repeat(24));
    req.save_dir = Some(dir.to_string_lossy().into_owned());
    req.file_name = Some("الملف – 日本語 – ✓.zip".into());
    let id = engine.add_download(req).await.expect("add").id;
    let result = completed(&engine, &id).await;
    let path = server.verify(&result);
    assert!(path.as_os_str().len() > 260);
    assert!(
        fs::read_to_string(format!("{}:Zone.Identifier", path.display()))
            .expect("zone")
            .contains("ZoneId=3")
    );
    engine.shutdown().await.expect("shutdown");
}
