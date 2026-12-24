<p align="center">
  <img src="assets/banner.png" alt="Better Download Manager: a free, fast download manager for Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/purevices/better-download-manager/releases/latest"><b>Download for Windows</b></a>
  &nbsp;·&nbsp;
  <a href="https://purevices.github.io/better-download-manager/">Website</a>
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

Better Download Manager is a free, open-source download manager for Windows, and an alternative to Internet Download Manager (IDM). It keeps the layout of Free Download Manager that people already know, with a list on top and details below. Underneath is a Rust engine that splits downloads across connections, recovers from stalls on its own, and resumes safely after a crash or an expired link. The interface is black and white, with spring animations in the style of iOS. There are no ads, no accounts and no bundled extras.

<p align="center">
  <a href="https://cdn.jsdelivr.net/gh/purevices/better-download-manager@main/assets/trailer.mp4"><img src="assets/trailer-poster.png" width="100%" alt="Watch the Better Download Manager trailer (29 seconds)"></a>
</p>

## Download

In 0.3.1, clicking the sort, filter or main menu button a second time closes its menu. You can still switch menus with one click.

**[Get the latest release →](https://github.com/purevices/better-download-manager/releases/latest)**

| File | Use it when |
|---|---|
| `BetterDownloadManager-<version>-setup-x64.exe` | You want a normal install with a Start menu entry and an uninstaller. **Most people want this one.** |
| `BetterDownloadManager-<version>-x64.msi` | You deploy software with Group Policy or Intune. |
| `BetterDownloadManager-<version>-portable-x64.exe` | You don't want to install anything. Keep the portable filename and put the EXE in a writable folder. The profile lives in `data` beside it. |

Release builds are signed through SignPath Foundation once the project's signing is approved. Until then, and for development builds, Windows may show a SmartScreen warning. Compare the file’s SHA-256 with the `SHA256SUMS.txt` list for that release. See the [code signing policy](docs/code-signing-policy.md). Portable builds use manual updates.

```powershell
Get-FileHash .\BetterDownloadManager-*-setup-x64.exe -Algorithm SHA256
```

## Highlights

![Main window](assets/screenshot-main.png)

**Engine**

- **Adaptive segmentation.** Transfers normally start on two connections, or four for large files when allowed. The engine adds more only while each new one still raises throughput by more than 7%, up to 16. When a connection finishes, it takes over half of the largest remaining piece, so the last few percent don't crawl along on a single connection.
- **Stall recovery.** A connection that sends nothing for 3 seconds is dropped and reopened on a fresh TCP connection, starting from the exact byte it stopped at. Connections running at under a quarter of the median speed are replaced the same way.
- **Crash-safe resume.** Data reaches the disk before progress is saved to SQLite (WAL), so saved progress never claims bytes that aren't there. On resume the engine sends `If-Range` and checks the server's ETag or Last-Modified date, so it never splices together two versions of a file.
- **Expired links keep their progress.** If the server answers 403 or 410 on resume, the row shows *Link expired*. Paste a fresh link and the download picks up where it stopped.

**Windows**

- Large partial files use sparse allocation where supported. Finished files receive Mark-of-the-Web and are renamed `file (1).ext` instead of overwriting an existing file.
- The PC is kept awake only while something is downloading. The app opts out of Efficiency mode throttling, and progress shows on the taskbar button.
- **Wi-Fi diagnostics.** The Connections tab reads your live Wi-Fi link (standard, band, signal in dBm, link rate) and tells you whether the bottleneck is your Wi-Fi, the server or your internet plan.

**Interface**

- Every number rolls and every bar eases with springs. Reduced-motion settings are respected.
- The list is virtualized, so thousands of downloads scroll smoothly.
- Paste a link anywhere, or drop one onto the window, to add it.
- Priorities, category folders, simultaneous download limits, global and per-file speed limits and three speed modes.
- Choose Light, Dark, OLED or the Windows setting. The desktop interface supports English, Spanish and right-to-left Arabic.

### New in 0.3.0

- **Background downloads.** Close to the tray, start minimized with Windows and get notifications about completions, failures or expired links. Use Quit in the tray menu to exit. Clipboard offers are opt-in and require review.
- **Recovery.** A transient failure can queue up to six more attempts. Between attempts the job frees its slot and observes server retry deadlines.
- **Verification.** Paste a SHA-256 or SHA-512 checksum under Advanced. A mismatch against your value prevents publication. A differing server digest shows a warning and blocks opening through BDM. Recheck completed files in Details.
- **Scheduling.** Choose a daily window, including overnight windows. Leave BDM running in the tray. Wake timers depend on Windows power settings and hardware. Sleep and shutdown are one-time actions with a confirmation and 60-second countdown.
- **Command line.** Pass one or more quoted HTTP(S) links to the EXE. A second launch forwards links to the same profile. Use `--minimized` to start in the tray.
- **Portable use.** A `bdm.portable` file beside the application also selects a local profile. Installed data stays in `%APPDATA%\dev.bdm.app`. Downloaded files go to configured folders. Protected sessions remain tied to your Windows account.

### Optional transfer types

**Video.** Install [yt-dlp](https://github.com/yt-dlp/yt-dlp) and [FFmpeg](https://ffmpeg.org/download.html) on your PATH, or put `yt-dlp.exe` and `ffmpeg.exe` in a `tools` folder beside the EXE. Restart BDM and check Settings → Tools. Choose Video for supported on-demand HLS and DASH streams. BDM fetches pieces and FFmpeg combines tracks into MKV. Live and encrypted playlists are unsupported.

**BitTorrent.** Enable it in Settings → Tools or the Add dialog. Use a whole v1 magnet, a local `.torrent` file or an HTTP(S) torrent URL. Trackers and peers can see your IP address. Uploading and extended seeding are off by default. Sharing requires an upload cap and an unrestricted Windows network. Extended seeding stops at a 1:1 ratio or 30 minutes. You can stop sharing earlier.

<p align="center">
  <img src="assets/screenshot-progress.png" width="49%" alt="Progress tab with the piece map and speed graph">
  <img src="assets/screenshot-add.png" width="49%" alt="Add download sheet">
</p>

## Compared with IDM

| | Better Download Manager | Internet Download Manager |
|---|---|---|
| Price | Free | Paid after a 30-day trial |
| Source code | Open, MIT license | Closed |
| Several connections | Yes | Yes |
| BitTorrent | Optional | No |
| Video downloads | With yt-dlp and FFmpeg | Built in |
| Browser extension | Added by hand for now | Built in |
| History | New in 2026 | Since 1999 |

IDM is the more established choice if you mostly save video from web pages. Details are from the [IDM website](https://www.internetdownloadmanager.com/), checked in December 2026. This project is not affiliated with IDM or Tonec.

## Browser extension

Open **Settings → Browser extension** to install the per-user connector. The setup sheet supports Chrome, Edge, Brave, Vivaldi, Opera and Firefox. The extension uses native messaging and a local Windows named pipe. See the [privacy and permission guide](docs/extension-privacy.md).

Choose file patterns, URL and site exclusions, minimum size and cookie forwarding in Capture. Alt-click a direct link to bypass capture once. Form-based POST downloads stay in the browser. BDM can display progress without collecting the form body or repeating the request. Use **Files on this page** to select links, images or media.

<p align="center">
  <img src="assets/screenshot-extension-setup.png" width="62%" alt="Connect your browser sheet with three setup steps">
  <img src="assets/screenshot-extension-popup.png" width="30%" alt="Extension popup with downloads in progress">
</p>

Chromium browsers currently require **Developer mode → Load unpacked**. For Firefox development, open `about:debugging#/runtime/this-firefox` and choose **Load Temporary Add-on** with the Firefox manifest. Permanent Firefox installation requires a signed extension.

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

You need Windows 10 or 11, Rust (MSVC toolchain), Node.js 24 and WebView2, which comes with Windows 11.

```powershell
git clone https://github.com/purevices/better-download-manager
cd better-download-manager
npm ci

npm run tauri dev      # desktop app with the real engine
npm run dev            # UI only, in a browser, with a simulated engine
powershell -NoProfile -File packaging/build.ps1   # staged x64 packages
npm run package:extensions
node packaging/metadata.mjs
npx playwright install chromium
npm run test:ui
npm run test:extension
```

Backend tests run from `src-tauri/`:

```powershell
cargo test --locked --features ipc-tests
cargo test --locked --no-default-features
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
- [x] Firefox development package, daily schedule, signed-update integration and release tooling
- [x] Checksum verification, automatic retries and sparse files
- [x] Optional video downloads and BitTorrent
- [ ] Publish signed Windows releases, submit to WinGet and get browser store approval

See [release preparation](packaging/README.md) for signing requirements and local checks.

Ideas and bug reports are welcome in [Issues](https://github.com/purevices/better-download-manager/issues).

## Code signing policy

Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org). Read the full [code signing policy](docs/code-signing-policy.md), including the team roles and privacy policy.

## License

[MIT](LICENSE) © 2026 purevices
