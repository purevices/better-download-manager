//! Narrow OS boundary. The scheduler calls keep_awake on one dedicated OS
//! thread because the Windows execution-state request belongs to that thread.
#[cfg(windows)]
mod files;
#[cfg(windows)]
pub(crate) use files::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
#[cfg(windows)]
mod wifi;
#[cfg(windows)]
pub use wifi::wifi_info;

#[cfg(not(windows))]
mod portable;
#[cfg(not(windows))]
pub use portable::*;
