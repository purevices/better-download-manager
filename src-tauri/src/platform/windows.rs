use super::files::wide;
use std::{
    io,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::LocalFree,
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
    System::{Power::*, Threading::*},
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

pub fn prefer_performance() {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: 0,
    };
    // SAFETY: only this process is targeted. Unsupported power hints are optional.
    unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const state).cast(),
            size_of_val(&state) as u32,
        );
    }
}

pub(crate) fn keep_awake(on: bool) {
    let flags = if on {
        ES_CONTINUOUS | ES_SYSTEM_REQUIRED
    } else {
        ES_CONTINUOUS
    };
    // SAFETY: the same scheduler thread sets and clears this request.
    unsafe {
        SetThreadExecutionState(flags);
    }
}

pub(crate) fn startup(enabled: bool) -> Result<(), String> {
    const NAME: &str = "Better Download Manager";
    let key = windows_registry::CURRENT_USER
        .create(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|e| e.to_string())?;
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_string(NAME, format!("\"{}\" --minimized", exe.display()))
            .map_err(|e| e.to_string())?;
    } else if key.get_string(NAME).is_ok() {
        key.remove_value(NAME).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn open_file(path: &Path) -> Result<(), String> {
    // SAFETY: the engine checked that this is its own completed local file.
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            windows_sys::w!("open"),
            wide(path).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err(format!(
            "Windows could not open the file (ShellExecute {}).",
            result as isize
        ));
    }
    Ok(())
}

pub fn show_in_folder(path: &Path) -> Result<(), String> {
    let mut cmd = std::process::Command::new("explorer.exe");
    if path.is_file() {
        cmd.arg("/select,");
    }
    cmd.arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open Explorer: {e}"))
}

// Store request headers, including potential Cookie/Authorization values,
// as a per-user DPAPI blob. They never appear in a Download or an IPC event.
pub(crate) fn protect_header_bytes(bytes: &[u8], encrypt: bool) -> io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes
            .len()
            .try_into()
            .map_err(|_| io::Error::other("Headers too large"))?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: input is read-only for both APIs. On success Windows allocates
    // output and returns cbData readable bytes, freed with LocalFree below.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 || output.pbData.is_null() {
            return Err(io::Error::last_os_error());
        }
        let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        LocalFree(output.pbData.cast());
        Ok(result)
    }
}

pub fn clipboard_sequence() -> u32 {
    // SAFETY: no parameters or memory access.
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

/// Only called after opt-in and a sequence change. Never fetch files or HTML.
pub fn clipboard_link() -> Option<String> {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    const UNICODE_TEXT: u32 = 13;
    // SAFETY: clipboard remains open and memory locked until the owned copy
    // is made. GlobalSize bounds the UTF-16 slice even for malformed content.
    unsafe {
        if IsClipboardFormatAvailable(UNICODE_TEXT) == 0 || OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let data = GetClipboardData(UNICODE_TEXT);
        let mut result = None;
        if !data.is_null() {
            let len = GlobalSize(data) / 2;
            if (1..=16384).contains(&len) {
                let ptr = GlobalLock(data).cast::<u16>();
                if !ptr.is_null() {
                    let units = std::slice::from_raw_parts(ptr, len);
                    if let Some(end) = units.iter().position(|&c| c == 0) {
                        result = String::from_utf16(&units[..end]).ok();
                    }
                    GlobalUnlock(data);
                }
            }
        }
        CloseClipboard();
        result
    }
    .map(|s| s.trim().to_owned())
    .filter(|s| crate::engine::clipboard_candidate(s))
}

/// Owned by the scheduler thread. Closing the handle disarms future wakeups.
pub(crate) struct WakeTimer(windows_sys::Win32::Foundation::HANDLE);
impl WakeTimer {
    pub fn new(unix_seconds: i64) -> io::Result<Self> {
        let due = (unix_seconds + 11_644_473_600) * 10_000_000;
        // SAFETY: no name, callback, context or security attributes, and the
        // local FILETIME remains valid for SetWaitableTimer's synchronous call.
        unsafe {
            let handle = CreateWaitableTimerW(null(), 0, null());
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let timer = Self(handle);
            if SetWaitableTimer(handle, &due, 0, None, null(), 1) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(timer)
        }
    }
}

impl Drop for WakeTimer {
    fn drop(&mut self) {
        // SAFETY: this object exclusively owns a valid waitable timer handle.
        unsafe {
            CancelWaitableTimer(self.0);
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}
