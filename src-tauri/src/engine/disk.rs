use super::{
    Engine,
    http::Failure,
    live::{Live, MIB, Piece, Span},
    names,
    store::Record,
};
use crate::platform;
use bytes::Bytes;
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind},
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering::Relaxed},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

pub(super) struct Prepared {
    pub record: Record,
    pub file: File,
    pub reuse: bool,
}

pub(super) fn open_identity(path: &Path) -> io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        };
        options.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
    }
    options.open(path)
}

pub(super) fn owned(record: &Record, path: &Path) -> io::Result<bool> {
    let Some(expected) = &record.file_id else {
        return Ok(false);
    };
    match open_identity(path) {
        Ok(file) => Ok(platform::file_id(&file)? == *expected),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub(super) fn reserve(
    mut record: Record,
    suggested: &str,
    can_resume: bool,
) -> io::Result<Prepared> {
    let dir = PathBuf::from(&record.download.save_dir);
    fs::create_dir_all(&dir)?;
    let mut options = OpenOptions::new();
    options.read(true).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        options.share_mode(FILE_SHARE_READ);
    }
    if record.file_id.is_some() {
        let path = record.download.part();
        if owned(&record, &path)? {
            let file = options.open(&path)?;
            if Some(platform::file_id(&file)?) != record.file_id {
                return Err(io::Error::other("The partial file changed during resume."));
            }
            let reuse = can_resume && Some(file.metadata()?.len()) == record.download.total_bytes;
            return Ok(Prepared {
                record,
                file,
                reuse,
            });
        }
    }
    record.preferred_name = Some(suggested.to_owned());
    // create_new arbitrates simultaneous downloads with identical names.
    for n in 0..=100_000 {
        let name = names::numbered(suggested, n);
        if dir.join(&name).try_exists()? {
            continue;
        }
        let part = dir.join(format!("{name}.part"));
        match options.create_new(true).open(&part) {
            Ok(file) => {
                record.file_id = Some(platform::file_id(&file)?);
                record.download.file_name = name;
                return Ok(Prepared {
                    record,
                    file,
                    reuse: false,
                });
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("Could not find an unused download name."))
}

pub(super) fn allocate(file: File, total: Option<u64>) -> io::Result<File> {
    file.set_len(0)?;
    if let Some(size) = total.filter(|s| *s != 0) {
        platform::preallocate(&file, size)?;
    }
    Ok(file)
}

pub(super) fn final_path(record: &Record) -> PathBuf {
    if let Some(name) = &record.pending_name {
        PathBuf::from(&record.download.save_dir).join(name)
    } else {
        record.download.path()
    }
}

// The final name can become occupied while the data is downloading. Keep
// counting from the original base and skip names reserved by other jobs.
pub(super) fn alternate(record: &Record, start: u32) -> io::Result<(String, u32)> {
    let base = record
        .preferred_name
        .as_deref()
        .unwrap_or(&record.download.file_name);
    let dir = Path::new(&record.download.save_dir);
    for n in start..=100_000 {
        let name = names::numbered(base, n);
        if !dir.join(&name).try_exists()? && !dir.join(format!("{name}.part")).try_exists()? {
            return Ok((name, n));
        }
    }
    Err(io::Error::other("Could not find a free file name."))
}

fn retry_sharing(mut operation: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for n in 0..=6 {
        match operation() {
            Err(e) if n < 6 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => {
                std::thread::sleep(Duration::from_millis(40 << n));
            }
            result => return result,
        }
    }
    Err(io::Error::other("File is in use."))
}

pub(super) fn rename(record: &Record) -> io::Result<()> {
    let part = record.download.part();
    let dest = final_path(record);
    retry_sharing(|| {
        if !owned(record, &part)? {
            return Err(io::Error::other("Partial file is missing or was replaced."));
        }
        platform::rename_new(&part, &dest)
    })
}

pub(super) fn mark(record: &Record) -> io::Result<()> {
    let d = &record.download;
    let path = final_path(record);
    if d.kind == super::DownloadKind::Torrent {
        // Each downloaded file was marked before publishing the directory.
        return super::torrent::check_files(record, &path, true);
    }
    retry_sharing(|| {
        if !owned(record, &path)? {
            return Err(io::Error::other("The downloaded file was replaced."));
        }
        let host = d.final_url.as_deref().unwrap_or(&d.url);
        platform::mark_web(
            &path,
            host,
            d.web_page
                .as_deref()
                .or_else(|| (host != d.url).then_some(d.url.as_str())),
        )
    })
}

pub(super) fn remove_owned(record: &Record) -> io::Result<()> {
    if record.file_id.is_none() {
        return Ok(());
    }
    retry_sharing(|| {
        for path in [final_path(record), record.download.part()] {
            if owned(record, &path)? {
                if record.download.kind == super::DownloadKind::Torrent {
                    return super::torrent::remove_files(record, &path);
                }
                return fs::remove_file(&path);
            }
        }
        Ok(())
    })
}

pub(super) const MAX_CHUNK: usize = 128 * 1024;

pub(super) enum Message {
    Data {
        piece: Arc<Piece>,
        offset: u64,
        bytes: Bytes,
    },
    Flush,
}

struct Block {
    piece: Arc<Piece>,
    offset: u64,
    data: Vec<u8>,
}

impl Block {
    fn write(&mut self, file: &File) -> io::Result<()> {
        if self.data.is_empty() {
            return Ok(());
        }
        let mut offset = self.offset;
        let mut remaining = self.data.as_slice();
        while !remaining.is_empty() {
            #[cfg(windows)]
            let n = std::os::windows::fs::FileExt::seek_write(file, remaining, offset)?;
            #[cfg(unix)]
            let n = std::os::unix::fs::FileExt::write_at(file, remaining, offset)?;
            if n == 0 {
                return Err(io::Error::new(
                    ErrorKind::WriteZero,
                    "Disk write returned zero bytes.",
                ));
            }
            remaining = &remaining[n..];
            offset += n as u64;
        }
        self.piece
            .written
            .fetch_add(self.data.len() as u64, Relaxed);
        // Reuse the allocation for the next contiguous write from this piece.
        self.offset = offset;
        self.data.clear();
        Ok(())
    }
}

struct Writer {
    file: File,
    live: Arc<Live>,
    blocks: BTreeMap<u64, Block>,
}

impl Writer {
    fn append(&mut self, piece: Arc<Piece>, offset: u64, bytes: Bytes) -> io::Result<()> {
        let key = piece.start;
        let end = piece.end.load(Relaxed);
        let block = self.blocks.entry(key).or_insert_with(|| Block {
            piece,
            offset,
            data: Vec::with_capacity(MIB as usize + MAX_CHUNK),
        });
        if block.offset + block.data.len() as u64 != offset
            || offset + bytes.len() as u64 > end
            || block.offset != key + block.piece.written.load(Relaxed)
        {
            return Err(io::Error::other(
                "Non-contiguous or overlapping segment write.",
            ));
        }
        block.data.extend_from_slice(&bytes);
        let finished = offset + bytes.len() as u64 == end;
        if block.data.len() >= MIB as usize || finished {
            block.write(&self.file)?;
        }
        if finished {
            self.blocks.remove(&key);
        }
        Ok(())
    }

    fn flush(&mut self) -> io::Result<Vec<Span>> {
        for block in self.blocks.values_mut() {
            block.write(&self.file)?;
        }
        // No other task writes this file. Samples after sync_all can only
        // include completed positioned writes, never in-flight network data.
        self.file.sync_all()?;
        Ok(self.live.snapshot())
    }
}

pub(super) struct Written {
    pub spans: Vec<Span>,
    pub length: u64,
}

// One blocking task per file. The channel is bounded by count AND the worker's
// chunk-size cap. An explicit heartbeat also flushes while a server is stalled.
pub(super) fn write_file(
    engine: Engine,
    id: String,
    file: File,
    live: Arc<Live>,
    mut input: mpsc::Receiver<Message>,
) -> Result<Written, Failure> {
    let mut writer = Writer {
        file,
        live,
        blocks: BTreeMap::new(),
    };
    let mut last = Instant::now();
    let mut dirty = false;
    while let Some(message) = input.blocking_recv() {
        let flush = match message {
            Message::Data {
                piece,
                offset,
                bytes,
            } => {
                writer.append(piece, offset, bytes)?;
                dirty = true;
                last.elapsed() >= Duration::from_secs(2)
            }
            Message::Flush => true,
        };
        if flush && dirty {
            let spans = writer.flush()?;
            engine.checkpoint_blocking(id.clone(), spans)?;
            dirty = false;
            last = Instant::now();
        }
    }
    let spans = writer.flush()?;
    let length = writer.file.metadata()?.len();
    Ok(Written { spans, length })
}
