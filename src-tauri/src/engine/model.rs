use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, time::SystemTime};

pub type Headers = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadStatus {
    Queued,
    Probing,
    Downloading,
    Paused,
    Verifying,
    Completed,
    Error,
    NeedsRefresh,
}

impl DownloadStatus {
    pub(super) fn running(self) -> bool {
        matches!(self, Self::Probing | Self::Downloading | Self::Verifying)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    Low,
    Normal,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Video,
    Audio,
    Archive,
    Program,
    Document,
    Image,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeedMode {
    Low,
    Medium,
    High,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DownloadKind {
    #[default]
    Http,
    Media,
    Torrent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    #[serde(default)]
    pub kind: DownloadKind,
    pub id: String,
    pub url: String,
    pub final_url: Option<String>,
    pub file_name: String,
    pub save_dir: String,
    pub total_bytes: Option<u64>,
    pub downloaded_bytes: u64,
    pub status: DownloadStatus,
    pub error: Option<String>,
    pub http_status: Option<u16>,
    pub speed_bps: u64,
    #[serde(default, skip_deserializing)]
    pub upload_speed_bps: u64,
    #[serde(default)]
    pub uploaded_bytes: u64,
    #[serde(default, skip_deserializing)]
    pub seeding: bool,
    pub eta_secs: Option<u64>,
    pub connections: u32,
    pub resumable: bool,
    pub priority: Priority,
    pub category: Category,
    pub added_at: u64,
    pub completed_at: Option<u64>,
    pub web_page: Option<String>,
    pub speed_limit_bps: Option<u64>,
    #[serde(default)]
    pub fragments_done: u32,
    pub fragment_count: Option<u32>,
    pub expected_checksum: Option<String>,
    pub checksum: Option<String>,
    pub server_checksum: Option<String>,
    pub retry_at: Option<u64>,
    #[serde(default)]
    pub retry_count: u32,
}

impl Download {
    pub fn checksum_warning(&self) -> bool {
        self.checksum.as_ref().is_some_and(|actual| {
            self.expected_checksum
                .as_ref()
                .or(self.server_checksum.as_ref())
                .is_some_and(|expected| expected != actual)
        })
    }

    pub(super) fn path(&self) -> PathBuf {
        PathBuf::from(&self.save_dir).join(&self.file_name)
    }

    pub(super) fn part(&self) -> PathBuf {
        PathBuf::from(&self.save_dir).join(format!("{}.part", self.file_name))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressUpdate {
    pub id: String,
    pub upload_speed_bps: u64,
    pub uploaded_bytes: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub speed_bps: u64,
    pub eta_secs: Option<u64>,
    pub connections: u32,
    pub status: DownloadStatus,
}

impl From<&Download> for ProgressUpdate {
    fn from(d: &Download) -> Self {
        Self {
            id: d.id.clone(),
            upload_speed_bps: d.upload_speed_bps,
            uploaded_bytes: d.uploaded_bytes,
            downloaded_bytes: d.downloaded_bytes,
            total_bytes: d.total_bytes,
            speed_bps: d.speed_bps,
            eta_secs: d.eta_secs,
            connections: d.connections,
            status: d.status,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EngineEvent {
    SettingsChanged {
        settings: Settings,
    },
    Snapshot {
        downloads: Vec<Download>,
    },
    Progress {
        updates: Vec<ProgressUpdate>,
        global_down_bps: u64,
        global_up_bps: u64,
    },
    Added {
        download: Download,
    },
    Updated {
        download: Download,
    },
    Removed {
        id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SegmentState {
    Active,
    Idle,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub index: u32,
    pub start: u64,
    pub end: u64,
    pub downloaded: u64,
    pub state: SegmentState,
    pub speed_bps: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Connecting,
    Active,
    Idle,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: u32,
    pub host: String,
    pub remote_addr: Option<String>,
    pub speed_bps: u64,
    pub bytes: u64,
    pub state: ConnectionState,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadDetail {
    pub download: Download,
    pub segments: Vec<Segment>,
    pub connections: Vec<Connection>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub url: String,
    pub final_url: String,
    pub file_name: String,
    pub total_bytes: Option<u64>,
    pub resumable: bool,
    pub mime: Option<String>,
    pub category: Category,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddDownloadRequest {
    #[serde(default)]
    pub kind: DownloadKind,
    pub url: String,
    pub file_name: Option<String>,
    pub save_dir: Option<String>,
    pub headers: Option<Headers>,
    pub referrer: Option<String>,
    pub start_paused: bool,
    pub priority: Priority,
    pub connections: Option<u32>,
    pub speed_limit_bps: Option<u64>,
    pub expected_checksum: Option<String>,
}

impl AddDownloadRequest {
    pub fn link(url: &str) -> Self {
        Self {
            kind: DownloadKind::Http,
            url: url.to_owned(),
            file_name: None,
            save_dir: None,
            headers: None,
            referrer: None,
            start_paused: false,
            priority: Priority::Normal,
            connections: None,
            speed_limit_bps: None,
            expected_checksum: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub download_dir: String,
    pub max_concurrent: u32,
    pub max_connections_per_download: u32,
    pub speed_limit_enabled: bool,
    pub speed_limit_bps: Option<u64>,
    pub speed_mode: SpeedMode,
    pub prevent_sleep: bool,
    pub start_with_windows: bool,
    pub check_updates: bool,
    pub close_to_tray: bool,
    pub notifications: bool,
    pub monitor_clipboard: bool,
    pub category_dirs: BTreeMap<Category, String>,
    pub max_retries: u32,
    pub schedule: Option<super::Schedule>,
    pub allow_torrents: bool,
    pub seed_torrents: bool,
    pub torrent_upload_bps: Option<u32>,
    pub media_height: Option<u32>,
}

impl Default for Settings {
    fn default() -> Self {
        let dir = dirs::download_dir()
            .or_else(|| dirs::home_dir().map(|d| d.join("Downloads")))
            .unwrap_or_else(std::env::temp_dir);
        Self {
            download_dir: dir.to_string_lossy().into_owned(),
            max_concurrent: 3,
            max_connections_per_download: 8,
            speed_limit_enabled: false,
            // The status-bar switch can be enabled before opening Settings.
            speed_limit_bps: Some(20 * 1024 * 1024),
            speed_mode: SpeedMode::High,
            prevent_sleep: true,
            start_with_windows: false,
            check_updates: false,
            close_to_tray: true,
            notifications: true,
            monitor_clipboard: false,
            category_dirs: BTreeMap::new(),
            max_retries: 6,
            schedule: None,
            allow_torrents: false,
            seed_torrents: false,
            torrent_upload_bps: None,
            media_height: None,
        }
    }
}

impl Settings {
    pub(super) fn validate(mut self) -> Result<Self, String> {
        if !std::path::Path::new(&self.download_dir).is_absolute() {
            return Err("Choose an absolute download folder.".into());
        }
        self.max_concurrent = self.max_concurrent.clamp(1, 32);
        if let Some(schedule) = self.schedule {
            schedule.validate()?;
        }
        self.max_retries = self.max_retries.min(6);
        self.torrent_upload_bps = self
            .torrent_upload_bps
            .filter(|n| *n > 0)
            .map(|n| n.clamp(32 * 1024, 1024 * 1024));
        if !self.allow_torrents {
            self.torrent_upload_bps = None;
        }
        if self.torrent_upload_bps.is_none() {
            self.seed_torrents = false;
        }
        if let Some(h) = self.media_height
            && !matches!(h, 480 | 720 | 1080 | 1440 | 2160)
        {
            return Err("Choose a supported video resolution.".into());
        }
        if self
            .category_dirs
            .values()
            .any(|dir| !std::path::Path::new(dir).is_absolute())
        {
            return Err("Choose an absolute folder for each category.".into());
        }
        self.max_connections_per_download = self.max_connections_per_download.clamp(1, 16);
        if self.speed_limit_enabled && self.speed_limit_bps.unwrap_or_default() == 0 {
            return Err("Enter a positive speed limit in bytes per second.".into());
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiInfo {
    pub connected: bool,
    pub ssid: Option<String>,
    pub phy: Option<String>,
    pub band: Option<String>,
    pub signal_quality: Option<u32>,
    pub rssi_dbm: Option<i32>,
    pub rx_rate_mbps: Option<f64>,
    pub tx_rate_mbps: Option<f64>,
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
