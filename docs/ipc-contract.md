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
`window_ready` after first paint so minimized launches remain hidden. Capabilities must allow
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

[The TypeScript declarations](../src/lib/types.ts) mirror the engine types. [The adapter](../src/lib/api.ts) maps the UI to the native commands. The optional fields in the UI accommodate old profiles and the simulated engine.

- `Download.kind` selects `http`, `media` or `torrent`. A missing kind defaults to HTTP. The fields `fragmentsDone` and `fragmentCount` report video progress. Torrent jobs report `uploadedBytes`, `uploadSpeedBps` and `seeding`.
- `retryAt` is a Unix timestamp in milliseconds. An item waiting for an automatic retry remains queued and consumes no transfer slot. `retryCount` counts job retries.
- `expectedChecksum` is supplied by the user, `serverChecksum` by the server. `checksum` holds the calculated hex value. SHA-256 and SHA-512 use 64 and 128 digits respectively. The user value takes precedence.
- `speedLimitBps` is nullable and measured in bytes per second. A torrent file limit must allow a 16 KiB block per second.
- `schedule` is null or a daily local-time window. The inclusive start and exclusive stop are different minute offsets from midnight. An earlier stop denotes an overnight window. `wake` requests an OS wake timer.
- `subscribe_events` starts with a snapshot. The engine sends added, updated, removed and settingsChanged events, plus progress batches approximately every 100 ms. The UI tracks full records by ID and overlays partial updates. Native events `clipboard-offer` and `power-error` are separate string notifications.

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
| `set_file_limit` | `{ id, rate: number \| null }` in bytes per second | `()` |
| `verify_download` | `{ id, expected: string }` | Lowercase hex digest on match. A mismatch saves the warning and rejects the call. |
| `get_tool_status` | – | `ToolStatus` |
| `window_ready` / `quit_app` | – | `()` |
| `arm_power` | `{ action: "sleep" \| "shutdown" \| null }` | `()`. Null cancels. A new action requires confirmation. |
| `power_status` | – | `{ action, seconds }` with nullable fields |
| `form_transfers` | – | `{ token, name, received, total, status }[]` |
| `update_support` / `check_update` | – | `boolean` / `string \| null` |
| `install_update` | `{ version: string }` | `()` |
| `open_releases` | – | `()` |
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
| `open_extension_folder` | `{ firefox?: boolean }` | `()` |
| `open_browser_extensions_page` | `{ browser: string }` | `()` (opens e.g. `edge://extensions` in that browser) |

## Browser extension and native messaging

The connector uses the current executable as a native host. Chromium supplies a caller origin and Firefox supplies a manifest path and add-on ID. Framed JSON uses a four-byte little-endian length. The host forwards requests through a Windows pipe scoped to the user and portable profile. Remote pipe clients are rejected.

`get_state` sends a limited view of up to 150 jobs, with no local paths or session headers. An expired job can include the origin for matching. `refresh_source` returns its page or download URL only on an explicit refresh request. A browser-owned form download uses `browser_start` and `browser_progress` to send a random token, basename, byte counts and status. The desktop expires these entries after 15 seconds without an update. See the [privacy guide](extension-privacy.md).

The UI also runs in a plain browser with a mock engine (`src/lib/mock.ts`) when `window.__TAURI_INTERNALS__` is absent, so the frontend can be built and previewed without the backend.
