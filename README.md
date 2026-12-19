<p align="center">
  <img src="assets/banner.png" alt="Better Download Manager: a free, fast download manager for Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/purevices/better-download-manager/releases/latest"><b>Download for Windows</b></a>
  &nbsp;·&nbsp;
  <a href="https://cdn.jsdelivr.net/gh/purevices/better-download-manager@main/assets/trailer.mp4">Trailer</a>
  &nbsp;·&nbsp;
  <a href="#highlights">Highlights</a>
  &nbsp;·&nbsp;
  <a href="#browser-extension">Extension</a>
  &nbsp;·&nbsp;
  <a href="#how-fast-is-it">Speed</a>
  &nbsp;·&nbsp;
  <a href="#build-from-source">Build</a>
</p>

<p align="center">
  <a href="https://github.com/purevices/better-download-manager/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/purevices/better-download-manager?style=flat-square&color=111&labelColor=222&label=release"></a>
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-111?style=flat-square&labelColor=222">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-111?style=flat-square&labelColor=222"></a>
</p>

---

Better Download Manager is a free, open-source download manager for Windows. It keeps the layout of Free Download Manager that people already know, with a list on top and details below. Underneath is a Rust engine that splits downloads across connections, recovers from stalls on its own, and resumes safely after a crash or an expired link. The interface is black and white, with spring animations in the style of iOS. There are no ads, no accounts and no bundled extras.

<p align="center">
  <a href="https://cdn.jsdelivr.net/gh/purevices/better-download-manager@main/assets/trailer.mp4"><img src="assets/trailer-poster.png" width="100%" alt="Watch the Better Download Manager trailer (29 seconds)"></a>
</p>

## Download

**[Get the latest release →](https://github.com/purevices/better-download-manager/releases/latest)**

| File | Use it when |
|---|---|
| `BetterDownloadManager-<version>-setup-x64.exe` | You want a normal install with a Start menu entry and an uninstaller. **Most people want this one.** |
| `BetterDownloadManager-<version>-x64.msi` | You deploy software with Group Policy or Intune. |
| `BetterDownloadManager-<version>-portable-x64.exe` | You don't want to install anything. Settings and history are kept in `%APPDATA%\dev.bdm.app`. |

The builds aren't code-signed yet, so Windows SmartScreen will say *"Windows protected your PC"*. Click **More info → Run anyway**. If you'd like to verify the file first, compare it with `SHA256SUMS.txt` on the release page:

```powershell
Get-FileHash .\BetterDownloadManager-*-setup-x64.exe -Algorithm SHA256
```

## Highlights

![Main window](assets/screenshot-main.png)

**Engine**

- **Adaptive segmentation.** A download starts on two connections. The engine adds more only while each new one still raises throughput by more than 7%, up to 16. When a connection finishes, it takes over half of the largest remaining piece, so the last few percent don't crawl along on a single connection.
- **Stall recovery.** A connection that sends nothing for 3 seconds is dropped and reopened on a fresh TCP connection, starting from the exact byte it stopped at. Connections running at under a quarter of the median speed are replaced the same way.
- **Crash-safe resume.** Data reaches the disk before progress is saved to SQLite (WAL), so saved progress never claims bytes that aren't there. On resume the engine sends `If-Range` and checks the server's ETag or Last-Modified date, so it never splices together two versions of a file.
- **Expired links keep their progress.** If the server answers 403 or 410 on resume, the row shows *Link expired*. Paste a fresh link and the download picks up where it stopped.

**Windows**

- Files are preallocated without admin rights, given Mark-of-the-Web like a browser download, and renamed `file (1).ext` instead of overwriting an existing file.
- The PC is kept awake only while something is downloading. The app opts out of Efficiency mode throttling, and progress shows on the taskbar button.
- **Wi-Fi diagnostics.** The Connections tab reads your live Wi-Fi link (standard, band, signal in dBm, link rate) and tells you whether the bottleneck is your Wi-Fi, the server or your internet plan.

**Interface**

- Every number rolls and every bar eases with springs. Reduced-motion settings are respected.
- The list is virtualized, so thousands of downloads scroll smoothly.
- Paste a link anywhere, or drop one onto the window, to add it.
- Priorities, a limit on downloads at once, a global speed limit and Low/Medium/High speed modes.

<p align="center">
  <img src="assets/screenshot-progress.png" width="49%" alt="Progress tab with the piece map and speed graph">
  <img src="assets/screenshot-add.png" width="49%" alt="Add download sheet">
</p>

## Browser extension

The app comes with an extension for Chrome, Edge, Brave, Vivaldi and Opera. Once it's connected, downloads you start in the browser go to Better Download Manager instead, along with the site's cookies and referrer, so links that need you to be signed in still work. If the app is closed, the extension opens it.

To connect it, open **Settings → Browser extension** (the app also offers this on first launch) and follow the three steps. The app installs a small connector, shows you where to load the extension, and confirms when your browser says hello. It needs no admin rights and opens no network ports: the browser and the app talk over Chromium native messaging and a private Windows pipe.

The toolbar popup looks and works like the app. It shows live progress, pause and resume, speed modes, and lets you skip sites or let small files stay in the browser.

<p align="center">
  <img src="assets/screenshot-extension-setup.png" width="62%" alt="Connect your browser sheet with three setup steps">
  <img src="assets/screenshot-extension-popup.png" width="30%" alt="Extension popup with downloads in progress">
</p>

Until the extension is on the Chrome Web Store, it's loaded with *Developer mode → Load unpacked*. The setup sheet walks you through it.

## How fast is it?

Here's an honest answer. A download manager can't make your connection faster than it is. It can only stop the transfer from wasting it. Multiple connections help when a server limits each connection, when one route is congested, or when a connection stalls. On a fast, clean server a single connection can already fill the link.

One real test: a 100 MiB file from `proof.ovh.net` over Wi-Fi 5 with an 866 Mbps link rate.

| | Time | Peak |
|---|---|---|
| Better Download Manager | 5.7–5.9 s | ~27–31 MiB/s |
| `curl` (one connection) | 4.4–6.8 s | ~20–24 MB/s |

Better Download Manager was consistent from run to run. A single connection swung by more than two seconds. The bigger gains come on slow mirrors and flaky networks, where stall recovery turns a download that would hang at 98% into one that simply finishes. To run this test yourself, see [Build from source](#build-from-source).

**Getting more speed out of Wi-Fi.** The Connections tab shows these numbers live:

- Use 5 GHz or 6 GHz rather than 2.4 GHz, which is slower and more crowded.
- A signal weaker than about −67 dBm costs you link rate. Moving closer to the router, or clearing walls between you and it, helps more than any software can.
- If your link rate is well above your internet plan, Wi-Fi isn't your bottleneck.

## Keyboard shortcuts

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd> <kbd>N</kbd> | Add a download |
| <kbd>Ctrl</kbd> <kbd>V</kbd> | Paste a link anywhere to add it |
| <kbd>Ctrl</kbd> <kbd>F</kbd> | Search |
| <kbd>Ctrl</kbd> <kbd>D</kbd> | Show or hide the details panel |
| <kbd>Ctrl</kbd> <kbd>,</kbd> | Settings |
| <kbd>↑</kbd> <kbd>↓</kbd> | Move through the list |
| <kbd>Space</kbd> | Pause or resume the selected download |
| <kbd>Enter</kbd> | Open a completed file |
| <kbd>Ctrl</kbd> <kbd>A</kbd> | Select all |

## Build from source

You need Windows 10 or 11, Rust (MSVC toolchain), Node.js 20+ and WebView2, which comes with Windows 11.

```powershell
git clone https://github.com/purevices/better-download-manager
cd better-download-manager
npm install

npm run tauri dev      # desktop app with the real engine
npm run dev            # UI only, in a browser, with a simulated engine
npm run tauri build    # installers in src-tauri/target/release/bundle
```

Backend tests run from `src-tauri/`:

```powershell
cargo test
cargo test --test downloads real_download -- --ignored --nocapture   # the real-world benchmark above
```

### How it's built

| Layer | Tech |
|---|---|
| Shell | [Tauri 2](https://tauri.app) on WebView2 |
| Engine | Rust, tokio, reqwest (rustls, HTTP/1.1 and HTTP/2), SQLite |
| UI | React 19, [Motion](https://motion.dev) springs, NumberFlow, TanStack Virtual |

- [docs/ipc-contract.md](docs/ipc-contract.md) describes how the UI and engine talk to each other.
- [docs/backend-notes.md](docs/backend-notes.md) covers the engine's design.
- [reports/](reports/) holds the research the design is based on.

## Roadmap

- [x] Segmented engine, queue, resume, link refresh, Wi-Fi diagnostics
- [x] Browser extension for Chrome, Edge, Brave, Vivaldi and Opera
- [ ] Extension on the Chrome Web Store and Edge Add-ons, and a Firefox version
- [ ] Code-signed builds and auto-update
- [ ] Scheduler (start and stop at set times)
- [ ] HLS/DASH video streams
- [ ] Torrents

Ideas and bug reports are welcome in [Issues](https://github.com/purevices/better-download-manager/issues).

## License

[MIT](LICENSE) © 2026 purevices
