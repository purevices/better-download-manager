//! The browser path end to end: the real executable in native-host mode, framed
//! stdio, the named pipe, and the desktop-side dispatcher adding a download.

use super::*;
use better_download_manager::extension;
use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
    sync::Arc,
};

fn host(pipe: &str) -> Child {
    Command::new(env!("CARGO_BIN_EXE_better-download-manager"))
        // Exactly how Chromium starts a native host.
        .args([
            format!("chrome-extension://{}/", extension::EXTENSION_ID),
            "--parent-window=0".into(),
        ])
        .env("BDM_PIPE_NAME", pipe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start native host")
}

fn ask(child: &mut Child, request: serde_json::Value) -> serde_json::Value {
    let body = serde_json::to_vec(&request).unwrap();
    let stdin = child.stdin.as_mut().unwrap();
    stdin.write_all(&(body.len() as u32).to_le_bytes()).unwrap();
    stdin.write_all(&body).unwrap();
    stdin.flush().unwrap();
    let stdout = child.stdout.as_mut().unwrap();
    let mut len = [0u8; 4];
    stdout.read_exact(&mut len).unwrap();
    let mut reply = vec![0u8; u32::from_le_bytes(len) as usize];
    stdout.read_exact(&mut reply).unwrap();
    serde_json::from_slice(&reply).unwrap()
}

fn finish(mut child: Child) {
    drop(child.stdin.take()); // EOF ends the host, as when the browser disconnects
    let status = child.wait().unwrap();
    assert!(status.success(), "host exited with {status}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn browser_capture_reaches_the_engine_through_the_native_host() {
    let pipe = format!(r"\\.\pipe\bdm-test-{}", std::process::id());
    // SAFETY: this is the only test in the binary that reads BDM_PIPE_NAME.
    unsafe { std::env::set_var("BDM_PIPE_NAME", &pipe) };

    // 1. App closed: state polls answer "not running" without launching anything.
    let pipe_for_host = pipe.clone();
    let offline = tokio::task::spawn_blocking(move || {
        let mut child = host(&pipe_for_host);
        let reply = ask(
            &mut child,
            serde_json::json!({ "id": 1, "op": "get_state", "extensionId": extension::EXTENSION_ID }),
        );
        finish(child);
        reply
    })
    .await
    .unwrap();
    assert_eq!(offline["id"], 1);
    assert_eq!(offline["ok"], true);
    assert_eq!(offline["data"]["appRunning"], false);

    // 2. App running: start the desktop pipe server on a throwaway profile.
    let server = Server::new(3 * MIB + 11, 0).await;
    let (_dir, engine) = profile().await;
    let tracker = Arc::new(extension::ConnectionTracker::new());
    extension::start_pipe_server(
        engine.clone(),
        tracker.clone(),
        Arc::new(|| {}),
        tokio::runtime::Handle::current(),
    );

    let url = server.url("/file.bin");
    let pipe_for_host = pipe.clone();
    let (state, captured) = tokio::task::spawn_blocking(move || {
        let mut child = host(&pipe_for_host);
        // The server may still be creating its first pipe instance.
        let mut state = serde_json::Value::Null;
        for _ in 0..50 {
            state = ask(&mut child, serde_json::json!({ "id": 2, "op": "get_state", "extensionId": extension::EXTENSION_ID }));
            if state["data"]["appRunning"] == true {
                break;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
        let captured = ask(
            &mut child,
            serde_json::json!({
                "id": 3,
                "op": "capture_download",
                "extensionId": extension::EXTENSION_ID,
                "payload": {
                    "url": url,
                    "fileName": "from-browser.bin",
                    "referrer": "https://example.test/page",
                    "cookies": "session=abc123",
                    "userAgent": "BDM-Test/1.0"
                }
            }),
        );
        finish(child);
        (state, captured)
    })
    .await
    .unwrap();

    assert_eq!(state["data"]["appRunning"], true, "{state}");
    assert_eq!(captured["id"], 3);
    assert_eq!(captured["ok"], true, "{captured}");
    let id = captured["data"]["download"]["id"]
        .as_str()
        .expect("download id")
        .to_owned();

    let done = completed(&engine, &id).await;
    assert_eq!(done.file_name, "from-browser.bin");
    server.verify(&done);

    // The browser's cookie, user agent and referrer travel with every request.
    let log = server.log();
    assert!(!log.is_empty());
    for r in &log {
        assert_eq!(r.headers.get(COOKIE).unwrap(), "session=abc123");
        assert_eq!(r.headers.get(USER_AGENT).unwrap(), "BDM-Test/1.0");
        assert_eq!(r.headers.get(REFERER).unwrap(), "https://example.test/page");
    }

    // The app now reports the extension as connected.
    let (connected, _, ext_id) = tracker.snapshot();
    assert!(connected);
    assert_eq!(ext_id.as_deref(), Some(extension::EXTENSION_ID));
}
