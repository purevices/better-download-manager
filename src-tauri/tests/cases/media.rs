use super::*;
use std::{
    process::Command,
    sync::{Arc, Mutex},
};

fn generate(path: &Path, dash: bool) -> String {
    let args = if dash {
        vec!["-f", "dash", "-seg_duration", "1", "video.mpd"]
    } else {
        vec![
            "-f",
            "hls",
            "-hls_time",
            "1",
            "-hls_playlist_type",
            "vod",
            "video.m3u8",
        ]
    };
    let output = Command::new("ffmpeg")
        .current_dir(path)
        .args([
            "-nostdin",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x240:rate=24",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440",
            "-t",
            "6",
            "-g",
            "24",
            "-c:v",
            "libx264",
            "-threads",
            "2",
            "-preset",
            "ultrafast",
            "-c:a",
            "aac",
        ])
        .args(&args)
        .output()
        .expect("ffmpeg");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    args.last().unwrap().to_string()
}

fn check_output(path: &Path) {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_type:format=duration",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .expect("ffprobe");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let data: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(data["streams"][0]["codec_type"], "video");
    assert_eq!(data["streams"][1]["codec_type"], "audio");
    let duration: f64 = data["format"]["duration"]
        .as_str()
        .expect("seekable output")
        .parse()
        .unwrap();
    assert!((5.9..6.3).contains(&duration), "{data}");
    let decoded = Command::new("ffmpeg")
        .args(["-nostdin", "-v", "error", "-xerror", "-i"])
        .arg(path)
        .args(["-f", "null", "-"])
        .output()
        .unwrap();
    assert!(
        decoded.status.success(),
        "{}",
        String::from_utf8_lossy(&decoded.stderr)
    );
}

#[derive(PartialEq, Debug)]
enum Scenario {
    Dash,
    Resume,
    Corrupt,
    NewManifest,
}

async fn local_media(case: Scenario) {
    use axum::{extract::Path as RoutePath, http::StatusCode, response::IntoResponse};
    let (dir, engine) = profile().await;
    let origin = dir.path().join("input");
    fs::create_dir(&origin).unwrap();
    let playlist = generate(&origin, case == Scenario::Dash);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/{}", listener.local_addr().unwrap(), playlist);
    let log = Arc::new(Mutex::new(Vec::<String>::new()));
    let requests = log.clone();
    let root = origin.clone();
    let router = axum::Router::new().route(
        "/{name}",
        axum::routing::get(move |RoutePath(name): RoutePath<String>| {
            let requests = requests.clone();
            let root = root.clone();
            async move {
                if !name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
                {
                    return StatusCode::BAD_REQUEST.into_response();
                }
                let content_type = match name.rsplit('.').next().unwrap() {
                    "m3u8" => "application/vnd.apple.mpegurl",
                    "mpd" => "application/dash+xml",
                    "ts" => "video/mp2t",
                    _ => "video/mp4",
                };
                let mut seen = requests.lock().unwrap();
                let retry_once = name == "chunk-stream0-00003.m4s" && !seen.contains(&name);
                seen.push(name.clone());
                if retry_once {
                    return StatusCode::SERVICE_UNAVAILABLE.into_response();
                }
                match fs::read(root.join(&name)) {
                    Ok(bytes) => ([(CONTENT_TYPE, content_type)], bytes).into_response(),
                    Err(_) => StatusCode::NOT_FOUND.into_response(),
                }
            }
        }),
    );
    let server = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let mut req = AddDownloadRequest::link(&url);
    req.kind = DownloadKind::Media;
    req.file_name = Some("Full test".into());
    if case != Scenario::Dash {
        req.speed_limit_bps = Some(165 * 1024);
        req.connections = Some(1);
    }
    let id = engine.add_download(req).await.unwrap().id;
    if case != Scenario::Dash {
        let active = wait_until(&engine, &id, |d| d.download.fragments_done >= 1)
            .await
            .download;
        assert!(active.fragment_count.unwrap() >= 6);
        engine.pause_download(id.clone()).await.unwrap();
        let dir = Path::new(&active.save_dir);
        let cache = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension() == Some("track".as_ref()))
            .unwrap();
        assert!(fs::metadata(&cache).unwrap().len() > 0);
        if case == Scenario::Corrupt {
            use std::io::Write;
            fs::File::options()
                .write(true)
                .open(&cache)
                .unwrap()
                .write_all(b"DAMAGE")
                .unwrap();
        } else if case == Scenario::NewManifest {
            let path = origin.join(&playlist);
            let body = fs::read_to_string(&path).unwrap();
            fs::write(path, body.replace("video0.ts", "video0.ts?revision=2")).unwrap();
        }
        engine.set_file_limit(id.clone(), None).await.unwrap();
        engine.resume_download(id.clone()).await.unwrap();
    }
    let done = completed(&engine, &id).await;
    assert_eq!(done.file_name, "Full test.mkv");
    assert_eq!(Some(done.fragments_done), done.fragment_count);
    let folder = Path::new(&done.save_dir);
    assert_eq!(fs::read_dir(folder).unwrap().count(), 1);
    check_output(&folder.join(done.file_name));
    {
        let seen = log.lock().unwrap();
        if case == Scenario::Dash {
            assert_eq!(
                seen.iter()
                    .filter(|name| *name == "chunk-stream0-00003.m4s")
                    .count(),
                2,
                "{seen:?}"
            );
        } else {
            let expected = if case == Scenario::Resume { 1 } else { 2 };
            assert_eq!(
                seen.iter().filter(|name| *name == "video0.ts").count(),
                expected,
                "{seen:?}"
            );
        }
    }
    engine.shutdown().await.unwrap();
    server.abort();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires yt-dlp, FFmpeg 7+ and ffprobe in PATH"]
async fn generated_dash_retry_and_hls_resume() {
    for scenario in [
        Scenario::Dash,
        Scenario::Resume,
        Scenario::Corrupt,
        Scenario::NewManifest,
    ] {
        eprintln!("generated local video case {scenario:?}");
        local_media(scenario).await;
    }
}
