# Better Download Manager backend

## Run on Windows

Use the stable Rust MSVC toolchain, Visual Studio C++ build tools and Windows SDK, WebView2, Node and npm. From the repository root, install the frontend dependencies once and start the desktop app.

```powershell
npm ci
npm run tauri -- dev
```

Tauri starts Vite on `http://localhost:1420`. The main window starts hidden with a dark background. After the first paint the UI signals `window_ready`. The app stays hidden on a minimized launch when the tray is available. The folder picker uses the Tauri dialog plugin. A plain Vite browser tab uses the frontend mock.

For the complete desktop build, run `npm run tauri -- build` from the repository root. To build only the native executable against an existing Vite build, run `cargo build --locked --release --features custom-protocol` in `src-tauri`. The executable is `src-tauri/target/release/better-download-manager.exe`. The release build used the real frontend assets. No placeholder frontend files were needed.

## Verification

Run these commands in `src-tauri`.

```powershell
cargo build --locked
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked --no-default-features
cargo test --locked --features ipc-tests
```

The headless build leaves Tauri and its build script out. The optional IPC test uses Tauri's mock runtime to exercise the production handler, JS argument names, nulls, error strings, channel IDs and events. It does not open a window. All HTTP fixtures listen on loopback. The tests create disposable profiles under the Cargo target directory.

The integration suite checks SHA-256 file equality, independent connections, work stealing, throttled ramp-up, stalled sockets, interrupted bodies, HTTP errors and backoff, redirects, conditional resume, changed validators and sizes, queue ordering, the shared limiter, event delivery, file collisions, and deletion. Windows checks include a real sharing violation, long Unicode paths and the Zone.Identifier stream. A child process exits during a transfer so the parent can compare each committed span with disk bytes before resuming. There are also tests for a failed SQLite update during shutdown and a crash between rename and completion.

## Engine design

- `src/desktop.rs` is the Tauri adapter. The commands, argument casing and event shapes follow [the IPC contract](ipc-contract.md).
- `src/engine/manager.rs` owns the queue, SQLite connection, subscriber list and 100 ms sampler on one scheduler thread. Priority is high, normal, low, then oldest first. Commands wait for the writer on pause, removal and shutdown. The scheduler also sets and clears the Windows sleep request on the same thread.
- `http.rs` uses reqwest with rustls, HTTP/1.1 and HTTP/2, identity encoding and at most ten redirects. A one-byte GET probes range support. A full response to that probe is consumed directly when a transfer starts. Cross-origin redirects discard caller-supplied headers. `hosts.rs` shares host admission and Retry-After deadlines, halves the limit on overload and increases it gradually on recovery.
- `live.rs`, `workers.rs` and `transfer.rs` separate the atomic counters from the persisted state. Each slot gets an independent client pool. Transfers begin with two slots, or four for files of at least 64 MiB, subject to size and user limits. One-second throughput trials require over 7% improvement. An idle worker can claim an aligned tail of the largest remaining range. The existing worker and the splitter reserve from the same atomic count. The minimum split is 1 MiB on each side. Slow sockets can be replaced after four seconds below a quarter of the median.
- `disk.rs` sends at most 48 chunks of up to 128 KiB to a single blocking writer per file. It coalesces positioned writes in reusable buffers of about 1 MiB. On Windows, files of at least 5 MiB first try sparse allocation and then set EOF. Smaller files and unsupported filesystems use the contiguous allocation path. Sparse files can still run out of disk space during a transfer. Every two seconds and at stop, it writes pending blocks and calls `sync_all` before `store.rs` commits the segment map in SQLite WAL mode. A changed file invalidates the old checkpoint before truncation. Finalization checks full range coverage and length, records the intended filename, renames without overwriting, and adds Mark-of-the-Web where named streams are supported.
- `src/platform/` contains Windows file, power, shell, startup, credential protection and WLAN calls. Network buffer sizes and system TCP settings are left alone. Enabling Start with Windows changes only this app's per-user Run value.

## UI and recovery behavior

- Ordinary downloads accept HTTP and HTTPS. Explicit torrent jobs can also use local torrent files or v1 magnets. The Add sheet can reuse its most recent public probe for display for up to a minute. A paused addition makes no transfer request. Starting or resuming always probes again.
- Subscribe via `onEvent`. Each channel receives a snapshot first, followed by discrete changes and batched progress. A reload retires channels from the previous page. Empty progress batches still carry global speeds. `globalUpBps` includes uploads from peer transfers. Speeds and limits use bytes per second. ETA uses a slower moving average than speed.
- Defaults are three simultaneous downloads, eight connections per download, a ceiling of sixteen, High mode and a disabled 20 MiB/s limiter. Low and Medium use 25% and 60% of measured unrestricted throughput. Without a baseline they use the configured cap if enabled, or sample about 1.5 seconds of unrestricted traffic. The explicit cap always wins when lower.
- Data lives in Tauri's app data folder, normally `%APPDATA%\dev.bdm.app\downloads.sqlite3`. Portable builds keep the database and WebView2 profile in `data` next to the EXE. The profile lock and named pipe redirect subsequent launches to the same instance. Saved request headers use Windows DPAPI. URLs and referrers are retained for history and resume and can contain private link tokens. Treat the database and Zone.Identifier metadata accordingly.
- Interrupted jobs reopen paused. With a daily schedule, queued work survives a restart and the scheduler requeues active work during a clean exit. A `206` reports server range support. Reusing old bytes requires matching size and a strong ETag or a usable Last-Modified date. A response without a usable validator stays on one connection and restarts from zero after interruption. A `416` needs complete, flushed coverage and matching file identity and length. Preallocation by itself never qualifies. A resumed `403` or `410` retains the partial file for `refresh_url`. A link on another origin drops the previous request headers.
- `deleteFile: false` removes only history. With deletion enabled, the engine checks the stored file identity before deleting a partial or completed file. Existing names receive a numeric suffix. Opening a file requires a completed download.
- Wi-Fi returns null when disconnected or unavailable. On supported systems the [real-time WLAN query](https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ns-wlanapi-wlan_realtime_connection_quality) supplies metrics and link frequency. [Windows location privacy settings](https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes) can restrict the current-connection query, so SSID may be null. An older adapter may expose only a channel number, which makes the band an estimate.

The automated checks do not establish a speed advantage over FDM or IDM. Physical radio readings, wake, sleep, shutdown, login startup and notification delivery still require a manual Windows check. No installer signing was performed.

## Stall handling and live stats (follow-up)

- **ETA** is `remaining / slow-smoothed speed` (a second, slower speed average), not a smoothed ETA value, so it converges in a few seconds and counts down under a steady rate. It stays null for the first second and while speed is near zero.
- **Connections** report their peer address (`Response::remote_addr`), stay `active` for the whole body, and expose per-connection speed. `Download.connections` counts streaming connections.
- **Zero-progress replacement**: any active connection that receives no bytes for 3 s is reconnected on a fresh TCP connection at its actual next byte (at most 5 times per slot). This covers a *lone* stalled tail, which the median-based slow-replace rule (needs ≥ 2 connections) and splitting (needs ≥ 2 MiB left) cannot rescue; before this it waited for the 30 s read timeout. Test: `a_lone_stalled_tail_is_reconnected_long_before_the_read_timeout` (fails with the rule disabled).
- **Stalled victims can be split**: a victim at 0 B/s keeps only 20% of its remainder and the helper takes the rest.
- **Splitting pauses instead of switching off**: a declined helper or a retried range pauses speculative splits for 10 s (or the retry delay + 2 s), after which work stealing resumes.
- Debug builds log connection lifecycle events (`request`, `active`, `split`, `slow-replace`, `stall-replace`, `failed`, ramp decisions) to stderr via `transfer_log!`, visible in the `tauri dev` console.

Real-world check (Wi-Fi 5, 866 Mbps link, `proof.ovh.net/files/100Mb.dat`, 100 MiB): the engine finished in 5.7–5.9 s, peaking at ~27–31 MiB/s; a single-connection `curl` took 4.4–6.8 s (~20–24 MB/s). On this server one connection already nearly saturates the line, so parallelism mainly buys resilience, not raw speed. Run the benchmark with `cargo test --test downloads real_download -- --ignored --nocapture` (`BDM_BENCH_URL`, `BDM_BENCH_CONNECTIONS` override).
