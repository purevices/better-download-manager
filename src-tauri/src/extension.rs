//! Browser extension native messaging host, per-user named pipe IPC, and
//! Windows installation/registration helpers.
//!
//! Security model:
//! - No listening localhost TCP port is opened.
//! - Chromium connects via Native Messaging using explicit `allowed_origins`.
//! - The running desktop app listens on a per-user Windows named pipe created
//!   with `PIPE_REJECT_REMOTE_CLIENTS`.
//! - Captured cookies/headers pass directly into the engine's DPAPI-encrypted
//!   header storage and are never logged or returned in IPC responses.

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
#[cfg(all(feature = "desktop", windows))]
use std::sync::Arc;
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const FIREFOX_ID: &str = "better-download-manager@purevices.dev";
const FIREFOX_MANIFEST: &[u8] = include_bytes!("../../packaging/firefox/manifest.json");
pub const HOST_NAME: &str = "dev.bdm.app";
pub const EXTENSION_ID: &str = "obiabnhgpjjgdpiihpedpiedoockglmi";
pub const PROTOCOL_VERSION: u32 = 2;
const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;
const CONNECTED_WINDOW_MS: u64 = 45_000;

const BUNDLED_FILES: &[(&str, &[u8])] = &[
    (
        "manifest.json",
        include_bytes!("../../extension/manifest.json"),
    ),
    ("bypass.js", include_bytes!("../../extension/bypass.js")),
    (
        "background.js",
        include_bytes!("../../extension/background.js"),
    ),
    ("popup.html", include_bytes!("../../extension/popup.html")),
    ("popup.css", include_bytes!("../../extension/popup.css")),
    ("popup.js", include_bytes!("../../extension/popup.js")),
    (
        "icons/icon16.png",
        include_bytes!("../../extension/icons/icon16.png"),
    ),
    (
        "icons/icon32.png",
        include_bytes!("../../extension/icons/icon32.png"),
    ),
    (
        "icons/icon48.png",
        include_bytes!("../../extension/icons/icon48.png"),
    ),
    (
        "icons/icon128.png",
        include_bytes!("../../extension/icons/icon128.png"),
    ),
    (
        "fonts/inter-latin.woff2",
        include_bytes!("../../extension/fonts/inter-latin.woff2"),
    ),
    (
        "fonts/geist-mono-latin.woff2",
        include_bytes!("../../extension/fonts/geist-mono-latin.woff2"),
    ),
];

/// (key, display name, NativeMessagingHosts registry key, extensions page, executable).
#[cfg(windows)]
const BROWSERS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "chrome",
        "Chrome",
        r"Software\Google\Chrome\NativeMessagingHosts\dev.bdm.app",
        "chrome://extensions",
        "chrome.exe",
    ),
    (
        "edge",
        "Edge",
        r"Software\Microsoft\Edge\NativeMessagingHosts\dev.bdm.app",
        "edge://extensions",
        "msedge.exe",
    ),
    (
        "brave",
        "Brave",
        r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\dev.bdm.app",
        "brave://extensions",
        "brave.exe",
    ),
    (
        "vivaldi",
        "Vivaldi",
        r"Software\Vivaldi\NativeMessagingHosts\dev.bdm.app",
        "vivaldi://extensions",
        "vivaldi.exe",
    ),
    (
        "firefox",
        "Firefox",
        r"Software\Mozilla\NativeMessagingHosts\dev.bdm.app",
        "about:debugging#/runtime/this-firefox",
        "firefox.exe",
    ),
    (
        "opera",
        "Opera",
        r"Software\Opera Software\Opera Stable\NativeMessagingHosts\dev.bdm.app",
        "opera://extensions",
        "opera.exe",
    ),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserStatus {
    pub key: String,
    pub name: String,
    /// The browser is installed (found under App Paths).
    pub detected: bool,
    pub registered: bool,
    pub extensions_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionStatus {
    pub installed: bool,
    pub connected: bool,
    pub last_seen_ms: Option<u64>,
    pub last_extension_id: Option<String>,
    pub extension_dir: String,
    pub manifest_path: String,
    pub firefox_dir: String,
    pub extension_id: String,
    pub custom_extension_ids: Vec<String>,
    pub host_name: String,
    pub browsers: Vec<BrowserStatus>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HostConfig {
    #[serde(default)]
    custom_extension_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeRequest {
    pub id: Option<u64>,
    pub op: String,
    pub extension_id: Option<String>,
    pub payload: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeResponse {
    pub id: Option<u64>,
    pub ok: bool,
    pub data: Option<serde_json::Value>,
    pub error: Option<String>,
}

impl NativeResponse {
    fn ok(id: Option<u64>, data: serde_json::Value) -> Self {
        Self {
            id,
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    fn err(id: Option<u64>, error: impl Into<String>) -> Self {
        Self {
            id,
            ok: false,
            data: None,
            error: Some(error.into()),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct FormTransfer {
    token: String,
    name: String,
    received: u64,
    total: u64,
    status: String,
}

#[derive(Default)]
pub struct ConnectionTracker {
    last_seen_ms: AtomicU64,
    last_extension_id: Mutex<Option<String>>,
    global_down_bps: AtomicU64,
    forms: Mutex<Vec<(u64, FormTransfer)>>,
}

impl ConnectionTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_seen(&self, extension_id: Option<&str>) {
        self.last_seen_ms.store(now_ms(), Ordering::Release);
        if let Some(id) = extension_id
            && (is_valid_extension_id(id) || id == FIREFOX_ID)
        {
            *self.last_extension_id.lock() = Some(id.to_owned());
        }
    }

    pub fn set_global_down_bps(&self, bps: u64) {
        self.global_down_bps.store(bps, Ordering::Release);
    }

    pub fn global_down_bps(&self) -> u64 {
        self.global_down_bps.load(Ordering::Acquire)
    }

    pub fn forms(&self) -> Vec<FormTransfer> {
        let mut list = self.forms.lock();
        list.retain(|(time, _)| now_ms().saturating_sub(*time) < 15_000);
        list.iter().map(|(_, item)| item.clone()).collect()
    }

    #[cfg(all(feature = "desktop", windows))]
    fn update_form(&self, mut item: FormTransfer) -> Result<(), String> {
        if !matches!(
            item.status.as_str(),
            "in_progress" | "paused" | "complete" | "interrupted"
        ) || uuid::Uuid::parse_str(&item.token).is_err()
        {
            return Err("Invalid browser transfer.".into());
        }
        item.name = item.name.chars().take(240).collect();
        let mut list = self.forms.lock();
        list.retain(|(_, old)| old.token != item.token);
        if list.len() >= 32 {
            list.remove(0);
        }
        list.push((now_ms(), item));
        Ok(())
    }

    pub fn snapshot(&self) -> (bool, Option<u64>, Option<String>) {
        let seen = self.last_seen_ms.load(Ordering::Acquire);
        if seen == 0 {
            return (false, None, None);
        }
        let connected = now_ms().saturating_sub(seen) <= CONNECTED_WINDOW_MS;
        let ext_id = self.last_extension_id.lock().clone();
        (connected, Some(seen), ext_id)
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn extension_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("extension")
}

pub fn firefox_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("extension-firefox")
}

#[cfg(windows)]
fn browser_manifest(data_dir: &Path, browser: &str) -> PathBuf {
    if browser == "firefox" {
        host_dir(data_dir).join("firefox.json")
    } else {
        manifest_path(data_dir)
    }
}

pub fn host_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("native-host")
}

pub fn manifest_path(data_dir: &Path) -> PathBuf {
    host_dir(data_dir).join(format!("{HOST_NAME}.json"))
}

fn config_path(data_dir: &Path) -> PathBuf {
    host_dir(data_dir).join("config.json")
}

/// Older builds pointed the host manifest at a `.cmd` launcher; it is removed on setup.
fn legacy_launcher_path(data_dir: &Path) -> PathBuf {
    host_dir(data_dir).join("bdm-native-host.cmd")
}

/// Chromium starts a native host with the caller's origin as the first argument,
/// e.g. `chrome-extension://<id>/ --parent-window=0`.
pub fn is_native_host_invocation(args: &[String]) -> bool {
    args.get(2).is_some_and(|a| a == FIREFOX_ID)
        || args
            .iter()
            .skip(1)
            .any(|a| a == "--native-host" || a.starts_with("chrome-extension://"))
}

/// Chromium extension IDs are 32 lowercase characters in `a..=p`.
pub fn is_valid_extension_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

fn normalize_custom_ids(ids: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for raw in ids {
        let id = raw.trim().to_ascii_lowercase();
        if id.is_empty() || id == EXTENSION_ID {
            continue;
        }
        if !is_valid_extension_id(&id) {
            return Err(format!(
                "Invalid extension ID \"{id}\". Chromium extension IDs are 32 letters (a–p)."
            ));
        }
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

fn load_config(data_dir: &Path) -> HostConfig {
    let path = config_path(data_dir);
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(data_dir: &Path, cfg: &HostConfig) -> Result<(), String> {
    let dir = host_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create native-host folder: {e}"))?;
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(config_path(data_dir), json).map_err(|e| format!("Could not save host config: {e}"))
}

pub fn extract_extension_bundle(data_dir: &Path) -> Result<PathBuf, String> {
    for root in [extension_dir(data_dir), firefox_dir(data_dir)] {
        fs::create_dir_all(&root).map_err(|e| format!("Could not create extension folder: {e}"))?;
        for (rel, bytes) in BUNDLED_FILES {
            let dest = root.join(rel);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
            }
            let content = if *rel == "manifest.json" && root == firefox_dir(data_dir) {
                FIREFOX_MANIFEST
            } else {
                *bytes
            };
            fs::write(&dest, content)
                .map_err(|e| format!("Could not write {}: {e}", dest.display()))?;
        }
    }
    Ok(extension_dir(data_dir))
}

fn build_manifest_json(host_exe: &Path, custom_ids: &[String]) -> Result<String, String> {
    let mut allowed = vec![format!("chrome-extension://{EXTENSION_ID}/")];
    for id in custom_ids {
        let origin = format!("chrome-extension://{id}/");
        if !allowed.contains(&origin) {
            allowed.push(origin);
        }
    }
    let manifest = serde_json::json!({
        "name": HOST_NAME,
        "description": "Better Download Manager native messaging host",
        "path": host_exe.to_string_lossy(),
        "type": "stdio",
        "allowed_origins": allowed,
    });
    serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())
}

/// The executable the registered host manifest points at, if the manifest exists.
fn manifest_host_exe(data_dir: &Path) -> Option<PathBuf> {
    let raw = fs::read_to_string(manifest_path(data_dir)).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    val.get("path")?.as_str().map(PathBuf::from)
}

/// Finds an installed browser through the per-user or machine-wide App Paths key.
#[cfg(windows)]
fn browser_exe(exe_name: &str) -> Option<PathBuf> {
    let sub = format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{exe_name}");
    [
        windows_registry::CURRENT_USER,
        windows_registry::LOCAL_MACHINE,
    ]
    .iter()
    .filter_map(|root| root.open(&sub).ok())
    .filter_map(|k| k.get_string("").ok())
    .map(|s| PathBuf::from(s.trim_matches('"')))
    .find(|p| p.is_file())
}

/// Opens the browser's extensions page (e.g. `edge://extensions`) in a new tab.
#[cfg(windows)]
pub fn open_extensions_page(browser_key: &str) -> Result<(), String> {
    let (_, name, _, url, exe_name) = BROWSERS
        .iter()
        .find(|b| b.0 == browser_key)
        .ok_or_else(|| format!("Unknown browser \"{browser_key}\""))?;
    let exe = browser_exe(exe_name).ok_or_else(|| format!("{name} isn't installed."))?;
    std::process::Command::new(exe)
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not open {name}: {e}"))
}

#[cfg(not(windows))]
pub fn open_extensions_page(_browser_key: &str) -> Result<(), String> {
    Err("Opening the browser is only supported on Windows.".into())
}

// Match the distributed portable filename, even when started by a browser.
// A marker also lets a user rename the executable without changing profiles.
fn portable_path(exe: &Path) -> Option<PathBuf> {
    let parent = exe.parent()?;
    let stem = exe.file_stem()?.to_str()?.to_ascii_lowercase();
    (stem.split(['-', '_', '.']).any(|s| s == "portable") || parent.join("bdm.portable").is_file())
        .then(|| parent.join("data"))
}

pub fn portable_dir() -> Option<PathBuf> {
    portable_path(&std::env::current_exe().ok()?)
}

#[test]
fn portable_profile_selection() {
    let root = tempfile::tempdir().unwrap();
    let installed = root.path().join("better-download-manager.exe");
    assert!(portable_path(&installed).is_none());
    let portable = root
        .path()
        .join("BetterDownloadManager-0.3.0-Portable-x64.exe");
    assert_eq!(portable_path(&portable), Some(root.path().join("data")));
    fs::write(root.path().join("bdm.portable"), []).unwrap();
    assert_eq!(portable_path(&installed), portable_path(&portable));
}

/// Deterministic per-user pipe name scoped to the current Windows domain & user.
/// `BDM_PIPE_NAME` overrides it so tests never reach a real running app.
pub fn pipe_name() -> String {
    if let Ok(name) = std::env::var("BDM_PIPE_NAME")
        && name.starts_with(r"\\.\pipe\")
    {
        return name;
    }
    let domain = std::env::var("USERDOMAIN").unwrap_or_default();
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "default".into());
    let mut key = format!("{domain}\\{user}");
    if let Some(dir) = portable_dir() {
        key.push_str(&dir.to_string_lossy().to_lowercase());
    }
    let mut h1: u64 = 0xcbf2_9ce4_8422_2325;
    let mut h2: u64 = 0x8422_2325_cbf2_9ce4;
    for b in key.as_bytes() {
        h1 ^= u64::from(*b);
        h1 = h1.wrapping_mul(0x0100_0000_01b3);
        h2 ^= u64::from(*b).wrapping_add(0x9e);
        h2 = h2.wrapping_mul(0x0100_0000_01b3);
    }
    format!(r"\\.\pipe\{HOST_NAME}.{h1:016x}{h2:016x}")
}

/// Read one Chrome Native Messaging frame (4-byte LE length + UTF-8 JSON).
/// Returns `Ok(None)` on clean EOF.
pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Option<Vec<u8>>> {
    let mut len_buf = [0u8; 4];
    match reader.read_exact(&mut len_buf) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 {
        return Ok(None);
    }
    if len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Native message too large ({len} bytes)"),
        ));
    }
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload)?;
    Ok(Some(payload))
}

/// Write one Chrome Native Messaging frame (4-byte LE length + UTF-8 JSON).
pub fn write_frame<W: Write>(writer: &mut W, payload: &[u8]) -> io::Result<()> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Native message exceeds size limit",
        ));
    }
    let len = u32::try_from(payload.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Frame too large"))?;
    writer.write_all(&len.to_le_bytes())?;
    writer.write_all(payload)?;
    writer.flush()
}

// ── Windows registration & status ───────────────────────────────────────────

#[cfg(windows)]
pub fn status(data_dir: &Path, tracker: &ConnectionTracker) -> ExtensionStatus {
    let ext_dir = extension_dir(data_dir);
    let mf_path = manifest_path(data_dir);
    let cfg = load_config(data_dir);

    // The manifest must point at an executable that still exists (a moved portable
    // build needs setup again).
    let host_ok = manifest_host_exe(data_dir)
        .is_some_and(|p| p.is_file() && Some(p) == std::env::current_exe().ok());
    let files_ok = ext_dir.join("manifest.json").is_file()
        && ext_dir.join("bypass.js").is_file()
        && firefox_dir(data_dir).join("manifest.json").is_file()
        && host_ok;

    let browsers: Vec<BrowserStatus> = BROWSERS
        .iter()
        .map(|(key, name, reg_key, ext_url, exe_name)| {
            let mf_str = browser_manifest(data_dir, key)
                .to_string_lossy()
                .into_owned();
            let registered = windows_registry::CURRENT_USER
                .open(reg_key)
                .and_then(|k| k.get_string(""))
                .map(|val| val.eq_ignore_ascii_case(&mf_str))
                .unwrap_or(false);
            BrowserStatus {
                key: (*key).to_owned(),
                name: (*name).to_owned(),
                detected: browser_exe(exe_name).is_some(),
                registered,
                extensions_url: (*ext_url).to_owned(),
            }
        })
        .collect();

    let any_registered = browsers.iter().any(|b| b.registered);
    let (connected, last_seen_ms, last_extension_id) = tracker.snapshot();

    ExtensionStatus {
        installed: files_ok && any_registered,
        connected,
        last_seen_ms,
        last_extension_id,
        extension_dir: ext_dir.to_string_lossy().into_owned(),
        manifest_path: mf_path.to_string_lossy().into_owned(),
        firefox_dir: firefox_dir(data_dir).to_string_lossy().into_owned(),
        extension_id: EXTENSION_ID.to_owned(),
        custom_extension_ids: cfg.custom_extension_ids,
        host_name: HOST_NAME.to_owned(),
        browsers,
    }
}

#[cfg(not(windows))]
pub fn status(data_dir: &Path, tracker: &ConnectionTracker) -> ExtensionStatus {
    let (connected, last_seen_ms, last_extension_id) = tracker.snapshot();
    ExtensionStatus {
        installed: false,
        connected,
        last_seen_ms,
        last_extension_id,
        extension_dir: extension_dir(data_dir).to_string_lossy().into_owned(),
        manifest_path: manifest_path(data_dir).to_string_lossy().into_owned(),
        firefox_dir: firefox_dir(data_dir).to_string_lossy().into_owned(),
        extension_id: EXTENSION_ID.to_owned(),
        custom_extension_ids: load_config(data_dir).custom_extension_ids,
        host_name: HOST_NAME.to_owned(),
        browsers: Vec::new(),
    }
}

#[cfg(windows)]
pub fn install(
    data_dir: &Path,
    custom_extension_ids: Option<Vec<String>>,
    tracker: &ConnectionTracker,
) -> Result<ExtensionStatus, String> {
    let existing = load_config(data_dir);
    let custom_ids = match custom_extension_ids {
        Some(list) => normalize_custom_ids(&list)?,
        None => existing.custom_extension_ids,
    };

    extract_extension_bundle(data_dir)?;
    let h_dir = host_dir(data_dir);
    fs::create_dir_all(&h_dir).map_err(|e| format!("Could not create native-host folder: {e}"))?;

    // Point the host straight at this executable: no cmd.exe layer, no quoting rules.
    let exe =
        std::env::current_exe().map_err(|e| format!("Could not locate app executable: {e}"))?;
    let _ = fs::remove_file(legacy_launcher_path(data_dir));

    let mf_path = manifest_path(data_dir);
    let mf_json = build_manifest_json(&exe, &custom_ids)?;
    fs::write(&mf_path, mf_json)
        .map_err(|e| format!("Could not write native-host manifest: {e}"))?;

    save_config(
        data_dir,
        &HostConfig {
            custom_extension_ids: custom_ids,
        },
    )?;

    let firefox = serde_json::json!({
        "name": HOST_NAME,
        "description": "Better Download Manager native messaging host",
        "path": exe,
        "type": "stdio",
        "allowed_extensions": [FIREFOX_ID]
    });
    fs::write(browser_manifest(data_dir, "firefox"), firefox.to_string())
        .map_err(|e| e.to_string())?;
    let mut registered_any = false;
    for (browser, _, reg_key, _, _) in BROWSERS {
        let mf_str = browser_manifest(data_dir, browser)
            .to_string_lossy()
            .into_owned();
        if let Ok(key) = windows_registry::CURRENT_USER.create(reg_key)
            && key.set_string("", &mf_str).is_ok()
        {
            registered_any = true;
        }
    }
    if !registered_any {
        return Err("Could not register the native messaging host in the Windows Registry.".into());
    }

    Ok(status(data_dir, tracker))
}

#[cfg(not(windows))]
pub fn install(
    data_dir: &Path,
    _custom_extension_ids: Option<Vec<String>>,
    tracker: &ConnectionTracker,
) -> Result<ExtensionStatus, String> {
    extract_extension_bundle(data_dir)?;
    Ok(status(data_dir, tracker))
}

#[cfg(windows)]
pub fn uninstall(data_dir: &Path, tracker: &ConnectionTracker) -> Result<ExtensionStatus, String> {
    for (browser, _, reg_key, _, _) in BROWSERS {
        let expected = browser_manifest(data_dir, browser);
        if windows_registry::CURRENT_USER
            .open(reg_key)
            .and_then(|k| k.get_string(""))
            .is_ok_and(|actual| actual.eq_ignore_ascii_case(&expected.to_string_lossy()))
        {
            let _ = windows_registry::CURRENT_USER.remove_tree(reg_key);
        }
    }
    Ok(status(data_dir, tracker))
}

#[cfg(not(windows))]
pub fn uninstall(data_dir: &Path, tracker: &ConnectionTracker) -> Result<ExtensionStatus, String> {
    Ok(status(data_dir, tracker))
}

// ── Native Messaging host CLI entry point (`--native-host`) ─────────────────

#[cfg(windows)]
pub fn run_native_host() -> Result<(), String> {
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();

    while let Some(raw) = read_frame(&mut stdin).map_err(|e| e.to_string())? {
        let req: NativeRequest = match serde_json::from_slice(&raw) {
            Ok(r) => r,
            Err(e) => {
                let resp = NativeResponse::err(None, format!("Malformed request: {e}"));
                let bytes = serde_json::to_vec(&resp).map_err(|e| e.to_string())?;
                write_frame(&mut stdout, &bytes).map_err(|e| e.to_string())?;
                continue;
            }
        };

        let resp = handle_host_request(&req);
        let bytes = serde_json::to_vec(&resp).map_err(|e| e.to_string())?;
        write_frame(&mut stdout, &bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn run_native_host() -> Result<(), String> {
    Err("Native messaging host is currently supported on Windows only.".into())
}

#[cfg(windows)]
fn handle_host_request(req: &NativeRequest) -> NativeResponse {
    let needs_launch = matches!(
        req.op.as_str(),
        "open_app" | "capture_download" | "refresh_url" | "browser_start"
    );

    // The server re-creates its pipe instance right after each client connects. A
    // request landing in that gap sees "not found", so retry briefly before
    // concluding the app is closed (and launching a second copy).
    let mut result = call_desktop_pipe(req);
    for _ in 0..3 {
        match &result {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                std::thread::sleep(std::time::Duration::from_millis(60));
                result = call_desktop_pipe(req);
            }
            _ => break,
        }
    }

    match result {
        Ok(resp) => resp,
        Err(_) if !needs_launch => NativeResponse::ok(
            req.id,
            serde_json::json!({
                "appRunning": false,
                "version": env!("CARGO_PKG_VERSION"),
                "protocolVersion": PROTOCOL_VERSION,
                "downloads": [],
                "globalDownBps": 0,
                "settings": null,
            }),
        ),
        Err(first_err) => {
            if let Err(spawn_err) = spawn_desktop_app() {
                return NativeResponse::err(
                    req.id,
                    format!("Desktop app is not running and could not be started ({spawn_err})."),
                );
            }
            // Wait up to ~8 seconds for the named pipe to come online.
            for _ in 0..53 {
                std::thread::sleep(std::time::Duration::from_millis(150));
                if let Ok(resp) = call_desktop_pipe(req) {
                    return resp;
                }
            }
            NativeResponse::err(
                req.id,
                format!("Desktop app did not respond after launching ({first_err})."),
            )
        }
    }
}

/// Starts the desktop app outside the browser's job object, so it keeps running
/// when the browser shuts the native host down.
#[cfg(windows)]
fn spawn_desktop_app() -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;

    let exe = std::env::current_exe()?;
    let launch = |flags: u32| {
        std::process::Command::new(&exe)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(flags)
            .spawn()
            .map(|_| ())
    };
    let base = DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP;
    // Breakaway fails with access denied when the job forbids it; fall back.
    launch(base | CREATE_BREAKAWAY_FROM_JOB).or_else(|_| launch(base))
}

#[cfg(windows)]
pub(crate) fn call_desktop_pipe(req: &NativeRequest) -> io::Result<NativeResponse> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_PIPE_BUSY, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{
            CreateFileW, FILE_GENERIC_READ, FILE_GENERIC_WRITE, OPEN_EXISTING, ReadFile, WriteFile,
        },
        System::Pipes::WaitNamedPipeW,
    };

    let name_wide: Vec<u16> = std::ffi::OsStr::new(&pipe_name())
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let handle = loop {
        // SAFETY: name_wide is NUL-terminated for the duration of the call.
        let h = unsafe {
            CreateFileW(
                name_wide.as_ptr(),
                FILE_GENERIC_READ | FILE_GENERIC_WRITE,
                0,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if h != INVALID_HANDLE_VALUE {
            break h;
        }
        let err = io::Error::last_os_error();
        if err.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) {
            unsafe {
                WaitNamedPipeW(name_wide.as_ptr(), 1500);
            }
            continue;
        }
        return Err(err);
    };

    struct PipeHandle(windows_sys::Win32::Foundation::HANDLE);
    impl Drop for PipeHandle {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    impl Read for PipeHandle {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let mut read = 0u32;
            let to_read = buf.len().min(u32::MAX as usize) as u32;
            let ok = unsafe {
                ReadFile(
                    self.0,
                    buf.as_mut_ptr(),
                    to_read,
                    &mut read,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(read as usize)
        }
    }
    impl Write for PipeHandle {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            let mut written = 0u32;
            let to_write = buf.len().min(u32::MAX as usize) as u32;
            let ok = unsafe {
                WriteFile(
                    self.0,
                    buf.as_ptr(),
                    to_write,
                    &mut written,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(written as usize)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut pipe = PipeHandle(handle);
    let payload =
        serde_json::to_vec(req).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write_frame(&mut pipe, &payload)?;
    let resp_bytes = read_frame(&mut pipe)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "Empty pipe response"))?;
    serde_json::from_slice(&resp_bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

// ── Desktop Named Pipe Server ───────────────────────────────────────────────

#[cfg(all(feature = "desktop", windows))]
pub fn start_pipe_server(
    engine: crate::engine::Engine,
    tracker: Arc<ConnectionTracker>,
    on_open_app: Arc<dyn Fn() + Send + Sync>,
    runtime: tokio::runtime::Handle,
) {
    // Keep global download speed fresh for extension popup polls.
    let sub_engine = engine.clone();
    let sub_tracker = tracker.clone();
    runtime.spawn(async move {
        let _ = sub_engine
            .subscribe(move |event| {
                if let crate::engine::EngineEvent::Progress {
                    global_down_bps, ..
                } = event
                {
                    sub_tracker.set_global_down_bps(global_down_bps);
                }
                true
            })
            .await;
    });

    let _ = std::thread::Builder::new()
        .name("bdm-ext-pipe".into())
        .spawn(move || run_pipe_loop(engine, tracker, on_open_app, runtime));
}

#[cfg(all(feature = "desktop", windows))]
fn run_pipe_loop(
    engine: crate::engine::Engine,
    tracker: Arc<ConnectionTracker>,
    on_open_app: Arc<dyn Fn() + Send + Sync>,
    runtime: tokio::runtime::Handle,
) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{FlushFileBuffers, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile},
        System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
            PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        },
    };

    let name_wide: Vec<u16> = std::ffi::OsStr::new(&pipe_name())
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    loop {
        let handle = unsafe {
            CreateNamedPipeW(
                name_wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                65536,
                65536,
                0,
                std::ptr::null(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            std::thread::sleep(std::time::Duration::from_millis(500));
            continue;
        }

        let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) };
        if connected == 0
            && io::Error::last_os_error().raw_os_error() != Some(ERROR_PIPE_CONNECTED as i32)
        {
            unsafe {
                CloseHandle(handle);
            }
            continue;
        }

        let engine = engine.clone();
        let tracker = tracker.clone();
        let on_open_app = on_open_app.clone();
        let runtime = runtime.clone();
        let raw_handle = handle as usize;

        std::thread::spawn(move || {
            struct ServerPipe(windows_sys::Win32::Foundation::HANDLE);
            impl Drop for ServerPipe {
                fn drop(&mut self) {
                    unsafe {
                        let _ = FlushFileBuffers(self.0);
                        DisconnectNamedPipe(self.0);
                        CloseHandle(self.0);
                    }
                }
            }
            impl Read for ServerPipe {
                fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                    let mut read = 0u32;
                    let to_read = buf.len().min(u32::MAX as usize) as u32;
                    let ok = unsafe {
                        ReadFile(
                            self.0,
                            buf.as_mut_ptr(),
                            to_read,
                            &mut read,
                            std::ptr::null_mut(),
                        )
                    };
                    if ok == 0 {
                        return Err(io::Error::last_os_error());
                    }
                    Ok(read as usize)
                }
            }
            impl Write for ServerPipe {
                fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                    let mut written = 0u32;
                    let to_write = buf.len().min(u32::MAX as usize) as u32;
                    let ok = unsafe {
                        WriteFile(
                            self.0,
                            buf.as_ptr(),
                            to_write,
                            &mut written,
                            std::ptr::null_mut(),
                        )
                    };
                    if ok == 0 {
                        return Err(io::Error::last_os_error());
                    }
                    Ok(written as usize)
                }
                fn flush(&mut self) -> io::Result<()> {
                    Ok(())
                }
            }

            let mut pipe = ServerPipe(raw_handle as windows_sys::Win32::Foundation::HANDLE);
            if let Ok(Some(bytes)) = read_frame(&mut pipe) {
                let resp = match serde_json::from_slice::<NativeRequest>(&bytes) {
                    Ok(req) => {
                        if req.op != "launch" {
                            tracker.record_seen(req.extension_id.as_deref());
                        }
                        runtime.block_on(dispatch_request(&engine, &tracker, &on_open_app, req))
                    }
                    Err(e) => NativeResponse::err(None, format!("Malformed request: {e}")),
                };
                if let Ok(out) = serde_json::to_vec(&resp) {
                    let _ = write_frame(&mut pipe, &out);
                }
            }
        });
    }
}

#[cfg(all(feature = "desktop", windows))]
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CapturePayload {
    url: String,
    final_url: Option<String>,
    file_name: Option<String>,
    referrer: Option<String>,
    cookies: Option<String>,
    #[serde(default)]
    cookie_jar: Vec<crate::engine::DownloadCookie>,
    user_agent: Option<String>,
    headers: Option<crate::engine::Headers>,
    start_paused: Option<bool>,
    priority: Option<crate::engine::Priority>,
    refresh_id: Option<String>,
    #[serde(default)]
    media: bool,
}

#[cfg(all(feature = "desktop", windows))]
fn browser_download(d: &crate::engine::Download) -> serde_json::Value {
    use crate::engine::{DownloadKind, DownloadStatus};
    let origin = (d.status == DownloadStatus::NeedsRefresh)
        .then(|| {
            reqwest::Url::parse(&d.url)
                .ok()
                .map(|u| u.origin().ascii_serialization())
        })
        .flatten();
    serde_json::json!({
        "id":d.id,"status":d.status,"url":origin,"fileName":d.file_name,
        "category":d.category,"totalBytes":d.total_bytes,"downloadedBytes":d.downloaded_bytes,
        "addedAt":d.added_at,"speedBps":d.speed_bps,"etaSecs":d.eta_secs,
        "checksumWarning":d.checksum_warning(),"seeding":d.seeding,
        "verified":d.status==DownloadStatus::Completed && !d.checksum_warning() && (d.checksum.is_some() || d.kind==DownloadKind::Torrent),
        "error":d.http_status.map(|code|format!("HTTP {code}")),
    })
}

#[cfg(all(feature = "desktop", windows))]
async fn dispatch_request(
    engine: &crate::engine::Engine,
    tracker: &ConnectionTracker,
    on_open_app: &Arc<dyn Fn() + Send + Sync>,
    req: NativeRequest,
) -> NativeResponse {
    let id = req.id;
    let payload = req.payload.unwrap_or(serde_json::Value::Null);

    match req.op.as_str() {
        "ping" => NativeResponse::ok(
            id,
            serde_json::json!({
                "appRunning": true,
                "version": env!("CARGO_PKG_VERSION"),
                "protocolVersion": PROTOCOL_VERSION,
            }),
        ),
        "get_state" => {
            // Keep native frames small, even for years of history. Ordinary
            // status polls never disclose signed URLs, local paths or hashes.
            let mut downloads = engine.list_downloads().await.unwrap_or_default();
            downloads.sort_unstable_by_key(|d| {
                (
                    matches!(d.status, crate::engine::DownloadStatus::Completed) && !d.seeding,
                    std::cmp::Reverse(d.added_at),
                )
            });
            let downloads = downloads
                .iter()
                .take(150)
                .map(browser_download)
                .collect::<Vec<_>>();
            let settings = engine.get_settings().await.ok();
            NativeResponse::ok(
                id,
                serde_json::json!({
                    "appRunning": true,
                    "version": env!("CARGO_PKG_VERSION"),
                    "protocolVersion": PROTOCOL_VERSION,
                    "downloads": downloads,
                    "globalDownBps": tracker.global_down_bps(),
                    "settings": settings.map(|s| serde_json::json!({"speedMode":s.speed_mode})),
                }),
            )
        }
        "refresh_source" => {
            let Some(dl_id) = payload.get("id").and_then(|v| v.as_str()) else {
                return NativeResponse::err(id, "Missing download id");
            };
            match engine.get_download_detail(dl_id.to_owned()).await {
                Ok(detail)
                    if detail.download.status == crate::engine::DownloadStatus::NeedsRefresh =>
                {
                    let d = detail.download;
                    NativeResponse::ok(id, serde_json::json!({"url":d.web_page.unwrap_or(d.url)}))
                }
                _ => NativeResponse::err(id, "The download does not need a fresh link."),
            }
        }
        "browser_start" | "browser_progress" => {
            match serde_json::from_value(payload)
                .map_err(|e| e.to_string())
                .and_then(|item| tracker.update_form(item))
            {
                Ok(()) => NativeResponse::ok(id, serde_json::json!({})),
                Err(e) => NativeResponse::err(id, e),
            }
        }
        "launch" => {
            let urls = payload.get("urls").and_then(|v| v.as_array());
            if !payload
                .get("minimized")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
            {
                on_open_app();
            }
            for link in urls.into_iter().flatten().filter_map(|v| v.as_str()) {
                if let Err(error) = engine
                    .add_download(crate::engine::AddDownloadRequest::link(link))
                    .await
                {
                    return NativeResponse::err(id, error);
                }
            }
            NativeResponse::ok(id, serde_json::json!({}))
        }
        "open_app" => {
            on_open_app();
            NativeResponse::ok(id, serde_json::json!({ "appRunning": true }))
        }
        "capture_download" => {
            let cap: CapturePayload = match serde_json::from_value(payload) {
                Ok(c) => c,
                Err(e) => return NativeResponse::err(id, format!("Invalid capture payload: {e}")),
            };
            let target_url = cap
                .final_url
                .as_deref()
                .filter(|u| !u.is_empty())
                .unwrap_or(&cap.url)
                .to_owned();

            let refresh_id = cap.refresh_id.filter(|s| !s.is_empty());
            let refreshed = refresh_id.is_some();
            let mut headers = cap.headers.unwrap_or_default();
            // Older workers merged cookies across redirect origins. Accept
            // their flat string only when the original and final origin agree.
            if cap.cookie_jar.is_empty()
                && reqwest::Url::parse(&cap.url).ok().map(|u| u.origin())
                    == reqwest::Url::parse(&target_url).ok().map(|u| u.origin())
                && let Some(cookies) = cap.cookies.filter(|c| !c.trim().is_empty())
            {
                headers.entry("Cookie".into()).or_insert(cookies);
            }
            if let Some(ua) = cap.user_agent.filter(|u| !u.trim().is_empty()) {
                headers.entry("User-Agent".into()).or_insert(ua);
            }
            if let Some(ref_url) = cap.referrer.as_deref().filter(|r| !r.trim().is_empty()) {
                headers
                    .entry("Referer".into())
                    .or_insert_with(|| ref_url.to_owned());
            }

            let request = crate::engine::AddDownloadRequest {
                url: target_url,
                file_name: cap.file_name.filter(|s| !s.trim().is_empty()),
                save_dir: None,
                headers: if headers.is_empty() {
                    None
                } else {
                    Some(headers)
                },
                referrer: cap.referrer.filter(|s| !s.trim().is_empty()),
                speed_limit_bps: None,
                expected_checksum: None,
                kind: if cap.media {
                    crate::engine::DownloadKind::Media
                } else {
                    crate::engine::DownloadKind::Http
                },
                start_paused: cap.start_paused.unwrap_or(false),
                priority: cap.priority.unwrap_or(crate::engine::Priority::Normal),
                connections: None,
            };

            match engine
                .capture_download(request, cap.cookie_jar, refresh_id)
                .await
            {
                Ok(download) => NativeResponse::ok(
                    id,
                    serde_json::json!({
                        "download": browser_download(&download),
                        "refreshed": refreshed,
                    }),
                ),
                Err(e) => NativeResponse::err(id, e),
            }
        }
        "pause" => match payload.get("id").and_then(|v| v.as_str()) {
            Some(dl_id) => match engine.pause_download(dl_id.to_owned()).await {
                Ok(()) => NativeResponse::ok(id, serde_json::json!({})),
                Err(e) => NativeResponse::err(id, e),
            },
            None => NativeResponse::err(id, "Missing download id"),
        },
        "resume" => match payload.get("id").and_then(|v| v.as_str()) {
            Some(dl_id) => match engine.resume_download(dl_id.to_owned()).await {
                Ok(()) => NativeResponse::ok(id, serde_json::json!({})),
                Err(e) => NativeResponse::err(id, e),
            },
            None => NativeResponse::err(id, "Missing download id"),
        },
        "pause_all" => match engine.pause_all().await {
            Ok(()) => NativeResponse::ok(id, serde_json::json!({})),
            Err(e) => NativeResponse::err(id, e),
        },
        "resume_all" => match engine.resume_all().await {
            Ok(()) => NativeResponse::ok(id, serde_json::json!({})),
            Err(e) => NativeResponse::err(id, e),
        },
        "remove" => {
            let Some(dl_id) = payload.get("id").and_then(|v| v.as_str()) else {
                return NativeResponse::err(id, "Missing download id");
            };
            let delete_file = payload
                .get("deleteFile")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            match engine.remove_download(dl_id.to_owned(), delete_file).await {
                Ok(()) => NativeResponse::ok(id, serde_json::json!({})),
                Err(e) => NativeResponse::err(id, e),
            }
        }
        "open_file" => {
            let Some(dl_id) = payload.get("id").and_then(|v| v.as_str()) else {
                return NativeResponse::err(id, "Missing download id");
            };
            match engine.file_path(dl_id.to_owned(), true).await {
                Ok(path) => {
                    match tokio::task::spawn_blocking(move || crate::platform::open_file(&path))
                        .await
                    {
                        Ok(Ok(())) => NativeResponse::ok(id, serde_json::json!({})),
                        Ok(Err(e)) => NativeResponse::err(id, e),
                        Err(e) => NativeResponse::err(id, e.to_string()),
                    }
                }
                Err(e) => NativeResponse::err(id, e),
            }
        }
        "show_in_folder" => {
            let Some(dl_id) = payload.get("id").and_then(|v| v.as_str()) else {
                return NativeResponse::err(id, "Missing download id");
            };
            match engine.file_path(dl_id.to_owned(), false).await {
                Ok(path) => match tokio::task::spawn_blocking(move || {
                    crate::platform::show_in_folder(&path)
                })
                .await
                {
                    Ok(Ok(())) => NativeResponse::ok(id, serde_json::json!({})),
                    Ok(Err(e)) => NativeResponse::err(id, e),
                    Err(e) => NativeResponse::err(id, e.to_string()),
                },
                Err(e) => NativeResponse::err(id, e),
            }
        }
        "set_speed_mode" => {
            let mode: crate::engine::SpeedMode = match payload
                .get("mode")
                .cloned()
                .ok_or_else(|| "Missing speed mode".to_owned())
                .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()))
            {
                Ok(m) => m,
                Err(e) => return NativeResponse::err(id, e),
            };
            match engine.set_speed_mode(mode).await {
                Ok(()) => {
                    NativeResponse::ok(id, serde_json::json!({ "settings": {"speedMode":mode} }))
                }
                Err(e) => NativeResponse::err(id, e),
            }
        }
        other => NativeResponse::err(id, format!("Unknown operation: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_round_trip_handles_binary_control_bytes() {
        // Length 26 (0x1A) exercises Ctrl-Z in the LE length header.
        let payload = br#"{"id":1,"op":"ping","x":0}"#.to_vec();
        assert_eq!(payload.len(), 26);
        let mut buf = Vec::new();
        write_frame(&mut buf, &payload).unwrap();
        assert_eq!(&buf[..4], &[0x1A, 0x00, 0x00, 0x00]);
        let mut cursor = io::Cursor::new(buf);
        let decoded = read_frame(&mut cursor).unwrap().unwrap();
        assert_eq!(decoded, payload);
        assert!(read_frame(&mut cursor).unwrap().is_none());
    }

    #[test]
    fn extension_id_validation_accepts_chromium_ids_only() {
        assert!(is_valid_extension_id(EXTENSION_ID));
        assert!(!is_valid_extension_id("too-short"));
        assert!(!is_valid_extension_id("obiabnhgpjjgdpiihpedpiedoockglmz"));
        assert!(!is_valid_extension_id("OBIABNHGPJJGDPIIHPEDPIEDOOCKGLMI"));
    }

    #[test]
    fn detects_how_chromium_launches_the_host() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(is_native_host_invocation(&args(&[
            "bdm.exe",
            "chrome-extension://obiabnhgpjjgdpiihpedpiedoockglmi/",
            "--parent-window=0",
        ])));
        assert!(is_native_host_invocation(&args(&[
            "bdm.exe",
            "--native-host"
        ])));
        assert!(!is_native_host_invocation(&args(&["bdm.exe"])));
        // The program path itself never counts, even if it looks like a URL.
        assert!(!is_native_host_invocation(&args(&[
            "chrome-extension://x/"
        ])));
    }

    #[test]
    fn manifest_includes_pinned_and_custom_origins() {
        let custom = normalize_custom_ids(&[
            "abcdefghijklmnopabcdefghijklmnop".into(),
            EXTENSION_ID.into(),
            "  ".into(),
        ])
        .unwrap();
        assert_eq!(custom, vec!["abcdefghijklmnopabcdefghijklmnop"]);
        let json = build_manifest_json(Path::new(r"C:\test\bdm.exe"), &custom).unwrap();
        let val: serde_json::Value = serde_json::from_str(&json).unwrap();
        let origins = val["allowed_origins"].as_array().unwrap();
        assert_eq!(origins.len(), 2);
        assert_eq!(origins[0], format!("chrome-extension://{EXTENSION_ID}/"));
        assert_eq!(
            origins[1],
            "chrome-extension://abcdefghijklmnopabcdefghijklmnop/"
        );
    }

    #[test]
    fn extracts_complete_extension_bundle() {
        let dir = tempfile::tempdir().unwrap();
        let out = extract_extension_bundle(dir.path()).unwrap();
        assert!(out.join("manifest.json").is_file());
        assert!(out.join("background.js").is_file());
        assert!(out.join("bypass.js").is_file());
        let firefox = firefox_dir(dir.path());
        assert!(firefox.join("bypass.js").is_file());
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(firefox.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(
            manifest["browser_specific_settings"]["gecko"]["id"],
            FIREFOX_ID
        );
        assert!(is_native_host_invocation(&[
            "bdm.exe".into(),
            "firefox.json".into(),
            FIREFOX_ID.into()
        ]));
        assert!(out.join("popup.html").is_file());
        assert!(out.join("popup.css").is_file());
        assert!(out.join("popup.js").is_file());
        assert!(out.join("icons/icon16.png").is_file());
        assert!(out.join("icons/icon128.png").is_file());
        assert!(out.join("fonts/inter-latin.woff2").is_file());
    }
}
