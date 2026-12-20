//! Optional media support. yt-dlp resolves URLs and FFmpeg combines local
//! tracks. The engine owns all fragment HTTP, limits, retries and publishing.
mod cache;
mod fetch;
mod playlist;
pub(super) use cache::{Cache, discard_cache};

use super::{
    Category, DownloadStatus, disk,
    http::{self, Failure, Source},
    live::Span,
    names,
    store::Record,
    transfer::{Sample, Transfer, blocking},
};
use futures_util::{StreamExt, stream};
use serde::Serialize;
use std::{
    env,
    fs::File,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, atomic::Ordering::Relaxed},
    time::{Duration, Instant},
};
use tokio::{io::AsyncReadExt, process::Command};
use tokio_util::sync::CancellationToken;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolStatus {
    pub yt_dlp: bool,
    pub ffmpeg: bool,
    pub torrents: bool,
}

pub fn tool_status() -> ToolStatus {
    ToolStatus {
        yt_dlp: executable("yt-dlp").is_some(),
        ffmpeg: executable("ffmpeg").is_some(),
        torrents: cfg!(feature = "torrents"),
    }
}

fn executable(name: &str) -> Option<PathBuf> {
    let exe = format!("{name}{}", env::consts::EXE_SUFFIX);
    let tools = env::current_exe().ok()?.parent()?.join("tools");
    let path = env::var_os("PATH").unwrap_or_default();
    std::iter::once(tools)
        .chain(env::split_paths(&path))
        .filter(|p| p.is_absolute() && !p.to_string_lossy().starts_with(r"\\"))
        .map(|p| p.join(&exe))
        .find(|p| p.is_file())
}

fn tool(name: &str) -> Result<Command, Failure> {
    let path = executable(name).ok_or_else(|| {
        Failure::fatal(format!(
            "Install {name} or put it in the tools folder beside Better Download Manager."
        ))
    })?;
    let mut cmd = Command::new(&path);
    cmd.kill_on_drop(true)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    // Do not search for sidecars, settings or DLLs in a download directory.
    if let Some(dir) = path.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    Ok(cmd)
}

async fn extract(transfer: &Transfer) -> Result<playlist::Video, Failure> {
    let quality = transfer.record.media_height.map_or_else(
        || "bv*+ba/b".to_owned(),
        |h| format!("bv*[height<={h}]+ba/b[height<={h}]/b[height=?{h}]"),
    );
    let mut cmd = tool("yt-dlp")?;
    cmd.args([
        "--ignore-config",
        "--no-plugin-dirs",
        "--no-cache-dir",
        "--no-playlist",
        "--no-warnings",
        "--no-progress",
        "--skip-download",
        "--dump-single-json",
        "--socket-timeout",
        "20",
        "--retries",
        "2",
        "-f",
        &quality,
        "--",
        transfer.source.url.as_str(),
    ])
    .stdout(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|_| Failure::fatal("Could not start yt-dlp."))?;
    const MAX_JSON: u64 = 32 * 1024 * 1024;
    let mut output = Vec::new();
    child
        .stdout
        .take()
        .ok_or_else(|| Failure::fatal("No metadata pipe."))?
        .take(MAX_JSON + 1)
        .read_to_end(&mut output)
        .await?;
    if output.len() as u64 > MAX_JSON {
        return Err(Failure::fatal("The video description exceeds 32 MiB."));
    }
    if !child.wait().await?.success() {
        return Err(Failure::fatal(
            "Could not resolve the video. Check the link, quality and yt-dlp installation.",
        ));
    }
    serde_json::from_slice(&output).map_err(|_| Failure::fatal("Invalid yt-dlp metadata."))
}

async fn plan(transfer: &Transfer) -> Result<(String, Vec<playlist::Track>), Failure> {
    let video = extract(transfer).await?;
    if video.is_live == Some(true)
        || matches!(
            video.live_status.as_deref(),
            Some("is_live" | "is_upcoming" | "post_live")
        )
    {
        return Err(Failure::fatal(
            "Choose a finished video, not a live stream.",
        ));
    }
    let title = transfer
        .record
        .preferred_name
        .clone()
        .or(video.title)
        .unwrap_or_else(|| "Video".into());
    let mut name = names::safe_name(&title);
    if !name.to_ascii_lowercase().ends_with(".mkv") {
        name = names::safe_name(&format!("{name}.mkv"));
    }
    let formats = video
        .requested_formats
        .unwrap_or_else(|| vec![video.format]);
    if !(1..=2).contains(&formats.len()) {
        return Err(Failure::fatal(
            "Choose one video with at most one audio track.",
        ));
    }
    let mut tracks = Vec::new();
    for format in formats {
        tracks.push(format.track(&transfer.source).await?);
    }
    Ok((name, tracks))
}

fn update_progress(transfer: &mut Transfer) {
    let d = &mut transfer.record.download;
    d.downloaded_bytes = transfer
        .record
        .media_tracks
        .iter()
        .map(|track| track.size)
        .sum();
    d.fragments_done = transfer
        .record
        .media_tracks
        .iter()
        .map(|track| track.completed as u32)
        .sum();
}

async fn download_track(
    transfer: &mut Transfer,
    track: playlist::Track,
    index: usize,
) -> Result<(), Failure> {
    let dir = PathBuf::from(&transfer.record.download.save_dir);
    let mut writer = cache::Writer::resume(
        dir,
        &mut transfer.record.media_tracks[index],
        &track,
        &transfer.stop,
    )
    .await?;
    update_progress(transfer);
    transfer.publish(None).await?;
    let completed = transfer.record.media_tracks[index].completed;
    let pool = Arc::new(fetch::Pool::new(transfer, track.source)?);
    let workers = transfer.limit.clamp(1, 6) as usize;
    let shared = pool.clone();
    let pending = stream::iter(track.fragments.into_iter().skip(completed))
        .map(move |part| {
            let pool = shared.clone();
            async move { pool.fetch(part).await }
        })
        .buffered(workers);
    tokio::pin!(pending);
    let mut last = Instant::now();
    let mut checkpoint = last;
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            _ = transfer.stop.cancelled() => {
                writer.sync().await?;
                transfer.publish(None).await?;
                return Err(Failure::cancelled());
            }
            _ = tick.tick() => {
                let elapsed=last.elapsed().as_secs_f64().max(0.001);
                last=Instant::now();
                transfer.sample(Sample {
                    bytes:pool.bytes.load(Relaxed), total:None,
                    speed:(pool.traffic.swap(0,Relaxed) as f64/elapsed) as u64,
                    connections:pool.active.load(Relaxed), ..Default::default()
                }).await?;
            }
            next = pending.next() => {
                let Some(part)=next else {break;};
                let file = match part {
                    Ok(file)=>file,
                    Err(e)=> {
                        writer.sync().await?;
                        transfer.publish(None).await?;
                        return Err(e);
                    }
                };
                writer.append(&mut transfer.record.media_tracks[index],file,&transfer.stop).await?;
                update_progress(transfer);
                if checkpoint.elapsed()>=Duration::from_secs(1) || transfer.record.download.fragments_done==1 {
                    writer.sync().await?;
                    transfer.publish(None).await?;
                    checkpoint=Instant::now();
                }
            }
        }
    }
    writer.sync().await?;
    transfer.publish(None).await
}

async fn mux(record: &Record, output: File, stop: &CancellationToken) -> Result<u64, Failure> {
    output.set_len(0)?;
    let mut cmd = tool("ffmpeg")?;
    cmd.args(["-nostdin", "-hide_banner", "-v", "error", "-xerror"]);
    let mut inputs = Vec::new();
    for cache in &record.media_tracks {
        let path = cache.checked_path(Path::new(&record.download.save_dir))?;
        let mut opts = File::options();
        opts.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            opts.share_mode(windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ);
        }
        // Keep a read lock while FFmpeg reads. No network, playlist or concat inputs.
        inputs.push(opts.open(&path)?);
        cmd.args([
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            "mov,mp4,m4a,3gp,3g2,mj2,mpegts,matroska,webm,aac,mp3,flac,ogg",
            "-i",
        ])
        .arg(path);
    }
    cmd.args(["-map", "0:v:0?", "-map", "0:a:0?"]);
    if record.media_tracks.len() == 2 {
        cmd.args(["-map", "1:a:0?"]);
    }
    // The inherited descriptor is seekable and belongs to the reserved
    // .part file. No shell, arbitrary output pathname, or overwrite prompt.
    cmd.args(["-map_metadata", "-1", "-c", "copy", "-f", "matroska", "fd:"])
        .stdout(Stdio::from(output.try_clone()?));
    let mut child = cmd
        .spawn()
        .map_err(|_| Failure::fatal("Could not start FFmpeg."))?;
    let status = tokio::select! {
        _=stop.cancelled() => { let _=child.kill().await; return Err(Failure::cancelled()); }
        result=child.wait()=>result?,
    };
    let size = output.metadata()?.len();
    if !status.success() || size == 0 {
        return Err(Failure::fatal(
            "FFmpeg could not combine the media tracks. Use FFmpeg 7 or newer.",
        ));
    }
    blocking(move || output.sync_all()).await?;
    Ok(size)
}

pub(super) async fn run(mut transfer: Transfer) -> Result<Record, Failure> {
    let _ = tool("ffmpeg")?;
    let (name, tracks) = tokio::select! {
        _ = transfer.stop.cancelled() => return Err(Failure::cancelled()),
        result=tokio::time::timeout(Duration::from_secs(120),plan(&transfer)) =>
            result.map_err(|_|Failure::transient("Timed out resolving the media link."))??,
    };
    let mut record = transfer.record.clone();
    record.download.category = Category::Video;
    if record.auto_folder && record.file_id.is_none() {
        record.download.save_dir = transfer
            .folders
            .get(&Category::Video)
            .unwrap_or(&transfer.default_folder)
            .clone();
    }
    if record.media_tracks.len() != tracks.len() {
        discard_cache(&record)?;
        record.media_tracks = (0..tracks.len()).map(|_| Cache::new()).collect();
    }
    let prepared = blocking(move || disk::reserve(record, &name, false)).await?;
    transfer.record = prepared.record;
    transfer.record.pending_name = None;
    transfer.record.set_progress(Vec::new());
    let d = &mut transfer.record.download;
    d.status = DownloadStatus::Downloading;
    d.resumable = true;
    d.total_bytes = None;
    d.fragment_count = Some(
        tracks
            .iter()
            .map(|track| track.fragments.len() as u32)
            .sum(),
    );
    update_progress(&mut transfer);
    transfer.publish(None).await?;
    for (index, track) in tracks.into_iter().enumerate() {
        download_track(&mut transfer, track, index).await?;
    }
    transfer.record.download.status = DownloadStatus::Verifying;
    transfer.publish(None).await?;
    let len = mux(&transfer.record, prepared.file, &transfer.stop).await?;
    transfer.record.download.total_bytes = Some(len);
    transfer.record.set_progress(vec![Span {
        start: 0,
        end: Some(len),
        written: len,
    }]);
    discard_cache(&transfer.record)?;
    transfer.record.media_tracks.clear();
    transfer.finalize().await
}
