use super::{Download, DownloadCookie, Headers, Settings, http::Validators, live::Span};
use crate::platform;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    path::Path,
    time::Duration,
};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct TorrentFile {
    pub path: std::path::PathBuf,
    pub len: u64,
    pub id: String,
}

// This is the durable view. Live values are overlaid only for IPC. A priority
// change, for example, must never save a received-but-unflushed byte count.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Record {
    pub download: Download,
    pub validators: Validators,
    // Preserve the base name when a collision changes the reserved name.
    pub preferred_name: Option<String>,
    #[serde(default)]
    pub auto_folder: bool,
    #[serde(default)]
    pub torrent_hash: Option<String>,
    #[serde(default)]
    pub torrent_files: Vec<TorrentFile>,
    #[serde(default)]
    pub media_height: Option<u32>,
    #[serde(default)]
    pub media_tracks: Vec<super::media::Cache>,
    pub connections: Option<u32>,
    pub file_id: Option<String>,
    pub pending_name: Option<String>,
    #[serde(skip)]
    pub spans: Vec<Span>,
    #[serde(skip)]
    pub protected_headers: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum Session {
    Legacy(Headers),
    Browser {
        headers: Headers,
        cookies: Vec<DownloadCookie>,
    },
}

impl Record {
    pub fn session(&self) -> Result<(Headers, Vec<DownloadCookie>), String> {
        if self.protected_headers.is_empty() {
            return Ok(Default::default());
        }
        let bytes = platform::protect_header_bytes(&self.protected_headers, false)
            .map_err(|e| format!("Could not read saved request headers: {e}"))?;
        Ok(match serde_json::from_slice(&bytes).map_err(db_error)? {
            Session::Legacy(headers) => (headers, Vec::new()),
            Session::Browser { headers, cookies } => (headers, cookies),
        })
    }

    pub fn set_progress(&mut self, spans: Vec<Span>) {
        self.download.downloaded_bytes = spans.iter().map(|s| s.written).sum();
        self.spans = spans;
    }

    pub fn complete_layout(&self, total: u64) -> bool {
        self.download.total_bytes == Some(total)
            && self.download.downloaded_bytes == total
            && super::live::valid_layout(&self.spans, total)
            && self.spans.iter().all(Span::complete)
    }
}

pub(super) fn seal_headers(
    input: Option<&Headers>,
    cookies: Vec<DownloadCookie>,
) -> Result<Vec<u8>, String> {
    let headers = input.cloned().unwrap_or_default();
    if headers.is_empty() && cookies.is_empty() {
        return Ok(Vec::new());
    }
    let bytes = serde_json::to_vec(&Session::Browser { headers, cookies }).map_err(db_error)?;
    platform::protect_header_bytes(&bytes, true)
        .map_err(|e| format!("Could not protect request headers: {e}"))
}

fn db_error(e: impl std::fmt::Display) -> String {
    format!("Download database: {e}")
}

pub(super) struct Store {
    db: Connection,
    _lock: File,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(dir).map_err(db_error)?;
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("engine.lock"))
            .map_err(db_error)?;
        lock.try_lock()
            .map_err(|_| "Another download manager is already using this data folder.")?;
        let db = Connection::open(dir.join("downloads.sqlite3")).map_err(db_error)?;
        db.busy_timeout(Duration::from_secs(5)).map_err(db_error)?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = FULL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS settings (
               id INTEGER PRIMARY KEY CHECK(id = 1), data TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS downloads (
               id TEXT PRIMARY KEY, data TEXT NOT NULL, headers BLOB NOT NULL
             );
             CREATE TABLE IF NOT EXISTS segments (
               download_id TEXT NOT NULL REFERENCES downloads(id) ON DELETE CASCADE,
               start INTEGER NOT NULL CHECK(start >= 0),
               end_exclusive INTEGER,
               written INTEGER NOT NULL CHECK(written >= 0),
               PRIMARY KEY(download_id, start)
             );",
        )
        .map_err(db_error)?;
        Ok(Self { db, _lock: lock })
    }

    pub fn settings(&self) -> Result<Settings, String> {
        let json: Option<String> = self
            .db
            .query_row("SELECT data FROM settings WHERE id=1", [], |row| row.get(0))
            .optional()
            .map_err(db_error)?;
        json.map(|s| serde_json::from_str(&s).map_err(db_error))
            .transpose()
            .map(Option::unwrap_or_default)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), String> {
        let data = serde_json::to_string(settings).map_err(db_error)?;
        self.db
            .execute(
                "INSERT OR REPLACE INTO settings (id, data) VALUES (1, ?)",
                [data],
            )
            .map_err(db_error)?;
        Ok(())
    }

    pub fn load(&self) -> Result<Vec<Record>, String> {
        let mut downloads = self
            .db
            .prepare("SELECT data, headers FROM downloads ORDER BY rowid")
            .map_err(db_error)?;
        let mut parts = self.db.prepare("SELECT start, end_exclusive, written FROM segments WHERE download_id=? ORDER BY start").map_err(db_error)?;
        let rows = downloads
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
            })
            .map_err(db_error)?;
        let mut result = Vec::new();
        for row in rows {
            let (json, headers) = row.map_err(db_error)?;
            let mut record: Record = serde_json::from_str(&json).map_err(db_error)?;
            record.protected_headers = headers;
            record.spans = parts
                .query_map([&record.download.id], |row| {
                    Ok(Span {
                        start: row.get(0)?,
                        end: row.get(1)?,
                        written: row.get(2)?,
                    })
                })
                .map_err(db_error)?
                .collect::<rusqlite::Result<_>>()
                .map_err(db_error)?;
            result.push(record);
        }
        Ok(result)
    }

    pub fn save(&mut self, record: &Record) -> Result<(), String> {
        let json = serde_json::to_string(record).map_err(db_error)?;
        let id = &record.download.id;
        let tx = self.db.transaction().map_err(db_error)?;
        tx.execute(
            "INSERT INTO downloads (id, data, headers) VALUES (?, ?, ?)
                    ON CONFLICT(id) DO UPDATE SET data=excluded.data, headers=excluded.headers",
            params![id, json, record.protected_headers],
        )
        .map_err(db_error)?;
        tx.execute("DELETE FROM segments WHERE download_id=?", [id])
            .map_err(db_error)?;
        {
            let mut insert = tx.prepare_cached("INSERT INTO segments (download_id, start, end_exclusive, written) VALUES (?, ?, ?, ?)").map_err(db_error)?;
            for span in &record.spans {
                insert
                    .execute(params![id, span.start, span.end, span.written])
                    .map_err(db_error)?;
            }
        }
        tx.commit().map_err(db_error)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        self.db
            .execute("DELETE FROM downloads WHERE id=?", [id])
            .map_err(db_error)?;
        Ok(())
    }
}
