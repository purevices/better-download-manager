use super::{Failure, Record, blocking, playlist::Track};
use crate::{
    engine::{checksum::hex, disk},
    platform,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Cache {
    key: String,
    id: String,
    plan: String,
    digest: String,
    pub completed: usize,
    pub size: u64,
}

fn fingerprint(track: &Track) -> String {
    let mut hash = Sha256::new();
    for part in &track.fragments {
        hash.update(part.url.as_str().as_bytes());
        hash.update([0]);
        if let Some((a, b)) = part.range {
            hash.update([1]);
            hash.update(a.to_le_bytes());
            hash.update(b.to_le_bytes());
        } else {
            hash.update([0]);
        }
    }
    hex(&hash.finalize())
}

impl Cache {
    fn path(&self, dir: &Path) -> io::Result<PathBuf> {
        let key = uuid::Uuid::parse_str(&self.key).map_err(io::Error::other)?;
        Ok(dir.join(format!(".bdm-{key}.track")))
    }

    pub fn checked_path(&self, dir: &Path) -> io::Result<PathBuf> {
        let path = self.path(dir)?;
        let file = disk::open_identity(&path)?;
        if platform::file_id(&file)? != self.id || !file.metadata()?.is_file() {
            return Err(io::Error::other("A media track was replaced."));
        }
        Ok(path)
    }

    fn open(&mut self, dir: &Path) -> io::Result<fs::File> {
        let path = self.path(dir)?;
        let mut opts = fs::File::options();
        opts.read(true).write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::{
                FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
            };
            opts.share_mode(FILE_SHARE_READ)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        }
        if !self.id.is_empty() {
            match opts.open(&path) {
                Ok(file) if platform::file_id(&file)? == self.id && file.metadata()?.is_file() => {
                    return Ok(file);
                }
                Ok(_) => return Err(io::Error::other("A media track was replaced.")),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        let file = opts.create_new(true).open(&path)?;
        self.id = platform::file_id(&file)?;
        self.plan.clear();
        Ok(file)
    }

    pub fn new() -> Self {
        Self {
            key: uuid::Uuid::new_v4().to_string(),
            id: String::new(),
            plan: String::new(),
            digest: String::new(),
            completed: 0,
            size: 0,
        }
    }
}

// File identities are checked before cleanup, even for private scratch names.
pub(in crate::engine) fn discard_cache(record: &Record) -> io::Result<()> {
    for cache in &record.media_tracks {
        match cache.checked_path(Path::new(&record.download.save_dir)) {
            Ok(path) => fs::remove_file(path)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(super) struct Writer {
    file: File,
    hash: Sha256,
    buffer: Vec<u8>,
}

impl Writer {
    pub async fn resume(
        dir: PathBuf,
        cache: &mut Cache,
        track: &Track,
        stop: &CancellationToken,
    ) -> Result<Self, Failure> {
        let plan = fingerprint(track);
        let mut saved = cache.clone();
        let (file, saved) = blocking(move || Ok((saved.open(&dir)?, saved))).await?;
        *cache = saved;
        let mut file = File::from_std(file);
        let mut hash = Sha256::new();
        let mut buffer = vec![0u8; 512 * 1024];
        if cache.plan == plan
            && cache.completed <= track.fragments.len()
            && file.metadata().await?.len() >= cache.size
        {
            let mut left = cache.size;
            while left > 0 {
                if stop.is_cancelled() {
                    return Err(Failure::cancelled());
                }
                let n = buffer.len().min(left as usize);
                file.read_exact(&mut buffer[..n]).await?;
                hash.update(&buffer[..n]);
                left -= n as u64;
            }
        }
        if cache.plan != plan
            || cache.completed > track.fragments.len()
            || file.stream_position().await? != cache.size
            || hex(&hash.clone().finalize()) != cache.digest
        {
            hash = Sha256::new();
            cache.plan = plan;
            cache.completed = 0;
            cache.size = 0;
            cache.digest = hex(&hash.clone().finalize());
            file.rewind().await?;
        }
        // A crash can leave the next, uncommitted fragment in the cache.
        file.set_len(cache.size).await?;
        Ok(Self { file, hash, buffer })
    }

    pub async fn append(
        &mut self,
        cache: &mut Cache,
        mut input: File,
        stop: &CancellationToken,
    ) -> Result<(), Failure> {
        let mut written = 0;
        loop {
            if stop.is_cancelled() {
                return Err(Failure::cancelled());
            }
            let n = input.read(&mut self.buffer).await?;
            if n == 0 {
                break;
            }
            self.file.write_all(&self.buffer[..n]).await?;
            self.hash.update(&self.buffer[..n]);
            written += n as u64;
        }
        self.file.flush().await?;
        cache.size += written;
        cache.completed += 1;
        cache.digest = hex(&self.hash.clone().finalize());
        Ok(())
    }

    pub async fn sync(&mut self) -> io::Result<()> {
        self.file.sync_data().await
    }
}
