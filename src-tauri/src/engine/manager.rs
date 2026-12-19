use super::{
    AddDownloadRequest, ConnectionState, Control, Download, DownloadDetail,
    DownloadStatus as Status, Engine, EngineEvent, Priority, ProbeResult, ProgressUpdate,
    SegmentState, Settings, disk,
    hosts::Hosts,
    http::{self, Failure, Kind, Source},
    limiter::{Capacity, Limiter},
    live::{Live, Meter, Span},
    model::now,
    names,
    store::{self, Record, Store},
    transfer::{Transfer, recover_rename},
};
use crate::platform;
use std::{
    cmp::Reverse,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
    time::{Duration, Instant},
};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

pub(super) type Listener = Box<dyn FnMut(EngineEvent) -> bool + Send + 'static>;
#[derive(Default)]
pub(super) struct PendingStop {
    pub workers: Vec<watch::Receiver<Option<Result<(), String>>>>,
    pub error: Option<String>,
}

struct Active {
    cancel: CancellationToken,
    done: watch::Sender<Option<Result<(), String>>>,
    resuming: bool,
    meter: Option<(Arc<Live>, Meter)>,
    previous: Option<ProgressUpdate>,
}

struct Job {
    record: Record,
    active: Option<Active>,
}

impl Job {
    fn view(&self) -> Download {
        let mut d = self.record.download.clone();
        if let Some((live, meter)) = self.active.as_ref().and_then(|a| a.meter.as_ref()) {
            meter.apply(live, &mut d, live.active_count());
        }
        d
    }

    fn detail(&self) -> DownloadDetail {
        let mut download = self.record.download.clone();
        let (segments, connections) =
            if let Some((live, meter)) = self.active.as_ref().and_then(|a| a.meter.as_ref()) {
                let (segments, connections) = live.detail();
                let active = connections
                    .iter()
                    .filter(|c| c.state == ConnectionState::Active)
                    .count();
                meter.apply(live, &mut download, active);
                (segments, connections)
            } else {
                let state = if self.record.download.status == Status::Error {
                    SegmentState::Failed
                } else {
                    SegmentState::Idle
                };
                (
                    self.record
                        .spans
                        .iter()
                        .enumerate()
                        .map(|(i, span)| span.detail(i, state, 0))
                        .collect(),
                    Vec::new(),
                )
            };
        DownloadDetail {
            download,
            segments,
            connections,
        }
    }
}

// SQLite, queue transitions and event ordering all live on this one thread.
// It does no network I/O. Workers and writers send only control/checkpoint
// messages here, never individual chunks.
pub(super) struct Manager {
    control: Weak<Control>,
    store: Store,
    jobs: Vec<Job>,
    pub settings: Settings,
    pub hosts: Arc<Hosts>,
    limiter: Arc<Limiter>,
    capacity: Capacity,
    listeners: Vec<Listener>,
    pub recent_probe: Option<(Instant, ProbeResult)>,
    last_tick: Instant,
    keeping_awake: bool,
    pub stopping: bool,
    pub exit: bool,
}

impl Manager {
    pub fn open(dir: &Path, control: Weak<Control>) -> Result<Self, String> {
        let mut store = Store::open(dir)?;
        let settings = store.settings()?.validate()?;
        let mut jobs = Vec::new();
        for mut record in store.load()? {
            if record.download.status.running()
                || record.pending_name.is_some()
                || record.download.status == Status::Queued
            {
                match recover_rename(&mut record) {
                    Ok(true) => {}
                    Ok(false) => record.download.status = Status::Paused,
                    Err(error) => {
                        record.download.status = Status::Error;
                        record.download.error = Some(error.to_string());
                    }
                }
                store.save(&record)?;
            }
            jobs.push(Job {
                record,
                active: None,
            });
        }
        let limiter = Limiter::new();
        let capacity = Capacity::default();
        Ok(Self {
            control,
            store,
            jobs,
            settings,
            hosts: Arc::default(),
            limiter,
            capacity,
            listeners: Vec::new(),
            recent_probe: None,
            last_tick: Instant::now(),
            keeping_awake: false,
            stopping: false,
            exit: false,
        })
    }

    fn index(&self, id: &str) -> Result<usize, String> {
        self.jobs
            .iter()
            .position(|j| j.record.download.id == id)
            .ok_or_else(|| "Download not found.".into())
    }

    pub fn list(&self) -> Vec<Download> {
        self.jobs.iter().map(Job::view).collect()
    }

    pub fn detail(&self, id: &str) -> Result<DownloadDetail, String> {
        Ok(self.jobs[self.index(id)?].detail())
    }

    pub fn subscribe(&mut self, mut listener: Listener) -> Result<(), String> {
        if !listener(EngineEvent::Snapshot {
            downloads: self.list(),
        }) {
            return Err("The event channel is closed.".into());
        }
        self.listeners.push(listener);
        Ok(())
    }

    fn send(&mut self, event: EngineEvent) {
        self.listeners
            .retain_mut(|listener| listener(event.clone()));
    }

    fn updated(&mut self, index: usize) {
        let download = self.jobs[index].view();
        if let Some(active) = &mut self.jobs[index].active {
            active.previous = Some(ProgressUpdate::from(&download));
        }
        self.send(EngineEvent::Updated { download });
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;
        if self
            .recent_probe
            .as_ref()
            .is_some_and(|(at, _)| at.elapsed() >= Duration::from_secs(60))
        {
            self.recent_probe = None;
        }
        let mut updates = Vec::new();
        let mut global_down_bps = 0_u64;
        for job in &mut self.jobs {
            let Some(active) = &mut job.active else {
                continue;
            };
            let Some((live, meter)) = &mut active.meter else {
                continue;
            };
            meter.sample(live, elapsed);
            let mut view = job.record.download.clone();
            meter.apply(live, &mut view, live.active_count());
            global_down_bps = global_down_bps.saturating_add(view.speed_bps);
            let current = ProgressUpdate::from(&view);
            if active.previous.as_ref() != Some(&current) {
                active.previous = Some(current.clone());
                updates.push(current);
            }
        }
        self.capacity
            .sample(global_down_bps, self.limiter.enabled());
        if global_down_bps > 0 {
            self.limiter.set(self.capacity.limit(&self.settings));
        }
        if !self.listeners.is_empty() {
            self.send(EngineEvent::Progress {
                updates,
                global_down_bps,
                global_up_bps: 0,
            });
        }
    }

    pub fn add(&mut self, request: AddDownloadRequest) -> Result<Download, String> {
        if self.stopping {
            return Err("The download manager is closing.".into());
        }
        let url = http::parse_url(&request.url)?;
        http::headers(request.headers.as_ref(), request.referrer.as_deref())?;
        // The UI can probe and then choose Start paused. Reuse only display
        // metadata from its most recent public probe. A transfer always
        // performs its own GET before trusting a validator or writing data.
        let preview = self.recent_probe.as_ref().map(|(_, p)| p).filter(|p| {
            request.headers.is_none() && request.referrer.is_none() && p.url == request.url.trim()
        });
        let name = request.file_name.filter(|s| !s.trim().is_empty());
        let file_name = name
            .as_deref()
            .map(names::safe_name)
            .or_else(|| preview.map(|p| p.file_name.clone()))
            .unwrap_or_else(|| names::filename(&url, None));
        let save_dir = request
            .save_dir
            .unwrap_or_else(|| self.settings.download_dir.clone());
        if !Path::new(&save_dir).is_absolute() {
            return Err("Choose an absolute download folder.".into());
        }
        let download = Download {
            id: Uuid::new_v4().to_string(),
            url: request.url.trim().to_owned(),
            final_url: preview.map(|p| p.final_url.clone()),
            category: names::category(&file_name, preview.and_then(|p| p.mime.as_deref())),
            file_name,
            save_dir,
            total_bytes: preview.and_then(|p| p.total_bytes),
            downloaded_bytes: 0,
            status: if request.start_paused {
                Status::Paused
            } else {
                Status::Queued
            },
            error: None,
            http_status: None,
            speed_bps: 0,
            eta_secs: None,
            connections: 0,
            resumable: preview.is_some_and(|p| p.resumable),
            priority: request.priority,
            added_at: now(),
            completed_at: None,
            web_page: request.referrer.filter(|s| !s.is_empty()),
        };
        let record = Record {
            download: download.clone(),
            validators: Default::default(),
            preferred_name: name.map(|_| download.file_name.clone()),
            connections: request.connections.map(|n| n.clamp(1, 16)),
            file_id: None,
            pending_name: None,
            spans: Vec::new(),
            protected_headers: store::seal_headers(request.headers.as_ref())?,
        };
        self.store.save(&record)?;
        self.jobs.push(Job {
            record,
            active: None,
        });
        self.send(EngineEvent::Added {
            download: download.clone(),
        });
        Ok(download)
    }

    fn replace(&mut self, index: usize, record: Record) -> Result<(), String> {
        self.store.save(&record)?;
        self.jobs[index].record = record;
        self.updated(index);
        Ok(())
    }

    pub fn priority(&mut self, id: &str, priority: Priority) -> Result<(), String> {
        let index = self.index(id)?;
        let mut record = self.jobs[index].record.clone();
        record.download.priority = priority;
        self.replace(index, record)
    }

    pub fn update_settings(&mut self, settings: Settings) -> Result<Settings, String> {
        let settings = settings.validate()?;
        let startup_changed = self.settings.start_with_windows != settings.start_with_windows;
        if startup_changed {
            platform::startup(settings.start_with_windows)?;
        }
        if let Err(e) = self.store.save_settings(&settings) {
            if startup_changed {
                let _ = platform::startup(self.settings.start_with_windows);
            }
            return Err(e);
        }
        self.settings = settings.clone();
        Ok(settings)
    }

    pub fn pause(&mut self, id: Option<&str>) -> Result<PendingStop, String> {
        let mut waits = PendingStop::default();
        if let Some(id) = id {
            self.index(id)?;
        }
        for index in 0..self.jobs.len() {
            let job = &self.jobs[index];
            if id.is_some_and(|id| id != job.record.download.id) {
                continue;
            }
            if let Some(active) = &job.active {
                waits.workers.push(active.done.subscribe());
                active.cancel.cancel();
            } else if job.record.download.status == Status::Queued {
                let mut record = job.record.clone();
                record.download.status = Status::Paused;
                // A database error on one queued row must never short-circuit
                // cancellation or the flushes of other downloads during quit.
                if let Err(message) = self.replace(index, record) {
                    let d = &mut self.jobs[index].record.download;
                    d.status = Status::Error;
                    d.error = Some(message.clone());
                    waits.error = Some(message);
                    self.updated(index);
                }
            }
        }
        Ok(waits)
    }

    pub fn resume(&mut self, id: Option<&str>, url: Option<String>) -> Result<(), String> {
        if self.stopping {
            return Err("The download manager is closing.".into());
        }
        if let Some(id) = id {
            self.index(id)?;
        }
        for index in 0..self.jobs.len() {
            let job = &self.jobs[index];
            if id.is_some_and(|id| id != job.record.download.id) {
                continue;
            }
            let status = job.record.download.status;
            if url.is_some() && status != Status::NeedsRefresh {
                return Err("This download does not need a new URL.".into());
            }
            if id.is_none() && status != Status::Paused {
                continue;
            }
            if !matches!(
                status,
                Status::Paused | Status::Error | Status::NeedsRefresh
            ) {
                continue;
            }
            let mut record = job.record.clone();
            if let Some(link) = url.as_deref() {
                let new = http::parse_url(link)?;
                if new.origin() != http::parse_url(&record.download.url)?.origin() {
                    record.protected_headers.clear();
                }
                record.download.url = link.trim().to_owned();
                record.download.final_url = None;
            }
            record.download.status = Status::Queued;
            record.download.error = None;
            record.download.http_status = None;
            self.replace(index, record)?;
        }
        Ok(())
    }

    pub fn remove(&mut self, id: String, delete_file: bool) -> Result<(), String> {
        let index = self.index(&id)?;
        if self.jobs[index].active.is_some() {
            return Err("Download is still stopping.".into());
        }
        if delete_file {
            disk::remove_owned(&self.jobs[index].record)
                .map_err(|e| format!("Could not delete file: {e}"))?;
        }
        self.store.delete(&id)?;
        self.jobs.remove(index);
        self.send(EngineEvent::Removed { id });
        Ok(())
    }

    pub fn path(&self, id: &str, open: bool) -> Result<PathBuf, String> {
        let record = &self.jobs[self.index(id)?].record;
        let d = &record.download;
        let completed = d.status == Status::Completed;
        if open && !completed {
            return Err("Wait for this download to finish.".into());
        }
        let path = if completed { d.path() } else { d.part() };
        if disk::owned(record, &path).map_err(|e| e.to_string())? {
            return Ok(path);
        }
        if !open && Path::new(&d.save_dir).is_dir() {
            return Ok(PathBuf::from(&d.save_dir));
        }
        Err("The downloaded file was moved, deleted or replaced.".into())
    }

    pub fn schedule(&mut self) {
        let mut active = self.jobs.iter().filter(|j| j.active.is_some()).count();
        while !self.stopping && active < self.settings.max_concurrent as usize {
            let Some((index, _)) = self
                .jobs
                .iter()
                .enumerate()
                .filter(|(_, j)| j.record.download.status == Status::Queued)
                .min_by_key(|(_, j)| {
                    (
                        Reverse(j.record.download.priority),
                        j.record.download.added_at,
                    )
                })
            else {
                break;
            };
            match self.start(index) {
                Ok(()) => active += 1,
                Err(error) => {
                    let job = &mut self.jobs[index];
                    job.record.download.status = Status::Error;
                    job.record.download.error = Some(error);
                    let _ = self.store.save(&job.record);
                    self.updated(index);
                }
            }
        }
        // Stop the 20 ms token refill timer altogether when the queue is idle.
        self.limiter.set(if active == 0 {
            0
        } else {
            self.capacity.limit(&self.settings)
        });
        let awake = active != 0 && self.settings.prevent_sleep;
        if awake != self.keeping_awake {
            platform::keep_awake(awake);
            self.keeping_awake = awake;
        }
    }

    fn start(&mut self, index: usize) -> Result<(), String> {
        let control = self.control.upgrade().ok_or("The engine has closed.")?;
        let engine = Engine { control };
        let mut record = self.jobs[index].record.clone();
        let limit = record
            .connections
            .unwrap_or(self.settings.max_connections_per_download);
        let source = Source {
            url: http::parse_url(&record.download.url)?,
            headers: http::headers(
                record.headers()?.as_ref(),
                record.download.web_page.as_deref(),
            )?,
            hosts: self.hosts.clone(),
            ceiling: limit.max(self.settings.max_connections_per_download),
        };
        record.download.status = Status::Probing;
        self.store.save(&record)?;
        let id = record.download.id.clone();
        let cancel = CancellationToken::new();
        let (done, _) = watch::channel(None);
        self.jobs[index] = Job {
            record: record.clone(),
            active: Some(Active {
                cancel: cancel.clone(),
                done,
                resuming: record.file_id.is_some(),
                meter: None,
                previous: None,
            }),
        };
        self.updated(index);
        let transfer = Transfer {
            engine: engine.clone(),
            record,
            source,
            limiter: self.limiter.clone(),
            limit,
            stop: cancel,
        };
        tokio::spawn(async move {
            let result = tokio::spawn(transfer.execute())
                .await
                .unwrap_or_else(|e| Err(Failure::fatal(format!("Transfer task stopped: {e}"))));
            let _ = engine
                .call(move |manager| manager.finish(&id, result))
                .await;
        });
        Ok(())
    }

    // A worker's record predates any priority changes issued during transfer.
    pub fn stage(&mut self, mut record: Record, live: Option<Arc<Live>>) -> Result<(), String> {
        let index = self.index(&record.download.id)?;
        let job = &mut self.jobs[index];
        let active = job
            .active
            .as_mut()
            .ok_or("Download is no longer running.")?;
        record.download.priority = job.record.download.priority;
        self.store.save(&record)?;
        job.record = record;
        active.meter = live.map(|live| {
            let meter = Meter::new(&live);
            (live, meter)
        });
        self.updated(index);
        Ok(())
    }

    pub fn checkpoint(&mut self, id: &str, spans: Vec<Span>) -> Result<(), String> {
        let index = self.index(id)?;
        let mut record = self.jobs[index].record.clone();
        record.set_progress(spans);
        self.store.save(&record)?;
        self.jobs[index].record = record;
        Ok(())
    }

    fn finish(&mut self, id: &str, result: Result<Record, Failure>) -> Result<(), String> {
        let index = self.index(id)?;
        let job = &mut self.jobs[index];
        let active = job.active.take().ok_or("Download is no longer running.")?;
        let mut wait_result = Ok(());
        match result {
            Ok(mut record) => {
                record.download.priority = job.record.download.priority;
                job.record = record;
            }
            Err(e) if matches!(e.kind, Kind::Cancelled) => {
                job.record.download.status = Status::Paused;
            }
            Err(e) => {
                let d = &mut job.record.download;
                let expired = matches!(e.code, Some(403 | 410))
                    && (active.resuming || d.downloaded_bytes != 0);
                d.status = if expired {
                    Status::NeedsRefresh
                } else {
                    Status::Error
                };
                d.http_status = e.code;
                if active.cancel.is_cancelled() {
                    wait_result = Err(e.message.clone());
                }
                d.error = Some(e.message);
            }
        }
        if let Err(e) = self.store.save(&job.record) {
            job.record.download.status = Status::Error;
            job.record.download.error = Some(e.clone());
            wait_result = Err(e);
        }
        self.updated(index);
        active.done.send_replace(Some(wait_result));
        Ok(())
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        if self.keeping_awake {
            platform::keep_awake(false);
        }
    }
}
