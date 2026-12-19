# IPC contract — UI ⇄ engine

Single source of truth between the **frontend** (`src/`, React + Vite, owned by the UI) and the
**backend** (`src-tauri/`, Rust + Tauri 2, owned by the engine). The TypeScript mirror lives in
`src/lib/types.ts`. If either side needs a change, update this file **and** `src/lib/types.ts` together.

## Project layout & tooling

| Path | Owner | Notes |
|---|---|---|
| `package.json`, `vite.config.ts`, `index.html`, `src/` | UI | npm. Vite dev server on **http://localhost:1420** (strictPort). Builds to `dist/`. |
| `src-tauri/` | Engine | Tauri 2 app. `tauri.conf.json`: `devUrl` = `http://localhost:1420`, `frontendDist` = `../dist`, `beforeDevCommand` = `npm run dev`, `beforeBuildCommand` = `npm run build`. |
| `docs/` | shared | |

Window: product name **Better Download Manager**, identifier `dev.bdm.app`, 1180×740, min 860×560,
`decorations: false` (the UI draws its own title bar and calls `startDragging`, `minimize`,
`toggleMaximize`, `close`), `backgroundColor` `#0A0A0B`, `visible: false` — the UI calls
`getCurrentWindow().show()` after first paint (avoids the white flash). Capabilities must allow
`core:default`, `core:window:allow-start-dragging`, `core:window:allow-minimize`,
`core:window:allow-toggle-maximize`, `core:window:allow-close`, `core:window:allow-show`,
`core:window:allow-set-focus`, `core:window:allow-set-progress-bar`, and `dialog:default`
(tauri-plugin-dialog, used by the UI to pick a folder).

## Serialization rules

- Structs: `#[serde(rename_all = "camelCase")]`.
- Plain enums: `#[serde(rename_all = "snake_case")]`.
- Event enum: `#[serde(tag = "type", rename_all = "camelCase")]`.
- Bytes/sizes are `u64` → JS `number`. Timestamps are **Unix milliseconds** (`u64`).
- Optional values serialize as `null` (not omitted).
- Command args: Tauri converts camelCase JS keys to snake_case Rust params (default behaviour).
- Errors: commands return `Result<T, String>`; the UI shows the string.

## Types

```ts
type DownloadStatus =
  | "queued" | "probing" | "downloading" | "paused" | "verifying"
  | "completed" | "error" | "needs_refresh"; // needs_refresh = link expired (403/410 on resume)

type Priority = "low" | "normal" | "high";
type Category = "video" | "audio" | "archive" | "program" | "document" | "image" | "other";
type SpeedMode = "low" | "medium" | "high"; // low = 25% of limit-free, medium = 60%, high = unlimited (unless limiter)

interface Download {
  id: string;                 // uuid
  url: string;                // original URL (kept for refresh)
  finalUrl: string | null;    // after redirects
  fileName: string;
  saveDir: string;            // directory
  totalBytes: number | null;  // null = unknown
  downloadedBytes: number;
  status: DownloadStatus;
  error: string | null;       // human message, e.g. "HTTP 403 Forbidden"
  httpStatus: number | null;
  speedBps: number;           // smoothed (EWMA) bytes/sec
  etaSecs: number | null;
  connections: number;        // currently active connections
  resumable: boolean;         // server supports ranges
  priority: Priority;
  category: Category;         // derived from extension/MIME
  addedAt: number;            // unix ms
  completedAt: number | null;
  webPage: string | null;     // referrer / page the link came from
}

interface ProgressUpdate {
  id: string;
  downloadedBytes: number;
  totalBytes: number | null;
  speedBps: number;
  etaSecs: number | null;
  connections: number;
  status: DownloadStatus;
}

type EngineEvent =
  | { type: "snapshot"; downloads: Download[] }               // sent first on subscribe
  | { type: "progress"; updates: ProgressUpdate[]; globalDownBps: number; globalUpBps: number } // every ~100 ms, only changed downloads (may be empty, global speeds always present)
  | { type: "added"; download: Download }
  | { type: "updated"; download: Download }                    // any non-progress change (status, error, name…)
  | { type: "removed"; id: string };

interface Segment {
  index: number;
  start: number;              // inclusive byte offset
  end: number;                // inclusive byte offset
  downloaded: number;         // bytes written within this segment
  state: "active" | "idle" | "done" | "failed";
  speedBps: number;
}

interface Connection {
  id: number;
  host: string;
  remoteAddr: string | null;  // "1.2.3.4:443"
  speedBps: number;
  bytes: number;
  state: "connecting" | "active" | "idle" | "failed";
}

interface DownloadDetail {
  download: Download;
  segments: Segment[];
  connections: Connection[];
}

interface ProbeResult {
  url: string;
  finalUrl: string;
  fileName: string;           // from Content-Disposition or URL
  totalBytes: number | null;
  resumable: boolean;
  mime: string | null;
  category: Category;
}

interface AddDownloadRequest {
  url: string;
  fileName: string | null;    // null = use probed name
  saveDir: string | null;     // null = settings.downloadDir
  headers: Record<string, string> | null;
  referrer: string | null;
  startPaused: boolean;
  priority: Priority;
  connections: number | null; // null = settings default
}

interface Settings {
  downloadDir: string;
  maxConcurrent: number;            // default 3
  maxConnectionsPerDownload: number; // default 8, max 16
  speedLimitEnabled: boolean;
  speedLimitBps: number | null;     // global limit when enabled
  speedMode: SpeedMode;
  preventSleep: boolean;            // SetThreadExecutionState while downloading
  startWithWindows: boolean;
}

interface WifiInfo {
  connected: boolean;
  ssid: string | null;
  phy: string | null;               // "Wi-Fi 6", "Wi-Fi 7", ...
  band: "2.4" | "5" | "6" | null;   // GHz
  signalQuality: number | null;     // 0..100
  rssiDbm: number | null;
  rxRateMbps: number | null;
  txRateMbps: number | null;
}
```

## Commands (`invoke(name, args)`)

| Command | Args | Returns |
|---|---|---|
| `subscribe_events` | `{ onEvent: Channel<EngineEvent> }` | `()` — engine immediately sends `snapshot`, then streams. Multiple subscribers allowed (UI reload). |
| `list_downloads` | – | `Download[]` |
| `probe_url` | `{ url: string, headers: Record<string,string> \| null }` | `ProbeResult` |
| `add_download` | `{ request: AddDownloadRequest }` | `Download` |
| `pause_download` | `{ id }` | `()` |
| `resume_download` | `{ id }` | `()` (also used as "retry") |
| `remove_download` | `{ id, deleteFile: boolean }` | `()` |
| `refresh_url` | `{ id, url: string }` | `()` — swap in a fresh link for a `needs_refresh` download, keep progress if size/ETag match |
| `pause_all` / `resume_all` | – | `()` |
| `set_priority` | `{ id, priority: Priority }` | `()` |
| `get_download_detail` | `{ id }` | `DownloadDetail` (UI polls ~4 Hz while the detail panel is open) |
| `open_file` | `{ id }` | `()` |
| `show_in_folder` | `{ id }` | `()` (explorer `/select,`) |
| `get_settings` | – | `Settings` |
| `update_settings` | `{ settings: Settings }` | `Settings` |
| `get_wifi_info` | – | `WifiInfo \| null` (null when not on Wi-Fi / not Windows) |
| `get_extension_status` | – | `ExtensionStatus` |
| `setup_extension` | `{ customExtensionIds?: string[] \| null }` | `ExtensionStatus` |
| `remove_extension_registration` | – | `ExtensionStatus` |
| `open_extension_folder` | – | `()` |
| `open_browser_extensions_page` | `{ browser: string }` | `()` (opens e.g. `edge://extensions` in that browser) |

## Browser extension types & native messaging

```ts
interface BrowserStatus {
  key: string;                // "chrome" | "edge" | "brave" | "vivaldi" | "opera"
  name: string;
  detected: boolean;          // installed on this PC (App Paths)
  registered: boolean;
  extensionsUrl: string;      // e.g. "chrome://extensions"
}

interface ExtensionStatus {
  installed: boolean;         // extension files extracted & ≥1 browser registered
  connected: boolean;         // extension sent a message over the pipe within 45 s
  lastSeenMs: number | null;
  lastExtensionId: string | null;
  extensionDir: string;       // %APPDATA%\dev.bdm.app\extension
  manifestPath: string;       // %APPDATA%\dev.bdm.app\native-host\dev.bdm.app.json
  extensionId: string;        // pinned Chromium ID for the bundled MV3 extension
  customExtensionIds: string[];
  hostName: string;           // "dev.bdm.app"
  browsers: BrowserStatus[];
}
```

The extension (`extension/`) uses Chromium Native Messaging (`dev.bdm.app`). The host manifest points straight at `better-download-manager.exe`; when Chromium starts it with a `chrome-extension://…` argument it runs as the host instead of opening a window. The host forwards 4-byte LE length-prefixed JSON requests over a per-user Windows named pipe (`PIPE_REJECT_REMOTE_CLIENTS`) to the running desktop app. No localhost TCP port is opened.

The UI also runs in a plain browser with a mock engine (`src/lib/mock.ts`) when `window.__TAURI_INTERNALS__` is absent, so the frontend can be built and previewed without the backend.
