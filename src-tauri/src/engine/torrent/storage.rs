//! Use handles opened from the job's recorded file identities. The peer
//! library never gets permission to create, delete or replace a user file.
use super::{Record, check_files, platform};
use anyhow::{Result, bail, ensure};
use librqbit::{
    ManagedTorrentShared, TorrentMetadata,
    storage::{BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage},
};
use parking_lot::{Mutex, RwLock};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Clone)]
pub(super) struct Factory {
    pub record: Arc<Record>,
    pub root: PathBuf,
    pub readonly: bool,
}

impl StorageFactory for Factory {
    type Storage = Files;
    fn create(&self, _: &ManagedTorrentShared, metadata: &TorrentMetadata) -> Result<Files> {
        check_files(&self.record, &self.root, self.readonly)?;
        let mut expected = self.record.torrent_files.iter();
        let mut handles = Vec::with_capacity(metadata.file_infos.len());
        for item in &metadata.file_infos {
            if item.attrs.padding {
                handles.push(None);
                continue;
            }
            let saved = expected
                .next()
                .ok_or_else(|| anyhow::anyhow!("unexpected file"))?;
            ensure!(
                item.relative_filename == saved.path && item.len == saved.len,
                "changed torrent layout"
            );
            let mut options = File::options();
            options.read(true).write(!self.readonly);
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                use windows_sys::Win32::Storage::FileSystem::{
                    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
                };
                options
                    .share_mode(FILE_SHARE_READ)
                    .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
            }
            let handle = options.open(self.root.join(&saved.path))?;
            ensure!(
                platform::file_id(&handle)? == saved.id && handle.metadata()?.is_file(),
                "changed torrent file"
            );
            handles.push(Some(Mutex::new(handle)));
        }
        ensure!(expected.next().is_none(), "incomplete torrent layout");
        Ok(Files {
            handles: RwLock::new(handles),
            readonly: self.readonly,
        })
    }
    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

pub(super) struct Files {
    handles: RwLock<Vec<Option<Mutex<File>>>>,
    readonly: bool,
}

impl TorrentStorage for Files {
    fn init(&mut self, _: &ManagedTorrentShared, _: &TorrentMetadata) -> Result<()> {
        Ok(())
    }
    fn pread_exact(&self, id: usize, offset: u64, buf: &mut [u8]) -> Result<()> {
        let handles = self.handles.read();
        let Some(handle) = handles
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("unknown file"))?
        else {
            buf.fill(0);
            return Ok(());
        };
        let mut file = handle.lock();
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(buf)?;
        Ok(())
    }
    fn pwrite_all(&self, id: usize, offset: u64, buf: &[u8]) -> Result<()> {
        ensure!(!self.readonly, "seeding is read only");
        let handles = self.handles.read();
        let Some(handle) = handles
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("unknown file"))?
        else {
            ensure!(buf.iter().all(|b| *b == 0), "invalid padding");
            return Ok(());
        };
        let mut file = handle.lock();
        file.seek(SeekFrom::Start(offset))?;
        file.write_all(buf)?;
        Ok(())
    }
    fn remove_file(&self, _: usize, _: &Path) -> Result<()> {
        bail!("only the download manager may remove files")
    }
    fn remove_directory_if_empty(&self, _: &Path) -> Result<()> {
        bail!("only the download manager may remove folders")
    }
    fn ensure_file_length(&self, id: usize, length: u64) -> Result<()> {
        let handles = self.handles.read();
        if let Some(handle) = handles
            .get(id)
            .ok_or_else(|| anyhow::anyhow!("unknown file"))?
        {
            let file = handle.lock();
            let len = file.metadata()?.len();
            if len != length {
                ensure!(!self.readonly, "seeding is read only");
                if len == 0 {
                    platform::preallocate(&file, length)?;
                } else {
                    file.set_len(length)?;
                }
            }
        }
        Ok(())
    }
    fn take(&self) -> Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(Self {
            handles: RwLock::new(std::mem::take(&mut *self.handles.write())),
            readonly: self.readonly,
        }))
    }
}
