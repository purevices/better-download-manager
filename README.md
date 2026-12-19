<img src="assets/icon.svg" width="64" height="64" alt="">

# Better Download Manager

A free, open-source download manager for Windows. It keeps the familiar Free Download Manager layout, adds a faster and more resilient engine, and gives it a calm black-and-white interface with smooth, iOS-style spring animations.

![Better Download Manager](assets/screenshot.png)

## Highlights

- **Adaptive segmented downloads.** The engine starts with two connections and adds more only while each one still raises throughput, up to 16. When a connection finishes, it takes over half of the largest remaining piece, the same approach IDM uses.
- **Stall recovery.** A connection that delivers nothing for 3 seconds is reconnected on a fresh TCP connection, picking up from its exact next byte. A stalled connection's remaining work can also be handed to a fresh one.
- **Crash-safe resume.** Data is flushed to disk before progress is saved to SQLite (WAL), so saved progress never claims bytes that aren't on disk. On resume the engine sends `If-Range` and re-checks the server's ETag or Last-Modified date, so two different versions of a file are never spliced together.
- **Expired links don't lose progress.** A 403 or 410 on resume marks the download "Link expired". Paste a fresh link and it continues from where it stopped.
- **Honest Wi-Fi diagnostics.** The Connections tab reads your live Wi-Fi link (standard, band, signal in dBm, link rate) and tells you whether Wi-Fi, the server or your internet plan is the bottleneck.
- **Windows done properly.** Files are preallocated without admin rights, marked with Mark-of-the-Web, and given a numbered name if one already exists. The PC is kept awake only while something is downloading, the app opts out of Windows background throttling, and progress shows on the taskbar.
- **Queue and limits.** Priorities, a limit on downloads at once, a global speed limiter, and Low/Medium/High speed modes.

![Progress tab](assets/screenshot-progress.png)

## Stack

| Layer | Tech |
|---|---|
| Shell | [Tauri 2](https://tauri.app) (WebView2) |
| Engine | Rust, tokio, reqwest (rustls, HTTP/1.1 + HTTP/2), SQLite |
| UI | React 19, [Motion](https://motion.dev) springs, NumberFlow, TanStack Virtual |

The UI ⇄ engine contract is documented in [docs/ipc-contract.md](docs/ipc-contract.md), and the engine design in [docs/backend-notes.md](docs/backend-notes.md). The research behind the design is in [reports/](reports/).

## Run it

Requirements: Windows 10/11, Rust (MSVC toolchain), Node.js, WebView2.

```powershell
npm install
npm run tauri dev      # desktop app with the real engine
npm run dev            # UI only, in the browser, with a simulated engine
npm run tauri build    # installer (NSIS / MSI)
```

Backend tests (run in `src-tauri/`):

```powershell
cargo test
cargo test --test downloads real_download -- --ignored --nocapture   # real-world benchmark
```

## Status

Early (v0.1). Working: the engine, queue, resume, link refresh, the full UI, and Wi-Fi diagnostics. Planned: a browser extension that captures downloads, torrents, and HLS/DASH streams. Builds are not code-signed yet, so Windows SmartScreen will warn on first run.
