use super::{
    DownloadStatus, Engine, disk,
    http::{self, Failure, Kind, Probe, Source},
    limiter::Limiter,
    live::{self, Live},
    model::now,
    names,
    store::Record,
    workers::Pool,
};
use std::{fs, io, sync::Arc, time::Duration};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub(super) struct Transfer {
    pub engine: Engine,
    pub record: Record,
    pub source: Source,
    pub limit: u32,
    pub limiter: Arc<Limiter>,
    pub file_limiter: Arc<Limiter>,
    pub folders: std::collections::BTreeMap<super::Category, String>,
    pub default_folder: String,
    pub stop: CancellationToken,
    #[cfg(feature = "torrents")]
    pub torrent_upload: Option<u32>,
    #[cfg(feature = "torrents")]
    pub seed_torrents: bool,
}

#[derive(Default)]
pub(super) struct Sample {
    pub bytes: u64,
    pub total: Option<u64>,
    pub speed: u64,
    pub upload_speed: u64,
    pub uploaded: u64,
    pub connections: u32,
}

impl Sample {
    pub fn apply(&self, d: &mut super::Download) {
        d.total_bytes = self.total;
        d.downloaded_bytes = self.bytes;
        d.speed_bps = self.speed;
        d.upload_speed_bps = self.upload_speed;
        d.uploaded_bytes = self.uploaded;
        d.connections = self.connections;
        d.eta_secs = self
            .total
            .and_then(|total| total.saturating_sub(self.bytes).checked_div(self.speed));
    }
}

pub(super) async fn blocking<T: Send + 'static>(
    job: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T, Failure> {
    tokio::task::spawn_blocking(job)
        .await
        .map_err(|e| Failure::fatal(format!("File task stopped: {e}")))?
        .map_err(Into::into)
}

// A crash may occur after the atomic rename but before storing Completed.
// The pending name AND the file identity must agree before adopting it.
pub(super) fn recover_rename(record: &mut Record) -> io::Result<bool> {
    let Some(name) = record.pending_name.clone() else {
        return Ok(false);
    };
    let path = disk::final_path(record);
    if !disk::owned(record, &path)? {
        return Ok(false);
    }
    if record.download.kind == super::DownloadKind::Torrent {
        super::torrent::check_files(record, &path, true)?;
    } else if !record.complete_layout(fs::metadata(&path)?.len()) {
        return Err(io::Error::other("The renamed file has an unexpected size."));
    }
    disk::mark(record)?;
    record.download.file_name = name;
    record.download.status = DownloadStatus::Completed;
    record.download.error = None;
    record.download.completed_at = Some(now());
    record.pending_name = None;
    Ok(true)
}

impl Transfer {
    pub(super) async fn sample(&self, sample: Sample) -> Result<(), Failure> {
        let id = self.record.download.id.clone();
        self.engine
            .call(move |manager| manager.sample(&id, sample))
            .await?;
        Ok(())
    }

    pub(super) async fn publish(&self, live: Option<Arc<Live>>) -> Result<(), Failure> {
        let record = self.record.clone();
        self.engine
            .call(move |manager| manager.stage(record, live))
            .await?;
        Ok(())
    }

    pub async fn execute(mut self) -> Result<Record, Failure> {
        if self.record.pending_name.is_some() {
            let mut record = self.record.clone();
            let (done, record) =
                blocking(move || Ok((recover_rename(&mut record)?, record))).await?;
            if done {
                return Ok(record);
            }
        }

        match self.record.download.kind {
            super::DownloadKind::Torrent => return super::torrent::run(self).await,
            super::DownloadKind::Media => return super::media::run(self).await,
            super::DownloadKind::Http => {}
        }
        let mut single = false;
        let mut retries = 0;
        loop {
            let client = http::client()?;
            let probe = tokio::select! {
                _ = self.stop.cancelled() => return Err(Failure::cancelled()),
                result = self.source.probe(&client, single) => result,
            };
            let probe = match probe {
                Ok(p) => p,
                Err(e) if matches!(e.kind, Kind::Unsatisfied(_)) && !single => {
                    if let Kind::Unsatisfied(Some(n)) = e.kind
                        && self.has_complete_file(n).await?
                    {
                        return self.finalize().await;
                    }
                    single = true;
                    continue;
                }
                Err(e) => return Err(e),
            };
            let ranged = probe.result.resumable;
            match self.download(probe, client).await {
                Ok(()) => return self.finalize().await,
                Err(e) if ranged && matches!(e.kind, Kind::RangeIgnored | Kind::Unsatisfied(_)) => {
                    if let Kind::Unsatisfied(Some(n)) = e.kind
                        && self.has_complete_file(n).await?
                    {
                        return self.finalize().await;
                    }
                    // The old range workers have exited and the writer has
                    // drained. Restart with a clean, unconditional full GET.
                    single = true;
                }
                Err(e) if !ranged && retries + 1 < http::TRIES => {
                    let Some(delay) = e.delay(retries) else {
                        return Err(e);
                    };
                    retries += 1;
                    single = true;
                    tokio::select! {
                        _ = self.stop.cancelled() => return Err(Failure::cancelled()),
                        _ = tokio::time::sleep(delay) => {}
                    }
                }
                Err(e) => return Err(e),
            }
        }
    }

    async fn has_complete_file(&self, size: u64) -> Result<bool, Failure> {
        // Preallocation alone makes the apparent length equal to the total.
        // It is never sufficient evidence for accepting a 416 as completion.
        if !self.record.complete_layout(size) {
            return Ok(false);
        }
        let record = self.record.clone();
        blocking(move || {
            let path = record.download.part();
            Ok(disk::owned(&record, &path)? && fs::metadata(path)?.len() == size)
        })
        .await
    }

    async fn download(&mut self, probe: Probe, client: reqwest::Client) -> Result<(), Failure> {
        let Probe {
            result,
            server_checksum,
            validators,
            status,
            stream,
        } = probe;
        let total = result.total_bytes;
        let reuse = result.resumable
            && total == self.record.download.total_bytes
            && self.record.validators.matches(&validators)
            && total.is_some_and(|n| live::valid_layout(&self.record.spans, n));
        let mut record = self.record.clone();
        let name = record.preferred_name.clone().unwrap_or(result.file_name);
        record.pending_name = None;
        record.download.checksum = None;
        record.download.server_checksum = server_checksum.or_else(|| {
            reuse
                .then(|| self.record.download.server_checksum.clone())
                .flatten()
        });
        if record.auto_folder && record.file_id.is_none() {
            let category = names::category(&name, result.mime.as_deref());
            record.download.save_dir = self
                .folders
                .get(&category)
                .unwrap_or(&self.default_folder)
                .clone();
        }
        let prepared = blocking(move || disk::reserve(record, &name, reuse)).await?;
        let mut record = prepared.record;
        // Without a validator the bytes of separate responses cannot safely
        // be combined. Still report range support, but use a single request.
        let slots = if result.resumable && validators.if_range().is_some() {
            self.limit
        } else {
            1
        };
        // Start with two independent requests and measure before expanding.
        // The probe itself also consumes a request on rate-limited servers.
        let initial = slots.min(2);
        if !prepared.reuse {
            record.set_progress(live::initial_layout(total, initial));
        }
        record.validators = validators;
        let d = &mut record.download;
        d.category = names::category(&d.file_name, result.mime.as_deref());
        d.final_url = Some(result.final_url);
        d.resumable = result.resumable;
        d.http_status = Some(status);
        d.total_bytes = total;
        d.status = DownloadStatus::Downloading;

        let id = d.id.clone();
        let live = Live::new(
            &record.spans,
            slots,
            self.source.url.host_str().unwrap_or_default(),
        );
        self.record = record;
        // Invalidate previous progress in SQLite BEFORE truncating changed
        // content. Otherwise a crash during allocation could revive old spans.
        self.publish(Some(live.clone())).await?;
        let file = if prepared.reuse {
            prepared.file
        } else {
            blocking(move || disk::allocate(prepared.file, total)).await?
        };
        let (tx, rx) = mpsc::channel(48);
        let engine = self.engine.clone();
        let writer_live = live.clone();
        let writer_id = id.clone();
        let writer = tokio::task::spawn_blocking(move || {
            disk::write_file(engine, writer_id, file, writer_live, rx)
        });

        let pool = Arc::new(Pool {
            source: self.source.clone(),
            live,
            total,
            validators: self.record.validators.clone(),
            limiter: self.limiter.clone(),
            file_limiter: self.file_limiter.clone(),
            writer: tx.clone(),
            epoch: std::time::Instant::now(),
            split_resume_ms: 0.into(),
        });
        let transfer = {
            let network = pool.transfer(stream, client, initial as usize);
            tokio::pin!(network);
            let mut beat = tokio::time::interval_at(
                tokio::time::Instant::now() + Duration::from_secs(2),
                Duration::from_secs(2),
            );
            beat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    biased;
                    _ = self.stop.cancelled() => break Err(Failure::cancelled()),
                    _ = tx.closed() => break Err(Failure::fatal("The file writer stopped.")),
                    result = &mut network => break result,
                    _ = beat.tick() => { let _ = tx.try_send(disk::Message::Flush); }
                }
            }
        };
        // Dropping the network future aborts its JoinSet. Awaiting the writer
        // also waits for all senders to disappear and every queued byte to sync.
        drop(tx);
        let written = writer
            .await
            .map_err(|e| Failure::fatal(format!("File writer stopped: {e}")))??;
        self.record.set_progress(written.spans.clone());
        self.engine
            .call(move |manager| manager.checkpoint(&id, written.spans))
            .await?;
        transfer?;
        if total.is_none() {
            self.record.download.total_bytes = Some(written.length);
            if written.length == 0 {
                self.record.spans.clear();
            }
        }
        if !self.record.complete_layout(written.length) {
            return Err(Failure::fatal(
                "The downloaded ranges do not cover the complete file.",
            ));
        }
        Ok(())
    }

    pub(super) async fn finalize(mut self) -> Result<Record, Failure> {
        self.record.download.status = DownloadStatus::Verifying;
        let d = &self.record.download;
        if let Some(expected) = d
            .expected_checksum
            .clone()
            .or_else(|| d.server_checksum.clone())
        {
            self.publish(None).await?;
            let record = self.record.clone();
            let stop = self.stop.clone();
            let size = expected.len();
            let digest = tokio::task::spawn_blocking(move || {
                super::checksum::digest(&record, false, size, &stop)
            })
            .await
            .map_err(|e| Failure::fatal(format!("Checksum task stopped: {e}")))??;
            self.record.download.checksum = Some(digest.clone());
            if digest != expected && self.record.download.expected_checksum.is_some() {
                // Ensure Retry fetches clean bytes even if the ETag is unchanged.
                self.record.validators = Default::default();
                self.record.set_progress(Vec::new());
                self.publish(None).await?;
                return Err(Failure::fatal(
                    "Checksum mismatch. The file was not published. Retry to download it again.",
                ));
            }
            if self.stop.is_cancelled() {
                return Err(Failure::cancelled());
            }
        }
        let mut name = self.record.download.file_name.clone();
        let mut suffix = 0;
        loop {
            self.record.pending_name = Some(name.clone());
            self.publish(None).await?;
            let record = self.record.clone();
            let rename = tokio::task::spawn_blocking(move || disk::rename(&record))
                .await
                .map_err(|e| Failure::fatal(format!("Rename task stopped: {e}")))?;
            match rename {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    let record = self.record.clone();
                    (name, suffix) = blocking(move || disk::alternate(&record, suffix + 1)).await?;
                    continue;
                }
                Err(e) => return Err(e.into()),
                Ok(()) => {}
            }
            let record = self.record.clone();
            blocking(move || disk::mark(&record)).await?;
            self.record.download.file_name = name;
            self.record.download.status = DownloadStatus::Completed;
            self.record.download.completed_at = Some(now());
            self.record.pending_name = None;
            return Ok(self.record);
        }
    }
}
