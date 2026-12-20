use super::{
    AddDownloadRequest, ConnectionState, Control, Download, DownloadDetail, DownloadKind,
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
    file_limiter: Arc<Limiter>,
    external: Option<super::transfer::Sample>,
    requeue: bool,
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
        if let Some(sample) = self.active.as_ref().and_then(|a| a.external.as_ref()) {
            sample.apply(&mut d);
        }
        if let Some((live, meter)) = self.active.as_ref().and_then(|a| a.meter.as_ref()) {
            meter.apply(live, &mut d, live.active_count());
        }
        d
    }

    fn detail(&self) -> DownloadDetail {
        let mut download = self.view();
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
    last_minute: u64,
    window_open: bool,
    #[cfg(windows)]
    wake_timer: Option<platform::WakeTimer>,
    pub stopping: bool,
    pub exit: bool,
}

fn validate_file_rate(kind: DownloadKind, rate: Option<u64>) -> Result<(), String> {
    match rate {
        Some(0) => Err("Enter a positive file speed limit.".into()),
        Some(1..16_384) if kind == DownloadKind::Torrent => {
            Err("Set at least 16 KiB/s for a BitTorrent download.".into())
        }
        _ => Ok(()),
    }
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
                    Ok(false)
                        if settings.schedule.is_some()
                            && record.download.status == Status::Queued => {}
                    Ok(false) => {
                        record.download.status = Status::Paused;
                        record.download.retry_at = None;
                    }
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
            last_minute: 0,
            window_open: true,
            #[cfg(windows)]
            wake_timer: None,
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
        if (self.settings.schedule.is_some() && self.last_minute != super::model::now() / 60_000)
            || self.jobs.iter().any(|j| {
                j.record.download.status == Status::Queued
                    && j.record
                        .download
                        .retry_at
                        .is_some_and(|t| t <= super::model::now())
            })
        {
            self.schedule();
        }
        let mut updates = Vec::new();
        let mut global_down_bps = 0_u64;
        let mut global_up_bps = 0_u64;
        for job in &mut self.jobs {
            let Some(active) = &mut job.active else {
                continue;
            };
            let mut view = job.record.download.clone();
            if let Some((live, meter)) = &mut active.meter {
                meter.sample(live, elapsed);
                meter.apply(live, &mut view, live.active_count());
            } else if let Some(sample) = &active.external {
                sample.apply(&mut view);
                global_up_bps = global_up_bps.saturating_add(sample.upload_speed);
            } else {
                continue;
            }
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
            self.apply_limits();
        }
        if !self.listeners.is_empty() {
            self.send(EngineEvent::Progress {
                updates,
                global_down_bps,
                global_up_bps,
            });
        }
    }

    pub fn refresh_capture(
        &mut self,
        id: &str,
        request: AddDownloadRequest,
        cookies: Vec<super::DownloadCookie>,
    ) -> Result<Download, String> {
        if self.stopping {
            return Err("The download manager is closing.".into());
        }
        let index = self.index(id)?;
        let mut record = self.jobs[index].record.clone();
        if record.download.status != Status::NeedsRefresh {
            return Err("This download does not need a new URL.".into());
        }
        http::parse_url(&request.url)?;
        http::headers(request.headers.as_ref(), request.referrer.as_deref())?;
        record.protected_headers = store::seal_headers(request.headers.as_ref(), cookies)?;
        record.download.url = request.url;
        record.download.final_url = None;
        record.download.web_page = request.referrer;
        record.download.status = Status::Queued;
        record.download.error = None;
        record.download.http_status = None;
        record.download.retry_count = 0;
        record.download.retry_at = None;
        self.replace(index, record)?;
        Ok(self.jobs[index].view())
    }

    pub fn add(
        &mut self,
        request: AddDownloadRequest,
        cookies: Vec<super::DownloadCookie>,
    ) -> Result<Download, String> {
        if self.stopping {
            return Err("The download manager is closing.".into());
        }
        let kind = request.kind;
        if kind == DownloadKind::Media && request.expected_checksum.is_some() {
            return Err(
                "Verify the finished video after its audio and video tracks are combined.".into(),
            );
        }
        let url = if kind == DownloadKind::Torrent {
            if request.expected_checksum.is_some() {
                return Err("Torrent pieces use their own checksums.".into());
            }
            super::torrent::parse(&request.url, self.settings.allow_torrents)?
        } else {
            http::parse_url(&request.url)?
        };
        http::headers(request.headers.as_ref(), request.referrer.as_deref())?;
        // The UI can probe and then choose Start paused. Reuse only display
        // metadata from its most recent public probe. A transfer always
        // performs its own GET before trusting a validator or writing data.
        let preview = self.recent_probe.as_ref().map(|(_, p)| p).filter(|p| {
            kind == DownloadKind::Http
                && request.headers.is_none()
                && request.referrer.is_none()
                && p.url == request.url.trim()
        });
        let name = request.file_name.filter(|s| !s.trim().is_empty());
        let file_name = name
            .as_deref()
            .map(names::safe_name)
            .or_else(|| preview.map(|p| p.file_name.clone()))
            .unwrap_or_else(|| match kind {
                DownloadKind::Torrent if url.scheme() == "magnet" => url
                    .query_pairs()
                    .find(|(k, _)| k == "dn")
                    .map(|(_, v)| names::safe_name(&v))
                    .unwrap_or_else(|| "Magnet download".into()),
                DownloadKind::Media => "Video.mkv".into(),
                _ => names::filename(&url, None),
            });
        let auto_folder = request.save_dir.is_none();
        let category = names::category(&file_name, preview.and_then(|p| p.mime.as_deref()));
        let save_dir = request.save_dir.unwrap_or_else(|| {
            self.settings
                .category_dirs
                .get(&category)
                .unwrap_or(&self.settings.download_dir)
                .clone()
        });
        validate_file_rate(kind, request.speed_limit_bps)?;
        if !Path::new(&save_dir).is_absolute() {
            return Err("Choose an absolute download folder.".into());
        }
        let download = Download {
            kind,
            id: Uuid::new_v4().to_string(),
            url: request.url.trim().to_owned(),
            final_url: preview.map(|p| p.final_url.clone()),
            category,
            expected_checksum: request
                .expected_checksum
                .as_deref()
                .map(super::checksum::normalize)
                .transpose()?,
            speed_limit_bps: request.speed_limit_bps,
            server_checksum: None,
            fragments_done: 0,
            fragment_count: None,
            checksum: None,
            retry_count: 0,
            retry_at: None,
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
            uploaded_bytes: 0,
            upload_speed_bps: 0,
            seeding: false,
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
            auto_folder,
            torrent_files: Vec::new(),
            torrent_hash: None,
            media_height: self.settings.media_height,
            media_tracks: Vec::new(),
            preferred_name: name.map(|_| download.file_name.clone()),
            connections: request.connections.map(|n| n.clamp(1, 16)),
            file_id: None,
            pending_name: None,
            spans: Vec::new(),
            protected_headers: store::seal_headers(request.headers.as_ref(), cookies)?,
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

    pub fn completed_record(&self, id: &str) -> Result<Record, String> {
        let record = &self.jobs[self.index(id)?].record;
        if record.download.kind == DownloadKind::Torrent {
            return Err("Torrent pieces are verified individually.".into());
        }
        if record.download.status != Status::Completed {
            return Err("Wait for the download to finish.".into());
        }
        Ok(record.clone())
    }

    pub fn store_verification(
        &mut self,
        id: &str,
        expected: String,
        digest: String,
    ) -> Result<(), String> {
        let index = self.index(id)?;
        let mut record = self.completed_record(id)?;
        if !disk::owned(&record, &record.download.path()).map_err(|e| e.to_string())? {
            return Err("The file was replaced during verification.".into());
        }
        record.download.expected_checksum = Some(expected);
        record.download.checksum = Some(digest);
        self.replace(index, record)
    }

    pub fn file_limit(&mut self, id: &str, rate: Option<u64>) -> Result<(), String> {
        let index = self.index(id)?;
        let mut record = self.jobs[index].record.clone();
        validate_file_rate(record.download.kind, rate)?;
        record.download.speed_limit_bps = rate;
        self.replace(index, record)?;
        if let Some(active) = &self.jobs[index].active {
            active.file_limiter.set(rate.unwrap_or_default());
        }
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
        if self.settings.schedule != settings.schedule {
            self.last_minute = 0;
        }
        if self.settings.allow_torrents != settings.allow_torrents
            || self.settings.torrent_upload_bps != settings.torrent_upload_bps
            || self.settings.seed_torrents != settings.seed_torrents
        {
            for index in 0..self.jobs.len() {
                let job = &mut self.jobs[index];
                if job.record.download.kind != DownloadKind::Torrent {
                    continue;
                }
                if let Some(active) = &mut job.active {
                    // A session's upload switch is immutable. Stop it immediately
                    // and only restart jobs that were running before the change.
                    active.requeue = settings.allow_torrents && !active.cancel.is_cancelled();
                    active.cancel.cancel();
                } else if !settings.allow_torrents && job.record.download.status == Status::Queued {
                    let mut record = job.record.clone();
                    record.download.status = Status::Paused;
                    record.download.retry_at = None;
                    self.replace(index, record)?;
                }
            }
        }
        self.settings = settings.clone();
        self.send(EngineEvent::SettingsChanged {
            settings: settings.clone(),
        });
        Ok(settings)
    }

    pub fn pause(&mut self, id: Option<&str>) -> Result<PendingStop, String> {
        let mut waits = PendingStop::default();
        if let Some(id) = id {
            self.index(id)?;
        }
        for index in 0..self.jobs.len() {
            let job = &mut self.jobs[index];
            if id.is_some_and(|id| id != job.record.download.id) {
                continue;
            }
            let scheduled_exit = self.stopping && self.settings.schedule.is_some();
            if let Some(active) = &mut job.active {
                active.requeue = scheduled_exit;
                waits.workers.push(active.done.subscribe());
                active.cancel.cancel();
            } else if job.record.download.status == Status::Queued && !scheduled_exit {
                let mut record = job.record.clone();
                record.download.status = Status::Paused;
                record.download.retry_at = None;
                record.download.error = None;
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
            let job = &mut self.jobs[index];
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
            record.download.retry_count = 0;
            record.download.retry_at = None;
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
        let record = &self.jobs[index].record;
        if record.download.kind == DownloadKind::Media {
            super::media::discard_cache(record)
                .map_err(|e| format!("Could not clear media files: {e}"))?;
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
        if open && d.checksum_warning() {
            return Err(
                "Checksum mismatch. Check the publisher’s checksum in the File tab before opening."
                    .into(),
            );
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
        let minute = now() / 60_000;
        if minute != self.last_minute {
            self.last_minute = minute;
            self.window_open = self.settings.schedule.is_none_or(super::Schedule::open_now);
            #[cfg(windows)]
            {
                self.wake_timer = self
                    .settings
                    .schedule
                    .and_then(super::Schedule::next_wake)
                    .and_then(|when| {
                        platform::WakeTimer::new(when)
                            .map_err(|e| eprintln!("Cannot arm wake timer: {e}"))
                            .ok()
                    });
            }
            if !self.window_open && !self.stopping {
                for job in &mut self.jobs {
                    if let Some(active) = &mut job.active
                        && !active.cancel.is_cancelled()
                    {
                        active.requeue = true;
                        active.cancel.cancel();
                    }
                }
            }
        }
        let mut active = self
            .jobs
            .iter()
            .filter(|j| j.active.is_some() && !j.record.download.seeding)
            .count();
        while self.window_open && !self.stopping && active < self.settings.max_concurrent as usize {
            let Some((index, _)) = self
                .jobs
                .iter()
                .enumerate()
                .filter(|(_, j)| {
                    j.record.download.status == Status::Queued
                        && j.record.download.retry_at.is_none_or(|at| at <= now())
                })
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
        self.apply_limits();
        let awake = active != 0 && self.settings.prevent_sleep;
        if awake != self.keeping_awake {
            platform::keep_awake(awake);
            self.keeping_awake = awake;
        }
    }

    // The HTTP and media pools share one bucket. Peer traffic has its own
    // limiter inside librqbit, so reserve each torrent's share from that bucket.
    fn apply_limits(&self) {
        let active = self
            .jobs
            .iter()
            .filter(|j| j.active.is_some() && !j.record.download.seeding)
            .count() as u64;
        let cap = if active == 0 {
            0
        } else {
            self.capacity.limit(&self.settings)
        };
        let share = cap.checked_div(active).unwrap_or(0).max(1);
        let mut remaining = cap;
        for job in &self.jobs {
            if job.record.download.kind != DownloadKind::Torrent || job.record.download.seeding {
                continue;
            }
            if let Some(running) = &job.active {
                let local = job.record.download.speed_limit_bps.unwrap_or_default();
                let rate = match (cap, local) {
                    (0, _) => local,
                    (_, 0) => share,
                    _ => local.min(share),
                };
                running.file_limiter.set(rate);
                remaining = remaining.saturating_sub(rate);
            }
        }
        self.limiter
            .set(if cap == 0 { 0 } else { remaining.max(1) });
    }

    fn start(&mut self, index: usize) -> Result<(), String> {
        let control = self.control.upgrade().ok_or("The engine has closed.")?;
        let engine = Engine { control };
        let mut record = self.jobs[index].record.clone();
        let limit = record
            .connections
            .unwrap_or(self.settings.max_connections_per_download);
        let (headers, cookies) = record.session()?;
        let source = Source {
            cookies: Arc::new(cookies),
            url: if record.download.kind == DownloadKind::Torrent {
                super::torrent::parse(&record.download.url, self.settings.allow_torrents)?
            } else {
                http::parse_url(&record.download.url)?
            },
            headers: http::headers(Some(&headers), record.download.web_page.as_deref())?,
            hosts: self.hosts.clone(),
            ceiling: limit.max(self.settings.max_connections_per_download),
        };
        record.download.status = Status::Probing;
        record.download.retry_at = None;
        record.download.error = None;
        record.download.http_status = None;
        self.store.save(&record)?;
        let id = record.download.id.clone();
        let cancel = CancellationToken::new();
        let (done, _) = watch::channel(None);
        let file_limiter = Limiter::new();
        file_limiter.set(record.download.speed_limit_bps.unwrap_or_default());
        self.jobs[index] = Job {
            record: record.clone(),
            active: Some(Active {
                file_limiter: file_limiter.clone(),
                external: None,
                requeue: false,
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
            file_limiter,
            folders: self.settings.category_dirs.clone(),
            default_folder: self.settings.download_dir.clone(),
            #[cfg(feature = "torrents")]
            torrent_upload: self.settings.torrent_upload_bps,
            #[cfg(feature = "torrents")]
            seed_torrents: self.settings.seed_torrents,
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
        record.download.speed_limit_bps = job.record.download.speed_limit_bps;
        self.store.save(&record)?;
        job.record = record;
        active.external = None;
        active.meter = live.map(|live| {
            let meter = Meter::new(&live);
            (live, meter)
        });
        self.updated(index);
        Ok(())
    }

    pub fn sample(&mut self, id: &str, sample: super::transfer::Sample) -> Result<(), String> {
        let index = self.index(id)?;
        if let Some(active) = &mut self.jobs[index].active {
            active.external = Some(sample);
        }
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
        if job.record.download.kind == DownloadKind::Torrent
            && let Some(sample) = active.external
        {
            job.record.download.downloaded_bytes = sample.bytes;
            job.record.download.uploaded_bytes = sample.uploaded;
            job.record.download.total_bytes = sample.total;
        }
        if job.record.download.seeding {
            // Publication has succeeded. An optional seeding failure must not
            // turn an intact completed file into a failed download.
            job.record.download.seeding = false;
            job.record.download.upload_speed_bps = 0;
        }
        match result {
            Err(_) if job.record.download.status == Status::Completed => {}
            Ok(mut record) => {
                record.download.priority = job.record.download.priority;
                record.download.speed_limit_bps = job.record.download.speed_limit_bps;
                job.record = record;
            }
            Err(e) if matches!(e.kind, Kind::Cancelled) => {
                job.record.download.status = if active.requeue {
                    Status::Queued
                } else {
                    Status::Paused
                };
            }
            Err(e) => {
                let d = &mut job.record.download;
                let expired = matches!(e.code, Some(403 | 410))
                    && (active.resuming || d.downloaded_bytes != 0);
                let retry = match e.kind {
                    Kind::Retry(delay)
                        if !self.stopping
                            && !active.cancel.is_cancelled()
                            && d.retry_count < self.settings.max_retries =>
                    {
                        let base = (10_000_u64 << d.retry_count.min(5)).min(240_000);
                        let backoff = Duration::from_millis(base + rand::random_range(0..=1000));
                        Some(delay.unwrap_or_default().max(backoff))
                            .filter(|wait| *wait <= Duration::from_secs(600))
                    }
                    _ => None,
                };
                d.status = if let Some(wait) = retry {
                    d.retry_count += 1;
                    d.retry_at = Some(now() + wait.as_millis() as u64);
                    Status::Queued
                } else if expired {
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
