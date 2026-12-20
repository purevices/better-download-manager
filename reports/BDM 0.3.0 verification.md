# Better Download Manager 0.3.0 verification

Tested on Windows x64 on 20 December 2026. The local package folder is `dist-release/0.3.0`. See the [setup instructions](../README.md) and [signing and release notes](../packaging/README.md).

## Work from the feature-gap report

| Area | Delivered | Boundaries |
|---|---|---|
| Desktop | Tray, close to tray, minimized startup, toast events, optional clipboard offers, portable data, command line and single-instance forwarding | The installed profile remains separate. When the tray is unavailable the app keeps ordinary window behavior. |
| Transfer reliability | Job retries with backoff, server deadlines, per-file limits, category folders, SHA-256 and SHA-512 checks and sparse files | The existing HTTP connector provides dual-stack address racing. No system DNS or Wi-Fi settings were changed. |
| Scheduling | Daily and overnight windows, optional Windows wake timer, confirmed one-shot sleep and shutdown with countdown | Power actions were tested through queue decisions. The test did not actually suspend or shut down the PC. |
| Browser | Filename rules, exceptions, Alt bypass, URL-scoped cookie forwarding, manual file discovery and Firefox packaging | Detected form submissions remain in the browser. The app can display progress without copying the request body. |
| Optional transfers | On-demand HLS/DASH using yt-dlp and FFmpeg, v1 torrents, capped sharing and guarded seeding | Media tools are separate. No live or encrypted playlists, partial magnets or public swarm testing. |
| Appearance | Light, dark, OLED and system themes, English, Spanish and Arabic desktop controls | Native prompts, the extension and some diagnostic messages remain in English. |
| Distribution | Windows packaging, WinGet manifest, signing and updater integration, CI and listing drafts | The local artifacts are unsigned. A real signed upgrade, ARM64 build, public store listings and publication remain unverified. The local Visual Studio installation lacks the ARM64 compiler and libraries. |

## Checks

- Rust with IPC and peer features passed 28 unit tests and 38 integration tests. The reduced build passed 25 unit tests and 35 integration tests. These runs cover many of the same scenarios. Both builds passed Clippy with warnings denied.
- The loopback server exercised a reset body, slow workers, a stalled last range, changing validators, expired links, HTTP 429 and 503, and a two-stream cap that rejected extra workers. Tests checked completion and file contents.
- Two additional integration tests passed with generated media and local peers. They covered DASH retries, HLS resume and cache changes, and serving a second peer until the seeding guard stopped it.
- All 11 Playwright checks and six extension logic tests passed. Chromium ran in an isolated profile. Firefox package lint reported zero errors, warnings or notices. Firefox desktop integration still needs a signed add-on test.
- The packaged portable EXE started minimized with an isolated WebView2 profile. A second launch passed a local URL to the first process. The resulting file matched the generated payload byte for byte. The popup status response omitted the URL token. Closing the window with close-to-tray disabled exited cleanly.
- The generated WinGet manifest passed local validation. All five SHA-256 values were recomputed. Both ZIPs matched the source files and the portable executable contained the updated browser scripts. The installers were built without installing over an existing copy.

## NTFS measurement

A temporary 3 GiB file received a 1 MiB write at offset 2 GiB. Two contiguous trials took 811–824 ms for the write. Two sparse trials took 0.29–0.31 ms. Including allocation and flush, the corresponding totals were 931–944 ms and 3.40–3.49 ms. This measures a local filesystem delay. Internet throughput depends on the link and origin.

Repeat from `src-tauri` with `cargo test --locked --no-default-features --lib far_write_latency -- --ignored --nocapture`.
