//! Headless engine. All public operations share the same ordered scheduler
//! whether invoked by a Tauri command or a loopback HTTP integration test.

// Keep request paths, query tokens and headers out of the dev console.
macro_rules! transfer_log {
    ($($arg:tt)*) => {
        if cfg!(debug_assertions) {
            $crate::engine::log_event(format_args!($($arg)*));
        }
    };
}

fn log_event(event: std::fmt::Arguments<'_>) {
    static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    eprintln!("[bdm +{:.3}s] {event}", START.elapsed().as_secs_f64());
}

mod cookies;
pub use cookies::DownloadCookie;
mod checksum;
mod disk;
mod hosts;
mod http;
mod limiter;
mod live;
mod manager;
mod model;
mod names;
mod schedule;
pub use schedule::Schedule;
mod media;
mod store;
mod torrent;
mod transfer;
pub use media::{ToolStatus, tool_status};
mod workers;

use live::Span;
use manager::{Manager, PendingStop};
pub use model::*;

pub fn valid_link(text: &str) -> bool {
    !text.contains(char::is_whitespace) && http::parse_url(text).is_ok()
}

pub fn clipboard_candidate(text: &str) -> bool {
    valid_link(text)
        && http::parse_url(text)
            .is_ok_and(|url| names::category(url.path(), None) != Category::Other)
}
use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
    time::{Duration, Instant},
};
use tokio::sync::{Mutex, oneshot};

type Command = Box<dyn FnOnce(&mut Manager) + Send>;
const CLOSED: &str = "The download engine has closed.";

struct Control {
    tx: mpsc::Sender<Command>,
    thread: parking_lot::Mutex<Option<thread::JoinHandle<()>>>,
    // Serialize multi-step UI actions such as pause + delete. The actor
    // remains free to process checkpoints and completion notifications.
    actions: Mutex<()>,
}

#[derive(Clone)]
pub struct Engine {
    control: Arc<Control>,
}

impl Engine {
    /// Open the database and start the scheduler in the current Tokio runtime.
    /// The directory belongs to this profile, separate from download folders.
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, String> {
        let runtime = tokio::runtime::Handle::try_current().map_err(|e| e.to_string())?;
        let dir = dir.as_ref().to_owned();
        let (tx, rx) = mpsc::channel::<Command>();
        let (ready_tx, ready_rx) = mpsc::sync_channel(1);
        let control = Arc::new(Control {
            tx,
            thread: parking_lot::Mutex::new(None),
            actions: Mutex::new(()),
        });
        let weak = Arc::downgrade(&control);
        let handle = thread::Builder::new()
            .name("bdm-scheduler".into())
            .spawn(move || {
                let _guard = runtime.enter();
                let mut manager = match Manager::open(&dir, weak) {
                    Ok(m) => m,
                    Err(error) => {
                        let _ = ready_tx.send(Err(error));
                        return;
                    }
                };
                let _ = ready_tx.send(Ok(()));
                let interval = Duration::from_millis(100);
                let mut next = Instant::now() + interval;
                while !manager.exit {
                    match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                        Ok(command) => {
                            command(&mut manager);
                            manager.schedule();
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                    }
                    if Instant::now() >= next {
                        manager.tick();
                        next = Instant::now() + interval;
                    }
                }
            })
            .map_err(|e| format!("Could not start the scheduler: {e}"))?;
        *control.thread.lock() = Some(handle);
        ready_rx.recv().map_err(|_| CLOSED)??;
        Ok(Self { control })
    }

    fn dispatch<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut Manager) -> Result<T, String> + Send + 'static,
    ) -> Result<oneshot::Receiver<Result<T, String>>, String> {
        let (tx, rx) = oneshot::channel();
        self.control
            .tx
            .send(Box::new(move |manager| {
                let _ = tx.send(operation(manager));
            }))
            .map_err(|_| CLOSED)?;
        Ok(rx)
    }

    async fn call<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut Manager) -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        self.dispatch(operation)?.await.map_err(|_| CLOSED)?
    }

    fn checkpoint_blocking(&self, id: String, spans: Vec<Span>) -> Result<(), String> {
        self.dispatch(move |manager| manager.checkpoint(&id, spans))?
            .blocking_recv()
            .map_err(|_| CLOSED)?
    }

    /// Receives the snapshot before returning. Return false to drop this sink.
    pub async fn subscribe(
        &self,
        sink: impl FnMut(EngineEvent) -> bool + Send + 'static,
    ) -> Result<(), String> {
        self.call(move |manager| manager.subscribe(Box::new(sink)))
            .await
    }

    pub async fn list_downloads(&self) -> Result<Vec<Download>, String> {
        self.call(|manager| Ok(manager.list())).await
    }

    pub async fn get_download_detail(&self, id: String) -> Result<DownloadDetail, String> {
        self.call(move |manager| manager.detail(&id)).await
    }

    pub async fn get_settings(&self) -> Result<Settings, String> {
        self.call(|manager| Ok(manager.settings.clone())).await
    }

    pub async fn update_settings(&self, settings: Settings) -> Result<Settings, String> {
        self.call(move |manager| manager.update_settings(settings))
            .await
    }

    pub async fn set_speed_mode(&self, mode: SpeedMode) -> Result<(), String> {
        self.call(move |manager| {
            let mut settings = manager.settings.clone();
            settings.speed_mode = mode;
            manager.update_settings(settings).map(|_| ())
        })
        .await
    }

    pub async fn probe_url(
        &self,
        url: String,
        headers: Option<Headers>,
    ) -> Result<ProbeResult, String> {
        let (hosts, ceiling) = self
            .call(|manager| {
                Ok((
                    manager.hosts.clone(),
                    manager.settings.max_connections_per_download,
                ))
            })
            .await?;
        let source = http::Source {
            url: http::parse_url(&url)?,
            headers: http::headers(headers.as_ref(), None)?,
            cookies: Arc::default(),
            hosts,
            ceiling,
        };
        let client = http::client().map_err(|e| e.message)?;
        let probe = match source.probe(&client, false).await {
            Err(e) if matches!(e.kind, http::Kind::Unsatisfied(_)) => {
                source.probe(&client, true).await
            }
            result => result,
        };
        let mut result = probe.map_err(|e| e.message)?.result;
        result.url = url.trim().to_owned();
        if headers.is_none() {
            let preview = result.clone();
            self.call(move |manager| {
                manager.recent_probe = Some((Instant::now(), preview));
                Ok(())
            })
            .await?;
        }
        Ok(result)
    }

    pub async fn add_download(&self, request: AddDownloadRequest) -> Result<Download, String> {
        self.call(move |manager| manager.add(request, Vec::new()))
            .await
    }

    pub async fn capture_download(
        &self,
        request: AddDownloadRequest,
        cookies: Vec<DownloadCookie>,
        refresh_id: Option<String>,
    ) -> Result<Download, String> {
        let _guard = self.control.actions.lock().await;
        self.call(move |manager| match refresh_id {
            Some(id) => manager.refresh_capture(&id, request, cookies),
            None => manager.add(request, cookies),
        })
        .await
    }

    async fn wait_stopped(waits: PendingStop) -> Result<(), String> {
        let mut error = waits.error;
        for mut wait in waits.workers {
            match wait.wait_for(Option::is_some).await {
                Ok(result) => {
                    if let Some(Err(message)) = result.as_ref() {
                        error = Some(message.clone());
                    }
                }
                Err(_) => error = Some(CLOSED.to_owned()),
            }
        }
        error.map_or(Ok(()), Err)
    }

    async fn pause(&self, id: Option<String>) -> Result<(), String> {
        let waits = self
            .call(move |manager| manager.pause(id.as_deref()))
            .await?;
        Self::wait_stopped(waits).await
    }

    pub async fn pause_download(&self, id: String) -> Result<(), String> {
        let _guard = self.control.actions.lock().await;
        self.pause(Some(id)).await
    }

    pub async fn pause_all(&self) -> Result<(), String> {
        let _guard = self.control.actions.lock().await;
        self.pause(None).await
    }

    pub async fn resume_download(&self, id: String) -> Result<(), String> {
        let _guard = self.control.actions.lock().await;
        self.call(move |manager| manager.resume(Some(&id), None))
            .await
    }

    pub async fn resume_all(&self) -> Result<(), String> {
        let _guard = self.control.actions.lock().await;
        self.call(move |manager| manager.resume(None, None)).await
    }

    pub async fn remove_download(&self, id: String, delete_file: bool) -> Result<(), String> {
        let _guard = self.control.actions.lock().await;
        self.pause(Some(id.clone())).await?;
        self.call(move |manager| manager.remove(id, delete_file))
            .await
    }

    pub async fn refresh_url(&self, id: String, url: String) -> Result<(), String> {
        let _guard = self.control.actions.lock().await;
        self.call(move |manager| manager.resume(Some(&id), Some(url)))
            .await
    }

    pub async fn set_file_limit(&self, id: String, rate: Option<u64>) -> Result<(), String> {
        self.call(move |manager| manager.file_limit(&id, rate))
            .await
    }

    pub async fn verify_download(&self, id: String, expected: String) -> Result<String, String> {
        let expected = checksum::normalize(&expected)?;
        let lookup = id.clone();
        let record = self
            .call(move |manager| manager.completed_record(&lookup))
            .await?;
        let len = expected.len();
        let digest = tokio::task::spawn_blocking(move || {
            checksum::digest(&record, true, len, &Default::default())
        })
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.message)?;
        let verified = digest == expected;
        let result = digest.clone();
        self.call(move |manager| manager.store_verification(&id, expected, result))
            .await?;
        if !verified {
            return Err(format!("Checksum mismatch. Actual checksum: {digest}"));
        }
        Ok(digest)
    }

    pub async fn set_priority(&self, id: String, priority: Priority) -> Result<(), String> {
        self.call(move |manager| manager.priority(&id, priority))
            .await
    }

    pub async fn file_path(&self, id: String, open: bool) -> Result<PathBuf, String> {
        self.call(move |manager| manager.path(&id, open)).await
    }

    /// Cancel network work, drain writers and commits, then release SQLite and
    /// the per-profile lock before returning to the caller.
    pub async fn shutdown(&self) -> Result<(), String> {
        let _guard = self.control.actions.lock().await;
        if self.control.thread.lock().is_none() {
            return Ok(());
        }
        let waits = self
            .call(|manager| {
                manager.stopping = true;
                manager.pause(None)
            })
            .await?;
        let result = Self::wait_stopped(waits).await;
        self.call(|manager| {
            manager.exit = true;
            Ok(())
        })
        .await?;
        let thread = self.control.thread.lock().take();
        if let Some(thread) = thread {
            tokio::task::spawn_blocking(move || {
                thread
                    .join()
                    .map_err(|_| "The scheduler stopped unexpectedly.".to_string())
            })
            .await
            .map_err(|e| e.to_string())??;
        }
        result
    }
}
