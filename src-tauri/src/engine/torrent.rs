//! Optional peer transfers. A job owns one new folder. Never adopt a folder
//! on name alone or recursively delete a directory supplied by a torrent.
use super::{
    disk,
    http::{self, Failure},
    store::Record,
    transfer::Transfer,
};
use crate::platform;
#[cfg(feature = "torrents")]
mod storage;
use std::{fs, io, path::Path};

pub(super) fn parse(input: &str, enabled: bool) -> Result<reqwest::Url, String> {
    if !enabled || !cfg!(feature = "torrents") {
        return Err("Enable BitTorrent in Transfers before adding a torrent.".into());
    }
    let url = reqwest::Url::parse(input.trim()).map_err(|_| "Invalid torrent link.")?;
    match url.scheme() {
        "magnet" => {
            // A magnet can request only a subset of files. The current storage
            // plan reserves a complete job, so never silently fetch more.
            if url
                .query_pairs()
                .any(|(name, _)| name.eq_ignore_ascii_case("so"))
            {
                return Err(
                    "Selective magnet links are unsupported. Choose a whole torrent.".into(),
                );
            }
            #[cfg(feature = "torrents")]
            if librqbit::Magnet::parse(url.as_str())
                .ok()
                .and_then(|m| m.as_id20())
                .is_none()
            {
                return Err("Choose a magnet link with a BitTorrent v1 info hash.".into());
            }
            Ok(url)
        }
        "file"
            if url.host_str().is_none()
                && url.to_file_path().is_ok_and(|p| {
                    p.is_absolute()
                        && p.extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("torrent"))
                        && !p.to_string_lossy().starts_with(r"\\")
                }) =>
        {
            Ok(url)
        }
        _ => http::parse_url(input),
    }
}

fn check_path(root: &Path, relative: &Path) -> io::Result<()> {
    let mut current = root.to_owned();
    for component in relative.components() {
        let std::path::Component::Normal(name) = component else {
            return Err(io::Error::other("Unsafe path in torrent."));
        };
        current.push(name);
        let metadata = fs::symlink_metadata(&current)?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(io::Error::other("A torrent path is a reparse point."));
            }
        }
        if metadata.is_symlink() {
            return Err(io::Error::other("A torrent path is a symbolic link."));
        }
    }
    Ok(())
}

pub(super) fn check_files(record: &Record, root: &Path, complete: bool) -> io::Result<()> {
    if !disk::owned(record, root)? || record.torrent_files.is_empty() {
        return Err(io::Error::other(
            "The torrent directory was removed or replaced.",
        ));
    }
    for item in &record.torrent_files {
        check_path(root, &item.path)?;
        let file = disk::open_identity(&root.join(&item.path))?;
        if platform::file_id(&file)? != item.id || (complete && file.metadata()?.len() != item.len)
        {
            return Err(io::Error::other(
                "A torrent file was removed, replaced or resized.",
            ));
        }
    }
    Ok(())
}

pub(super) fn remove_files(record: &Record, root: &Path) -> io::Result<()> {
    check_files(record, root, false)?;
    let mut dirs = std::collections::BTreeSet::new();
    for item in &record.torrent_files {
        fs::remove_file(root.join(&item.path))?;
        for dir in item
            .path
            .ancestors()
            .skip(1)
            .filter(|d| !d.as_os_str().is_empty())
        {
            dirs.insert(root.join(dir));
        }
    }
    for dir in dirs
        .iter()
        .rev()
        .chain(std::iter::once(&root.to_path_buf()))
    {
        if let Err(e) = fs::remove_dir(dir)
            && e.kind() != io::ErrorKind::DirectoryNotEmpty
        {
            return Err(e);
        }
    }
    Ok(())
}

#[cfg(not(feature = "torrents"))]
pub(super) async fn run(_: Transfer) -> Result<Record, Failure> {
    Err(Failure::fatal("This build does not include BitTorrent."))
}

#[cfg(feature = "torrents")]
pub(super) use enabled::run;

#[cfg(feature = "torrents")]
mod enabled {
    use super::*;
    use crate::engine::{
        DownloadStatus, names,
        transfer::{Sample, blocking},
    };
    use librqbit::{
        AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, ListOnlyResponse,
        Session, SessionOptions, limits::LimitsConfig,
    };
    use std::{num::NonZeroU32, time::Duration};

    const MAX_METADATA: usize = 16 * 1024 * 1024;

    async fn input(transfer: &Transfer) -> Result<AddTorrent<'static>, Failure> {
        let url = &transfer.source.url;
        let data = match url.scheme() {
            "magnet" => return Ok(AddTorrent::from_url(url.to_string())),
            "file" => {
                let path = url
                    .to_file_path()
                    .map_err(|_| Failure::fatal("Invalid torrent file path."))?;
                let file = tokio::fs::File::open(path).await?;
                if !file.metadata().await?.is_file() {
                    return Err(Failure::fatal("Choose a regular torrent file."));
                }
                use tokio::io::AsyncReadExt;
                let mut bytes = Vec::new();
                file.take((MAX_METADATA + 1) as u64)
                    .read_to_end(&mut bytes)
                    .await?;
                bytes
            }
            _ => {
                let mut reply = transfer.source.get(&http::client()?, None, None).await?;
                let mut bytes = Vec::new();
                while let Some(chunk) = reply.response.chunk().await? {
                    if bytes.len() + chunk.len() > MAX_METADATA {
                        return Err(Failure::fatal("Torrent metadata exceeds 16 MiB."));
                    }
                    bytes.extend_from_slice(&chunk);
                }
                bytes
            }
        };
        if data.len() > MAX_METADATA {
            return Err(Failure::fatal("Torrent metadata exceeds 16 MiB."));
        }
        Ok(AddTorrent::from_bytes(data))
    }

    fn reserve(mut record: Record, metadata: &ListOnlyResponse) -> io::Result<Record> {
        let hash = metadata.info_hash.as_string();
        if let Some(saved) = &record.torrent_hash {
            if *saved != hash {
                return Err(io::Error::other("The torrent has changed."));
            }
            check_files(&record, &record.download.part(), false)?;
            return Ok(record);
        }
        let mut files = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for item in metadata.info.iter_file_details() {
            if item.attrs().padding {
                continue;
            }
            if item.attrs().symlink
                || item.symlink_path.is_some()
                || item
                    .filename
                    .iter_components()
                    .any(|name| name.is_empty() || name != names::safe_name(&name))
            {
                return Err(io::Error::other(
                    "The torrent contains an unsafe file name or link.",
                ));
            }
            let path = item.filename.to_pathbuf();
            if files.len() >= 25_000
                || path.components().count() > 64
                || !seen.insert(path.to_string_lossy().to_lowercase())
            {
                return Err(io::Error::other(
                    "The torrent contains duplicate paths or too many files.",
                ));
            }
            files.push((path, item.len));
        }
        if files.is_empty() {
            return Err(io::Error::other("The torrent has no files."));
        }
        let dir = Path::new(&record.download.save_dir);
        fs::create_dir_all(dir)?;
        let suggested = record
            .preferred_name
            .clone()
            .unwrap_or_else(|| names::safe_name(&metadata.info.name_or_else(|| "Torrent")));
        let root = (0..=10_000)
            .find_map(|n| {
                let name = names::numbered(&suggested, n);
                if dir.join(&name).exists() {
                    return None;
                }
                let root = dir.join(format!("{name}.part"));
                match fs::create_dir(&root) {
                    Ok(()) => Some(Ok((root, name))),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => None,
                    Err(e) => Some(Err(e)),
                }
            })
            .ok_or_else(|| io::Error::other("No available torrent directory."))??;
        record.file_id = Some(platform::file_id(&disk::open_identity(&root.0)?)?);
        record.download.file_name = root.1;
        record.preferred_name = Some(suggested);
        record.torrent_hash = Some(hash);
        // Pre-create every file exclusively before giving librqbit permission
        // to reopen it for piece checking. Resume checks these identities too.
        for (relative, len) in files {
            let path = root.0.join(&relative);
            if let Some(parent) = relative.parent() {
                fs::create_dir_all(root.0.join(parent))?;
                check_path(&root.0, parent)?;
            }
            let file = fs::File::create_new(path)?;
            let id = platform::file_id(&file)?;
            record
                .torrent_files
                .push(crate::engine::store::TorrentFile {
                    path: relative,
                    len,
                    id,
                });
        }
        Ok(record)
    }

    fn rate(transfer: &Transfer) -> Option<NonZeroU32> {
        let n = transfer.file_limiter.rate();
        // A peer request consumes a full 16 KiB block from governor's bucket.
        (n > 0).then(|| NonZeroU32::new(n.clamp(16_384, u32::MAX as u64) as u32).unwrap())
    }

    #[cfg(windows)]
    fn unmetered() -> bool {
        use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};
        let Ok(cost) =
            NetworkInformation::GetInternetConnectionProfile().and_then(|p| p.GetConnectionCost())
        else {
            return false;
        };
        cost.NetworkCostType()
            .is_ok_and(|t| t == NetworkCostType::Unrestricted)
            && !cost.Roaming().unwrap_or(true)
            && !cost.ApproachingDataLimit().unwrap_or(true)
            && !cost.OverDataLimit().unwrap_or(true)
    }
    #[cfg(not(windows))]
    fn unmetered() -> bool {
        false
    }

    const SEED_DURATION: Duration = Duration::from_secs(30 * 60);

    fn may_share(uploaded: u64, total: u64, elapsed: Duration, unrestricted: bool) -> bool {
        unrestricted && uploaded < total && elapsed < SEED_DURATION
    }

    async fn metadata(
        transfer: &Transfer,
        session: &std::sync::Arc<Session>,
    ) -> Result<Box<ListOnlyResponse>, Failure> {
        let source = input(transfer).await?;
        let response = tokio::time::timeout(
            Duration::from_secs(120),
            session.add_torrent(
                source,
                Some(AddTorrentOptions {
                    list_only: true,
                    ..Default::default()
                }),
            ),
        )
        .await
        .map_err(|_| Failure::transient("Timed out resolving torrent metadata."))?
        .map_err(|_| Failure::fatal("Unable to read or resolve torrent metadata."))?;
        let AddTorrentResponse::ListOnly(metadata) = response else {
            return Err(Failure::fatal("Unexpected torrent metadata response."));
        };
        if metadata.torrent_bytes.len() > MAX_METADATA {
            return Err(Failure::fatal("Torrent metadata exceeds 16 MiB."));
        }
        Ok(Box::new(metadata))
    }

    fn factory(record: &Record, readonly: bool) -> librqbit::storage::BoxStorageFactory {
        use librqbit::storage::StorageFactoryExt;
        storage::Factory {
            root: if readonly {
                record.download.path()
            } else {
                record.download.part()
            },
            readonly,
            record: std::sync::Arc::new(record.clone()),
        }
        .boxed()
    }

    async fn receive(
        transfer: &mut Transfer,
        session: &std::sync::Arc<Session>,
        sharing: bool,
    ) -> Result<Option<bytes::Bytes>, Failure> {
        let metadata = tokio::select! {
            _=transfer.stop.cancelled()=>return Err(Failure::cancelled()),
            result=metadata(transfer,session)=>result?,
        };
        let record = transfer.record.clone();
        // Always finish reservation and record the owned paths before honoring
        // cancellation, even on a long-running multi-file reservation.
        let (mut record, metadata) =
            blocking(move || Ok((reserve(record, &metadata)?, metadata))).await?;
        record.download.status = DownloadStatus::Downloading;
        record.download.resumable = true;
        record.download.total_bytes = Some(metadata.info.iter_file_lengths().sum());
        let output_folder = record.download.part().display().to_string();
        transfer.record = record;
        transfer.publish(None).await?;
        if transfer.stop.is_cancelled() {
            return Err(Failure::cancelled());
        }
        let data = metadata.torrent_bytes;
        let handle = session
            .add_torrent(
                AddTorrent::from_bytes(data.clone()),
                Some(AddTorrentOptions {
                    overwrite: true,
                    storage_factory: Some(factory(&transfer.record, false)),
                    output_folder: Some(output_folder),
                    initial_peers: Some(metadata.seen_peers),
                    ..Default::default()
                }),
            )
            .await
            .map_err(|_| Failure::fatal("Could not start the torrent."))?
            .into_handle()
            .ok_or_else(|| Failure::fatal("Torrent did not start."))?;
        let mut last_limit = rate(transfer);
        let mut tick = tokio::time::interval(Duration::from_millis(350));
        let initial_upload = transfer.record.download.uploaded_bytes;
        let mut last_cost = std::time::Instant::now();
        let mut last_progress = (0, std::time::Instant::now());
        loop {
            tokio::select! {
                _=transfer.stop.cancelled()=>return Err(Failure::cancelled()),
                _=tick.tick()=>{}
            }
            let limit = rate(transfer);
            if limit != last_limit {
                session.ratelimits.set_download_bps(limit);
                last_limit = limit;
            }
            let stats = handle.stats();
            if stats.error.is_some() {
                return Err(Failure::fatal(
                    "Torrent failed. Check the source and available disk space.",
                ));
            }
            let live = stats.live.as_ref();
            let uploaded = initial_upload.saturating_add(stats.uploaded_bytes);
            transfer.record.download.uploaded_bytes = uploaded;
            transfer
                .sample(Sample {
                    bytes: stats.progress_bytes,
                    total: Some(stats.total_bytes),
                    speed: live.map_or(0, |s| s.download_speed.as_bytes()),
                    uploaded,
                    upload_speed: live.map_or(0, |s| s.upload_speed.as_bytes()),
                    connections: live.map_or(0, |s| s.snapshot.peer_stats.live),
                })
                .await?;
            if stats.finished && stats.progress_bytes == stats.total_bytes {
                transfer.record.download.downloaded_bytes = stats.total_bytes;
                transfer.record.download.total_bytes = Some(stats.total_bytes);
                return Ok(Some(data));
            }
            if last_progress.0 != stats.progress_bytes {
                last_progress = (stats.progress_bytes, std::time::Instant::now());
            }
            if last_progress.1.elapsed() >= Duration::from_secs(300) {
                return Err(Failure::transient(
                    "No torrent pieces arrived for five minutes. Check for available peers.",
                ));
            }
            if sharing && stats.total_bytes > 0 && uploaded >= stats.total_bytes {
                return Ok(None);
            }
            if sharing && last_cost.elapsed() >= Duration::from_secs(3) {
                if !unmetered() {
                    return Ok(None);
                }
                last_cost = std::time::Instant::now();
            }
        }
    }

    async fn seed(
        engine: &crate::engine::Engine,
        stop: &tokio_util::sync::CancellationToken,
        record: &mut Record,
        data: bytes::Bytes,
        cap: NonZeroU32,
        magnet: bool,
    ) -> Result<(), Failure> {
        let total = record.download.downloaded_bytes;
        let initial = record.download.uploaded_bytes;
        if stop.is_cancelled() || !may_share(initial, total, Duration::ZERO, unmetered()) {
            return Ok(());
        }
        record.download.seeding = true;
        let saved = record.clone();
        engine
            .call(move |manager| manager.stage(saved, None))
            .await?;
        let session = Session::new_with_opts(
            record.download.path(),
            SessionOptions {
                dht: magnet.then(|| DhtSessionConfig {
                    persistence: None,
                    ..Default::default()
                }),
                disable_local_service_discovery: true,
                peer_limit: Some(16),
                ratelimits: LimitsConfig {
                    upload_bps: Some(cap),
                    download_bps: None,
                },
                ..Default::default()
            },
        )
        .await
        .map_err(|_| Failure::fatal("Could not start sharing."))?;
        let started = std::time::Instant::now();
        let result = async {
            let handle = session
                .add_torrent(
                    AddTorrent::from_bytes(data),
                    Some(AddTorrentOptions {
                        output_folder: Some(record.download.path().display().to_string()),
                        storage_factory: Some(factory(record, true)),
                        overwrite: true,
                        ..Default::default()
                    }),
                )
                .await
                .map_err(|_| Failure::fatal("Unable to share this torrent."))?
                .into_handle()
                .ok_or_else(|| Failure::fatal("Unable to start sharing."))?;
            let mut timer = tokio::time::interval(Duration::from_secs(1));
            loop {
                timer.tick().await;
                let stats = handle.stats();
                let uploaded = initial.saturating_add(stats.uploaded_bytes);
                record.download.uploaded_bytes = uploaded;
                if stats.error.is_some()
                    || !may_share(uploaded, total, started.elapsed(), unmetered())
                {
                    break;
                }
                let live = stats.live.as_ref();
                let sample = Sample {
                    bytes: total,
                    total: Some(total),
                    speed: 0,
                    uploaded,
                    upload_speed: live.map_or(0, |s| s.upload_speed.as_bytes()),
                    connections: live.map_or(0, |s| s.snapshot.peer_stats.live),
                };
                let id = record.download.id.clone();
                engine
                    .call(move |manager| manager.sample(&id, sample))
                    .await?;
            }
            Ok::<_, Failure>(())
        };
        let result = tokio::select! {
            _=stop.cancelled()=>Ok(()),
            result=result=>result,
        };
        session.stop().await;
        result
    }

    pub(in crate::engine) async fn run(mut transfer: Transfer) -> Result<Record, Failure> {
        let magnet = transfer.source.url.scheme() == "magnet";
        let mut upload = transfer
            .torrent_upload
            .and_then(NonZeroU32::new)
            .filter(|_| unmetered());
        let data = loop {
            let output = transfer.record.download.save_dir.clone();
            let session = Session::new_with_opts(
                output.into(),
                SessionOptions {
                    dht: magnet.then(|| DhtSessionConfig {
                        persistence: None,
                        ..Default::default()
                    }),
                    disable_local_service_discovery: true,
                    disable_upload: upload.is_none(),
                    ratelimits: LimitsConfig {
                        download_bps: rate(&transfer),
                        upload_bps: upload,
                    },
                    peer_limit: Some(48),
                    ..Default::default()
                },
            )
            .await
            .map_err(|_| Failure::fatal("Could not initialize BitTorrent."))?;
            let result = receive(&mut transfer, &session, upload.is_some()).await;
            session.stop().await;
            drop(session);
            if let Some(data) = result? {
                break data;
            }
            // Switching a session to download-only requires a fresh handle.
            upload = None;
        };
        transfer.record.download.status = DownloadStatus::Verifying;
        transfer.publish(None).await?;
        let record = transfer.record.clone();
        blocking(move || {
            let root = record.download.part();
            check_files(&record, &root, true)?;
            for item in &record.torrent_files {
                let path = root.join(&item.path);
                fs::File::options().write(true).open(&path)?.sync_all()?;
                platform::mark_web(&path, "magnet:", None)?;
            }
            Ok(())
        })
        .await?;
        let engine = transfer.engine.clone();
        let stop = transfer.stop.clone();
        let allow_seed = transfer.seed_torrents;
        let mut record = transfer.finalize().await?;
        if allow_seed && let Some(cap) = upload {
            if seed(&engine, &stop, &mut record, data, cap, magnet)
                .await
                .is_err()
            {
                record.download.error = Some("Download finished. Sharing could not start.".into());
            }
            record.download.seeding = false;
        }
        Ok(record)
    }

    #[test]
    fn share_guard_stops_at_ratio_cost_or_deadline() {
        assert!(may_share(99, 100, Duration::from_secs(1799), true));
        assert!(!may_share(100, 100, Duration::ZERO, true));
        assert!(!may_share(0, 100, SEED_DURATION, true));
        assert!(!may_share(0, 100, Duration::ZERO, false));
    }
}
