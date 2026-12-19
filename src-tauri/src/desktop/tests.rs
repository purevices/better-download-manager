use super::*;
use serde_json::{Value, json};
use std::{path::Path, sync::mpsc, time::Duration};
use tauri::{
    WebviewWindowBuilder,
    ipc::{CallbackFn, InvokeBody, InvokeResponseBody},
    test::{self, INVOKE_KEY, mock_builder, mock_context, noop_assets},
    webview::InvokeRequest,
};

#[test]
fn frontend_arguments_and_channel_messages_cross_the_tauri_boundary() {
    let dir = tempfile::tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR")).join("target"))
        .expect("profile");
    let engine =
        tauri::async_runtime::block_on(async { Engine::open(dir.path()) }).expect("engine");
    let (tx, rx) = mpsc::channel();
    let app = with_commands(mock_builder())
        .manage(engine.clone())
        .channel_interceptor(move |_, callback, index, body| {
            if let InvokeResponseBody::Json(message) = body {
                let _ = tx.send((callback.0, index, message.clone()));
            }
            true
        })
        .build(mock_context(noop_assets()))
        .expect("mock app");
    let view = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("mock webview");
    let invoke = |cmd: &str, args: Value| {
        test::get_ipc_response(
            &view,
            InvokeRequest {
                cmd: cmd.into(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: if cfg!(windows) {
                    "http://tauri.localhost"
                } else {
                    "tauri://localhost"
                }
                .parse()
                .expect("local origin"),
                body: InvokeBody::Json(args),
                headers: Default::default(),
                invoke_key: INVOKE_KEY.to_string(),
            },
        )
        .map(|body| body.deserialize::<Value>().expect("JSON response"))
    };
    let mut settings = invoke("get_settings", json!({})).expect("settings");
    assert_eq!(settings["maxConcurrent"], 3);
    assert_eq!(settings["maxConnectionsPerDownload"], 8);
    assert_eq!(settings["speedMode"], "high");
    settings["preventSleep"] = json!(false);
    settings["downloadDir"] = json!(dir.path());
    assert_eq!(
        invoke("update_settings", json!({"settings":settings})),
        Ok(settings)
    );
    assert_eq!(
        invoke("subscribe_events", json!({"onEvent":"__CHANNEL__:42"})),
        Ok(Value::Null)
    );
    let (channel, index, body) = rx.recv_timeout(Duration::from_secs(2)).expect("snapshot");
    assert_eq!((channel, index), (42, 0));
    assert_eq!(
        serde_json::from_str::<Value>(&body).expect("snapshot"),
        json!({"type":"snapshot","downloads":[]})
    );
    let download = invoke(
        "add_download",
        json!({"request":{
            "url":"https://example.org/demo.zip", "fileName":null, "saveDir":null, "headers":null,
            "referrer":null, "startPaused":true, "priority":"normal", "connections":null
        }}),
    )
    .expect("add");
    assert_eq!(download["status"], "paused");
    assert_eq!(download["fileName"], "demo.zip");
    assert_eq!(download["category"], "archive");
    for field in [
        "finalUrl",
        "totalBytes",
        "error",
        "httpStatus",
        "etaSecs",
        "completedAt",
        "webPage",
    ] {
        assert_eq!(download.get(field), Some(&Value::Null));
    }
    let id = &download["id"];
    assert_eq!(
        invoke("get_download_detail", json!({"id":id})).expect("detail")["download"],
        download
    );
    assert_eq!(invoke("list_downloads", json!({})), Ok(json!([download])));
    assert_eq!(
        invoke("set_priority", json!({"id":id, "priority":"high"})),
        Ok(Value::Null)
    );
    assert_eq!(invoke("pause_download", json!({"id":id})), Ok(Value::Null));
    assert_eq!(
        invoke("remove_download", json!({"id":id, "deleteFile":false})),
        Ok(Value::Null)
    );
    assert_eq!(invoke("pause_all", json!({})), Ok(Value::Null));
    assert_eq!(invoke("resume_all", json!({})), Ok(Value::Null));
    assert_eq!(invoke("list_downloads", json!({})), Ok(json!([])));
    for command in [
        "open_file",
        "show_in_folder",
        "resume_download",
        "refresh_url",
    ] {
        assert_eq!(
            invoke(command, json!({"id":"absent","url":"https://example.org"})),
            Err(json!("Download not found."))
        );
    }
    assert_eq!(
        invoke(
            "probe_url",
            json!({"url":"file:///tmp/test", "headers":null})
        ),
        Err(json!("Only HTTP and HTTPS downloads are supported."))
    );
    let events: Vec<Value> = rx
        .try_iter()
        .map(|(_, _, body)| serde_json::from_str(&body).expect("event"))
        .collect();
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "added" && e["download"]["id"] == *id)
    );
    assert!(
        events
            .iter()
            .any(|e| e["type"] == "removed" && e["id"] == *id)
    );
    tauri::async_runtime::block_on(engine.shutdown()).expect("shutdown");
}
