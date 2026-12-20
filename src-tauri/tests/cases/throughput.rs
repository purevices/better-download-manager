use crate::support::{MIB, profile};
use better_download_manager::engine::*;
use std::time::{Duration, Instant};
use tokio::{sync::mpsc, time};

/// Run explicitly with --ignored --nocapture. The profile and file are disposable.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "downloads 100 MiB from a public test server"]
async fn real_download() {
    let url = std::env::var("BDM_BENCH_URL")
        .unwrap_or_else(|_| "https://proof.ovh.net/files/100Mb.dat".to_owned());
    let connections = std::env::var("BDM_BENCH_CONNECTIONS")
        .ok()
        .map(|s| s.parse().expect("numeric connection limit"));
    let (_dir, engine) = profile().await;
    let (tx, mut events) = mpsc::unbounded_channel();
    engine
        .subscribe(move |e| tx.send(e).is_ok())
        .await
        .expect("subscribe");
    let start = Instant::now();
    let mut last = start;
    let mut previous = 0;
    let mut active = 0;
    let mut tick = time::interval(Duration::from_secs(1));
    tick.tick().await;
    let request = AddDownloadRequest {
        url,
        connections,
        file_name: None,
        save_dir: None,
        headers: None,
        referrer: None,
        speed_limit_bps: None,
        expected_checksum: None,
        kind: DownloadKind::Http,
        start_paused: false,
        priority: Priority::Normal,
    };
    let id = engine.add_download(request).await.expect("start").id;
    let mib = |n: u64| n as f64 / MIB as f64;
    let result = loop {
        tokio::select! {
            _ = tick.tick() => {
                let detail = engine.get_download_detail(id.clone()).await.expect("detail");
                let d = detail.download;
                let now = Instant::now();
                let rate = mib(d.downloaded_bytes.saturating_sub(previous)) / now.duration_since(last).as_secs_f64();
                previous = d.downloaded_bytes;
                last = now;
                let mut slots = String::new();
                for c in detail.connections {
                    use std::fmt::Write;
                    write!(slots, " #{} {:?} {} {:.2} MiB/s ({:.2} MiB)", c.id, c.state,
                        c.remote_addr.as_deref().unwrap_or("-"), mib(c.speed_bps), mib(c.bytes)).unwrap();
                }
                println!("{:6.2}s {:.2} MiB +{rate:.2} MiB/s display={:.2} ETA={:?} active={} segments={}{}",
                    start.elapsed().as_secs_f64(), mib(previous), mib(d.speed_bps), d.eta_secs,
                    d.connections, detail.segments.len(), slots);
                if start.elapsed() > Duration::from_secs(180) {
                    break Err("benchmark timed out".to_owned());
                }
            }
            Some(event) = events.recv() => match event {
                EngineEvent::Updated { download: d } | EngineEvent::Added { download: d } => {
                    let secs = start.elapsed().as_secs_f64();
                    println!("{secs:6.2}s {:?} total={:?} resumable={}", d.status, d.total_bytes, d.resumable);
                    match d.status {
                        DownloadStatus::Completed => {
                            println!("complete bytes={} seconds={secs:.3} average={:.2} MiB/s",
                                d.downloaded_bytes, mib(d.downloaded_bytes) / secs);
                            break Ok(());
                        }
                        DownloadStatus::Error | DownloadStatus::NeedsRefresh => break Err(d.error.unwrap_or_default()),
                        _ => {}
                    }
                }
                EngineEvent::Progress { updates, .. } => for u in updates {
                    if active != u.connections {
                        active = u.connections;
                        println!("{:6.2}s active={active} {:.2} MiB", start.elapsed().as_secs_f64(), mib(u.downloaded_bytes));
                    }
                }
                _ => {}
            }
        }
    };
    engine.shutdown().await.expect("shutdown");
    result.expect("successful transfer");
}
