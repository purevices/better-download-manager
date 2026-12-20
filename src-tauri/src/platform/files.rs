use std::{
    fs::File,
    io::{self, Write},
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::Path,
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{ERROR_INVALID_FUNCTION, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED},
    Storage::FileSystem::*,
    System::SystemServices::FILE_NAMED_STREAMS,
};

pub(super) fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

pub(crate) fn preallocate(file: &File, size: u64) -> io::Result<()> {
    // NTFS otherwise zero-fills the entire gap on the first far segment.
    // Sparse allocation reserves logical length only. Unsupported filesystems
    // fall back to the original allocation path.
    if size >= 5 * 1024 * 1024 && mark_sparse(file).is_ok() {
        return file.set_len(size);
    }
    reserve_contiguous(file, size)
}

fn reserve_contiguous(file: &File, size: u64) -> io::Result<()> {
    let bytes = i64::try_from(size).map_err(|_| io::Error::other("File too large"))?;
    let allocation = FILE_ALLOCATION_INFO {
        AllocationSize: bytes,
    };
    let handle = file.as_raw_handle();
    // SAFETY: handle stays open and allocation has the FILE_ALLOCATION_INFO ABI.
    unsafe {
        if SetFileInformationByHandle(
            handle,
            FileAllocationInfo,
            (&raw const allocation).cast(),
            size_of_val(&allocation) as u32,
        ) == 0
        {
            let error = io::Error::last_os_error();
            if !matches!(
                error.raw_os_error().map(|n| n as u32),
                Some(ERROR_NOT_SUPPORTED | ERROR_INVALID_FUNCTION | ERROR_INVALID_PARAMETER)
            ) {
                return Err(error);
            }
        }
        if SetFilePointerEx(handle, bytes, null_mut(), FILE_BEGIN) == 0 || SetEndOfFile(handle) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

// Reopening a saved path must not give us ownership of another user's file.
// The volume/file index survives same-volume renames and process restarts.
pub(crate) fn file_id(file: &File) -> io::Result<String> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: info points to a writable structure and the file outlives the call.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(format!(
        "{:08x}:{:08x}{:08x}:{:08x}{:08x}",
        info.dwVolumeSerialNumber,
        info.nFileIndexHigh,
        info.nFileIndexLow,
        info.ftCreationTime.dwHighDateTime,
        info.ftCreationTime.dwLowDateTime
    ))
}

pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    // std::fs transparently accepts long paths. Supply MoveFileExW with
    // the same extended-length parent prefix, including for UNC directories.
    let dir = from
        .parent()
        .ok_or_else(|| io::Error::other("Missing download folder."))?
        .canonicalize()?;
    let from = dir.join(
        from.file_name()
            .ok_or_else(|| io::Error::other("Missing partial file name."))?,
    );
    let to = dir.join(
        to.file_name()
            .ok_or_else(|| io::Error::other("Missing final file name."))?,
    );
    // Do not specify REPLACE_EXISTING. The target can appear after preflight.
    // SAFETY: both UTF-16 buffers remain live until MoveFileExW returns.
    if unsafe {
        MoveFileExW(
            wide(&from).as_ptr(),
            wide(&to).as_ptr(),
            MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(crate) fn mark_web(path: &Path, host: &str, referrer: Option<&str>) -> io::Result<()> {
    let file = File::open(path)?;
    let mut flags = 0;
    // SAFETY: all optional buffers are omitted, flags is a writable DWORD.
    let known = unsafe {
        GetVolumeInformationByHandleW(
            file.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            null_mut(),
            0,
        )
    } != 0;
    if known && flags & FILE_NAMED_STREAMS == 0 {
        return Ok(()); // Removable volumes such as exFAT have no streams.
    }
    let mut zone = path.as_os_str().to_owned();
    zone.push(":Zone.Identifier");
    let mut ads = File::create(zone)?;
    let mut text = String::from("[ZoneTransfer]\r\nZoneId=3\r\n");
    if let Some(url) = referrer {
        text.push_str(&format!(
            "ReferrerUrl={}\r\n",
            url.replace(['\r', '\n'], "")
        ));
    }
    text.push_str(&format!("HostUrl={}\r\n", host.replace(['\r', '\n'], "")));
    ads.write_all(text.as_bytes())?;
    ads.sync_all()
}

fn mark_sparse(file: &File) -> io::Result<()> {
    use windows_sys::Win32::System::{IO::DeviceIoControl, Ioctl::FSCTL_SET_SPARSE};
    let mut returned = 0;
    // SAFETY: this synchronous operation has no input or output buffer.
    if unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_SET_SPARSE,
            std::ptr::null(),
            0,
            null_mut(),
            0,
            &mut returned,
            null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[test]
#[ignore = "manual disk benchmark, requires 3 GiB free on NTFS"]
fn far_write_latency() -> io::Result<()> {
    use std::{
        io::{Seek, SeekFrom},
        time::Instant,
    };
    let data = vec![0xa5; 1024 * 1024];
    for sparse in [false, true, true, false] {
        let mut file = tempfile::tempfile()?;
        let start = Instant::now();
        let size = 3_u64 << 30;
        if sparse {
            mark_sparse(&file)?;
            file.set_len(size)?;
        } else {
            reserve_contiguous(&file, size)?
        }
        let allocated = start.elapsed();
        file.seek(SeekFrom::Start(2_u64 << 30))?;
        let write = Instant::now();
        file.write_all(&data)?;
        let latency = write.elapsed();
        file.sync_all()?;
        println!(
            "sparse={sparse} allocate={allocated:?}, write={latency:?}, total={:?}",
            start.elapsed()
        );
    }
    Ok(())
}
