use crate::engine::WifiInfo;
use std::{fs::File, io, os::unix::fs::MetadataExt, path::Path};

pub fn prefer_performance() {}
pub(crate) fn keep_awake(_: bool) {}
pub fn wifi_info() -> Option<WifiInfo> {
    None
}
pub(crate) fn startup(_: bool) -> Result<(), String> {
    Ok(())
}
pub fn open_file(_: &Path) -> Result<(), String> {
    Err("Opening files requires Windows.".into())
}
pub fn show_in_folder(_: &Path) -> Result<(), String> {
    Err("Explorer requires Windows.".into())
}
pub(crate) fn preallocate(file: &File, size: u64) -> io::Result<()> {
    file.set_len(size)
}
pub(crate) fn file_id(file: &File) -> io::Result<String> {
    let meta = file.metadata()?;
    Ok(format!("{}:{}", meta.dev(), meta.ino()))
}
pub(crate) fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::hard_link(from, to)?;
    std::fs::remove_file(from)
}
pub(crate) fn mark_web(_: &Path, _: &str, _: Option<&str>) -> io::Result<()> {
    Ok(())
}
pub(crate) fn protect_header_bytes(bytes: &[u8], _: bool) -> io::Result<Vec<u8>> {
    Ok(bytes.to_vec())
}
