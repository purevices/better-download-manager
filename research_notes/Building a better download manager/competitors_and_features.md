# Competitive Landscape & Feature Set for a Free Windows Download Manager That Beats FDM (as of Dec 2026)

Research date: 2026-12-19. Method note: Reddit is blocked to this researcher's crawler (the search API refused reddit.com), so "user sentiment" relies on Hacker News, AlternativeTo, vendor forums, dev.to, review sites and project READMEs. All GitHub star counts are as fetched on the research date. Where a claim is only from a single third-party or self-published benchmark, it is flagged.

---

## 1. Competitor survey (price/license, stack, strengths, weaknesses, maintenance, popularity)

### Takeaway
The market splits into (a) closed freeware/paid incumbents (FDM, IDM, Neat DM, Folx, DAP) and (b) a fast-moving open-source wave (Motrix ~60k stars, Gopeed ~30k, AB Download Manager ~20k, plus late-2026 Rust entrants Hydra, FluxDown, Mister Download Manager). IDM is still the speed/capture benchmark that heavy users won't leave; FDM is the default "free" recommendation but is closed-source since v5, had a 2020–2022 website supply-chain compromise, and dropped YouTube in 2021. No open-source app yet combines IDM-grade capture reliability + low footprint + native Windows feel.

### Cited Findings

**Free Download Manager (FDM) — SoftDeluxe**
- Proprietary freeware; was GPL/open-source from v2.5 through 3.9.7 (source in SVN from 3.0.852, April 2010); source for 5.0+ not available and GPL removed from the app — [Wikipedia](https://en.wikipedia.org/wiki/Free_Download_Manager); HN commenters also note FDM "stopped being OSS in version 3.9.7" — [HN thread](https://news.ycombinator.com/item?id=37486946)
- Written in C++ (Wikipedia does not name the UI framework); Wikipedia lists latest version 6.30.3.6518 (31 Oct 2025) — [Wikipedia](https://en.wikipedia.org/wiki/Free_Download_Manager); the official features page advertises "Version 6.35 — now available" — [FDM features](https://www.freedownloadmanager.org/features.htm)
- Platforms: Windows, macOS, Linux (.deb), Android — [Wikipedia](https://en.wikipedia.org/wiki/Free_Download_Manager)
- Features: segmented acceleration, BitTorrent/magnets "built right in", scheduler, bandwidth throttling/"traffic control", resume, remote control from Android, media preview/convert, 24 UI languages, browser add-on — [FDM features](https://www.freedownloadmanager.org/features.htm); also FTP-style Site Explorer and HTML Spider for recursive site downloads — [Wikipedia](https://en.wikipedia.org/wiki/Free_Download_Manager)
- Monetization: claims no ads, no charge, "100% free and safe"; Donate page in nav; no premium tier mentioned — [FDM features](https://www.freedownloadmanager.org/features.htm). TechRadar review also calls it ad-free and rates it highly on user-friendliness — [TechRadar](https://www.techradar.com/reviews/free-download-manager)
- YouTube support removed 16 Oct 2021 after a Google complaint ("Youtube downloads are not available") — [Wikipedia](https://en.wikipedia.org/wiki/Free_Download_Manager); [gHacks 2021](https://www.ghacks.net/2021/10/21/free-download-manager-removes-support-for-youtube-downloads/)
- 2023 supply-chain incident: Kaspersky found the official site's Linux download page intermittently redirected to a malicious Debian package at `deb.fdmpkg[.]org/freedownloadmanager.deb`; payload was a modified "Bew" backdoor ("crond") plus a credential stealer (passwords, browser history, crypto wallets, cloud credentials); victims in Brazil, China, Saudi Arabia, Russia and elsewhere; redirect ended in 2022; discovered Sept 2023 — [Securelist](https://securelist.com/backdoored-free-download-manager-linux-malware/110465/); [Kaspersky press release](https://www.kaspersky.com/about/press-releases/kaspersky-reveals-three-year-long-suspected-supply-chain-attack-targeting-linuxx); [Security Affairs](https://securityaffairs.com/150851/malware/free-download-manager-supply-chain-attack.html). FDM's statement estimated "much less than 0.1%" of visitors were affected — [Security Affairs](https://securityaffairs.com/150851/malware/free-download-manager-supply-chain-attack.html). Duration framed as "three years" (2020–2022) by Kaspersky/It's FOSS — [The Hacker News](https://thehackernews.com/2023/09/free-download-manager-site-compromised.html?m=0); [CNCF TAG catalog](https://tag-security.cncf.io/community/catalog/compromises/2020/trojanized-fdm/)
- A 2026 dev.to roundup calls FDM "dated" and says its resume is unreliable on long downloads (single-author opinion) — [dev.to 2026](https://dev.to/soroushpng/best-download-managers-in-2026-macos-windows-linux-opb)

**Internet Download Manager (IDM) — Tonec, paid, Windows only**
- Official claims: "segments downloaded files dynamically during download process" and "reuses available connections without additional connect and login stages"; "Accelerate your downloads by up to 8 times"; repairs/resumes broken downloads; integrates with Chrome, Firefox, Edge, Opera, Safari; improved media grabber for web players; scheduler that can connect, download, disconnect or shut down; categories; light/dark themes — [IDM official](https://www.internetdownloadmanager.com/)
- 30-day free trial, no email/credit card; homepage text says v6.40 but download link file is `idman643build20.exe` (i.e., 6.43) — [IDM official](https://www.internetdownloadmanager.com/)
- Price: no official price retrieved; third-party sources cite $11.95 list (unverified) and various reseller "lifetime 1-PC" keys — [Titikey](https://www.titikey.com/en/article/tksayt-cs255); [Carrefour UAE listing](https://www.carrefouruae.com/mafuae/en/educational/idm-internet-download-manager-1-pc-linked-to-email-for-lifetime-digital-license/p/5063425000807) (treat as unverified)
- Memory: IDM GUI peak 14 MiB in Hydra's (competitor-published) Windows test vs 39 MiB Hydra GUI and 501 MiB AB DM — [Linux DM gist, 13 Nov 2026](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- Heavy users still stick with IDM: a 2025 dev.to author says no free alternative fully matches IDM's stability and speed — [dev.to 2025](https://dev.to/xamacih439/why-i-still-stick-with-idm-642-build-45-plus-the-free-managers-i-recommend-in-2025-2n9b)
- MV3: IDM's older integration was MV2; a third-party 2025 guide says IDM 6.42 Build 42 (26 Jul 2025) added MV3 support (unverified on official site) — [iTechGuides (search snippet)](https://www.itechguides.com/?p=328977). IDM's FAQ warns that look-alike IDM extensions in the Chrome Web Store are fake; official ID `ngpampappnmepgilojfohadhhmbhlaek`; integration fails if browser runs as Admin or conflicts with other extensions — [IDM CWS listing](https://chrome.google.com/webstore/detail/idm-integration-module/ngpampappnmepgilojfohadhhmbhlaek?hl=en); [IDM FAQ](https://cn.internetdownloadmanager.com/register/new_faq/bi9.html)

**AB Download Manager (amir1376/ab-download-manager)**
- Apache-2.0; Kotlin + Compose Multiplatform; 20.0k stars, 1.1k forks, 855 commits; Windows/Linux/macOS/Android; queues, schedulers, themes, browser extensions in a separate repo (Chrome, Firefox); distributed via winget, Scoop, Homebrew; README warns any unofficial version is "SCAM and UNSAFE" — [GitHub](https://github.com/amir1376/ab-download-manager)
- v1.11.4 (3 Nov 2026); DNS-over-HTTPS added; ~95 MB Linux tarballs; torrents/HLS/DASH/debrid not documented; peak 501 MiB in a competitor (Hydra) test, GUI throughput 4.9 MB/s vs IDM 5.7 MB/s — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- Described in 2026 listicles as having a "snappy, modern interface and fast multi-connection downloads" — [search summary of 2026 IDM-alternatives roundups](https://unstore.io/discover/best-internet-download-manager-alternatives-desktop/)

**Gopeed (GopeedLab/gopeed)**
- GPL-3.0; Go core + Flutter UI (Dart FFI on desktop, gomobile on mobile, REST for web); 30.2k stars, 2.0k forks, 364 open issues; HTTP/FTP/HLS/BitTorrent/magnet/ed2k; DHT/uTP/webseeds; JS extensions with bundled WASM FFmpeg; REST API, CLI, web UI, webhooks, post-download scripts, MCP endpoint; Windows/macOS/Linux/Android/iOS/Docker; 20+ languages; auto-extract archives; separate browser extension repo — [GitHub](https://github.com/GopeedLab/gopeed)
- Monetization: GitHub Sponsors, donation page, a proxy-vendor sponsor with promo code — [GitHub](https://github.com/GopeedLab/gopeed)
- Stable 1.9.3 (Mar 2026); 2.0.0-beta.4 (3 Nov 2026); weaknesses: 2.0 in beta, extension quality varies, Flutter UI not native — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6). Installable via winget — [WindowsForum](https://windowsforum.com/news/gopeed-for-windows-browser-download-manager-setup-torrents-and-security-caveats.447955/)

**Motrix (agalwood/Motrix)**
- MIT; 59.8k stars, 5.2k forks; v2 ("Motrix Turbo") rebuilt in Electron + React 19 + TypeScript, engine = Motrix-maintained aria2 fork, SQLite sessions, QuickJS-sandboxed plugin marketplace, Chrome/Edge/Firefox extension, CLI, Docker headless server + web UI, multiple speed-limit profiles, UPnP/NAT-PMP; latest 2.7.1; only English + Simplified Chinese UI — [GitHub](https://github.com/agalwood/Motrix)
- v1 stalled at 1.8.19 (May 2023) for years; v1→v2 migration requires backups; Electron footprint is a weakness — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)

**XDM (Xtreme Download Manager)**
- Official site lists 9.0.12 as current stable (Windows x64/ARM64, macOS, Linux) — [XDM official](https://xtremedownloadmanager.com/download/windows/); a recent Show HN says it was "revamped" with libtorrent-based torrents, a yt-dlp wrapper, and "under 50mb of RAM" — [Show HN](https://news.ycombinator.com/item?id=50521479)
- Contradiction: a Nov 2026 survey labels XDM "abandoned" at 7.2.11 (May 2020) — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6) — vs active 9.x per official site/HN above
- An XDM Chrome extension listing was delisted 2025-09-16 and flagged as potentially malicious (reason unknown) — [Extpose](https://extpose.com/ext/181652/en)

**JDownloader 2**
- Free; Java (installer bundles Java); mid-2012 complaints about installer adware; the main Windows download page installer has bundled offers, while an offer-free installer also exists; AlternativeTo users criticize heavy memory — [Wikipedia](https://en.wikipedia.org/wiki/JDownloader); [awesomefree.com](https://awesomefree.com/software/jdownloader/); [AlternativeTo](https://alternativeto.net/software/jdownloader/about)
- HN: "some parts, but not all, of JDownloader are open-source" — [HN](https://news.ycombinator.com/item?id=24166499). AlternativeTo lists JDownloader as top FDM alternative — [AlternativeTo](https://alternativeto.net/software/free-download-manager/?p=2). Recommended for file-hoster links — [2026 roundup summary](https://unstore.io/discover/best-internet-download-manager-alternatives-desktop/)

**New 2025–2026 entrants (all from one Nov 2026 survey; most benchmarks self-published)** — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- **Hydra (ja7ad/hydra)**: Rust, GPL-3.0+ app; 1.2.0 (25 Oct 2026); adaptive concurrency, range stealing, stall detection, mirrors, checksum manifests, Reed-Solomon bitrot protection; SOCKS/CONNECT proxies; CLI/TUI/GUI; Chrome/Firefox extensions; torrent/YouTube via plugins. Self-reported GUI test on Windows: Hydra 8.2 MB/s (13.0 s), IDM 5.7 MB/s (18.3 s), AB DM 4.9 MB/s (26.7 s).
- **FluxDown (zerx-lab/FluxDown)**: Rust/Tokio + Flutter, AGPL-3.0, 0.6.7 (10 Nov 2026); HTTP/FTP/BT/eD2K/HLS/DASH, IDM-style dynamic segmentation, stream-sniffing extensions, aria2-compatible JSON-RPC, REST, MCP.
- **Mister Download Manager**: Rust + egui, GPL-3.0, first release 30 Oct 2026; up to 32 connections, yt-dlp, gallery-dl, torrents, link grabber, archive extraction, scheduler, debrid (experimental), MCP server, 86 languages, signed extensions on AMO and CWS; installer not code-signed; self-reported 1 GB in 1 s vs IDM 5.5 s on local server.
- **Ghost Downloader 3**: GPL-3.0, v4.5.2 (11 Nov 2026); modular feature packs (yt-dlp, FFmpeg).
- **Varia**: aria2 + yt-dlp frontend, GPL-3.0.

**Persepolis**: GPL-3.0 (aria2 frontend), 5.2.0 mid-2025, scheduler, browser integration, cookie/referrer options, Video Finder; slow cadence — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)

**uGet**: LGPL-2.1, 2.2.3 (2023), described as dormant — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)

**aria2** (engine behind Motrix, Persepolis, AB DM per one test, Varia): GPL-2.0, last release 1.37.0 (Nov 2023), JSON-RPC, no GUI — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)

**Neat Download Manager**: free (Windows/macOS), "no trial limitations"; lightweight IDM-like with media grabbing but fewer advanced features (scheduling, site grabbing) — [gHacks 2021](https://www.ghacks.net/2021/02/27/neat-download-manager-is-an-impressive-downloader-that-also-supports-media-grabbing/); [official](https://neatdownloadmanager.org/). Look-alike "NeatDL Pro" sites are not official — [rottenwifi](https://rottenwifi.com/neat-download-manager-for-windows/) (older info, 2021 review)

**Folx (macOS only)**: Free; PRO from $19.95 (1 Mac)/$39.95 (2 Macs); scheduling is PRO-only — [Eltima](https://mac.eltima.com/list-best-download-managers-mac.html)

**Download Accelerator Plus (DAP)**: listed as free with optional premium; AlternativeTo shows a "Bundleware" tag (context unclear, unverified) — [AlternativeTo](https://alternativeto.net/software/download-accelerator-plus/?p=2)

**PyIDM** (2020): disputed license ("acceptable uses" addendum) — [HN](https://news.ycombinator.com/item?id=24141480)

### Inferences
- The OSS frontrunners each have an obvious weakness a new entrant can exploit: Motrix = Electron weight; Gopeed/FluxDown = Flutter non-native UI and beta churn; AB DM = ~500 MB memory and no torrents/streams; XDM = trust hit from extension delisting and confusing maintenance status; Rust newcomers = pre-1.0, unsigned, unproven. IDM (14 MiB, native Win32) shows Windows users reward a tiny native footprint.
- The late-2026 trend is clear: MCP/REST/JSON-RPC endpoints, plugin systems (JS/QuickJS), and yt-dlp/gallery-dl integration are becoming standard in new entrants.
- Speed claims across projects are self-published and not comparable; an independent, reproducible benchmark published by the new project could itself be a trust/marketing asset.

### Gaps
- EagleGet: no current information found (likely discontinued; unverified).
- No official IDM price page retrieved; uncertain whether current IDM is 6.42 or 6.43.
- FDM's UI framework (widely believed to be Qt/QML) not confirmed by a source fetched here.
- Star counts for Persepolis, XDM, Hydra, FluxDown, Mister DM, Neat DM not retrieved. Download counts for FDM/IDM not found.
- DAP current bundleware status unverified; Folx Windows availability not applicable (macOS-only).

---

## 2. User sentiment: complaints and wishes

### Takeaway
Recurring pain points are: HTTP 403 failures on resume/expiring CDN links or hosts blocking managers; browser integration breaking (MV2→MV3, fake extensions, admin-mode, conflicts); closed-source/trust worries (FDM backdoor, JDownloader adware history, delisted XDM extension); memory bloat (JDownloader/Java, Electron, AB DM); unreliable resume on long downloads; and loss of YouTube support in FDM. Users want IDM-level speed and capture, free and open, with low resource use.

### Cited Findings
- FDM 403 on Dropbox (host appears to block download managers) — [Dropbox Forum](https://www.dropboxforum.com/discussions/101001012/403-error-when-using-free-download-manager/526582)
- FDM downloads from itch.io failing near completion with 403 — [itch.io post](https://itch.io/post/11090290); [itch.io post 2](https://itch.io/post/11042669)
- Mechanism: a download manager that keeps the original signed CDN URL gets 403 after the link expires when resuming — [GOG forum](https://www.gog.com/forum/general/downthemall_generating_403_errors_on_gog)
- FDM "dated", resume unreliable on long downloads (2026 opinion) — [dev.to 2026](https://dev.to/soroushpng/best-download-managers-in-2026-macos-windows-linux-opb)
- FDM no longer supports YouTube, frequently noted by reviewers — [TechRadar](https://www.techradar.com/reviews/free-download-manager)
- On the FDM-backdoor HN thread, commenters recommended uGet, KGet, Persepolis, Axel as alternatives and noted FDM's closed source — [HN](https://news.ycombinator.com/item?id=37486946)
- IDM integration breakages: MV2 retirement, fake look-alike extensions, admin-mode launches, extension conflicts — [IDM FAQ](https://cn.internetdownloadmanager.com/register/new_faq/bi9.html); [IDM CWS](https://chrome.google.com/webstore/detail/idm-integration-module/ngpampappnmepgilojfohadhhmbhlaek?hl=en); KDE Plasma Integration extension also broke with MV3 rollout — [KDE bug 492087](https://bugs.kde.org/show_bug.cgi?id=492087)
- Heavy users stick with IDM because free alternatives don't match stability/speed — [dev.to 2025](https://dev.to/xamacih439/why-i-still-stick-with-idm-642-build-45-plus-the-free-managers-i-recommend-in-2025-2n9b)
- JDownloader: memory usage and installer-adware history are the top AlternativeTo complaints — [AlternativeTo](https://alternativeto.net/software/jdownloader/about)
- AB DM criticized as heavy in memory — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- Scam/fake builds are a real concern: AB DM and Neat DM both warn about fake sites/"Pro" versions; XDM warns about repackaged copies on portals — [AB DM GitHub](https://github.com/amir1376/ab-download-manager); [rottenwifi](https://rottenwifi.com/neat-download-manager-for-windows/); [XDM official](https://xtremedownloadmanager.com/download/)
- 2026 listicles frequently are "affiliate-style SEO pages with conflicting details" — [search summary over vortexdownloader/dorabot/nexdm etc.](https://vortexdownloader.org/best-idm-alternatives/)

### Inferences
- The 403 problem is solvable as a product differentiator: capture cookies + Referer + User-Agent + Origin at capture time, and on 403/410 during resume, ask the extension to "refresh" the link (re-request from the originating page/tab) rather than failing. Make this visible ("Link expired — Refresh from browser").
- Trust is a top-of-funnel issue: open source + signed binaries + single canonical domain + winget/Store listings directly address the fear created by FDM's incident and scam clones.

### Gaps
- Reddit threads (r/software, r/DataHoarder, r/piracy, r/windows) could not be accessed (crawler blocked). Specific Reddit complaints about FDM 6 UI/bloat/ads are therefore unverified.
- FDM Firefox add-on reviews page failed to load; AMO ratings/user counts not captured.

---

## 3. Browser integration technically (MV3, cookies, native messaging, stream sniffing, store publishing)

### Takeaway
Use a MV3 extension that listens to `chrome.downloads.onCreated`/`onDeterminingFilename`, cancels+erases the browser download, and hands URL + finalUrl + referrer + cookies + headers to the desktop app via native messaging (`connectNative`, which also keeps the MV3 service worker alive since Chrome 105). Detect HLS/DASH with non-blocking `webRequest` observation. Publish on CWS ($5 one-time), AMO (Firefox; separate ID-based native manifest) and Edge Add-ons.

### Cited Findings
- `downloads` permission required; `onCreated` "fires with the DownloadItem object when a download begins"; `onDeterminingFilename` allows one listener per extension and auto-calls `suggest` if not called synchronously/`return true` — [Chrome downloads API](https://developer.chrome.com/docs/extensions/reference/api/downloads)
- DownloadItem exposes `url` (pre-redirect), `finalUrl` (post-redirect), `referrer`, `mime`, `fileSize`, `totalBytes`, `filename`, `byExtensionId` (useful to ignore your own downloads) — [Chrome downloads API](https://developer.chrome.com/docs/extensions/reference/api/downloads)
- `cancel(downloadId)` and `erase(query)` (erase removes history without deleting files) — [Chrome downloads API](https://developer.chrome.com/docs/extensions/reference/api/downloads)
- `downloads.download()` accepts `headers`, restricted to XHR-allowed names; HTTP(S) requests "include all cookies currently set for its hostname" — i.e., the browser's own download carries cookies the desktop app must replicate — [Chrome downloads API](https://developer.chrome.com/docs/extensions/reference/api/downloads)
- Native messaging: host manifest with `name`, `description`, `path`, `type: "stdio"`, `allowed_origins` (no wildcards); Windows registry key `HKCU|HKLM\SOFTWARE\Google\Chrome\NativeMessagingHosts\<name>` pointing to manifest; 32-bit view checked first; messages are UTF-8 JSON with 32-bit length prefix; host→browser max 1 MB per message; browser→host max 64 MiB; `connectNative` keeps one long-lived host process per port; `sendNativeMessage` spawns a new process per message; host on Windows receives `--parent-window=<handle>` (0 from a service worker); content scripts can't use it, so validate `sender` in the service worker — [Chrome native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging)
- Firefox: registry `HKCU\Software\Mozilla\NativeMessagingHosts\<name>` (or HKLM); manifest uses `allowed_extensions` (add-on IDs, so set an explicit ID via `browser_specific_settings`); 32-bit Wow6432Node checked first since Firefox 64 — [MDN Native manifests](https://developer.mozilla.org/en-US/Add-ons/WebExtensions/Native_manifests). Edge has its own native messaging docs and an admin `NativeMessagingAllowlist` policy — [MS Learn Edge native messaging](https://learn.microsoft.com/en-us/microsoft-edge/extensions-chromium/developer-guide/native-messaging?tabs=linux); [Edge policy](https://learn.microsoft.com/el-gr/deployedge/microsoft-edge-browser-policies/nativemessagingallowlist)
- MV3 service worker: terminates after 30 s idle; `connectNative()` keeps it alive (Chrome 105+), but if the host crashes the port closes and the worker will terminate; Chrome 110 removed the hard 5-minute cap; Chrome 116 made active WebSockets extend lifetime — [SW lifecycle](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle); [Longer ESW lifetimes](https://developer.chrome.com/blog/longer-esw-lifetimes.md.txt)
- Flatpak browsers cannot reach native hosts (Linux caveat) — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- Persepolis passes cookie and referrer options; FluxDown/Gopeed extensions do stream sniffing / forward downloads — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6); [Gopeed](https://github.com/GopeedLab/gopeed)
- Chrome Web Store: $5 one-time developer registration fee, required before dashboard access — [CWS register](https://developer.chrome.com/docs/webstore/register). Review times lengthened in early 2026 and Google said in Aug 2026 it restored baseline review levels and introduced new publication limits — [CWS 2026 blog](https://developer.chrome.com/blog/cws-review-updates-2026?hl=en); [chromium-extensions PSA](https://groups.google.com/a/chromium.org/g/chromium-extensions/c/VJ6DcpEn51Y)
- Fake look-alike extensions are a known abuse vector for IDM — [IDM FAQ](https://cn.internetdownloadmanager.com/register/new_faq/bi9.html)

### Inferences (from general platform knowledge; not re-verified in this session — verify before building)
- MV3 removed `webRequestBlocking` for normal store extensions (kept only for enterprise policy-installed extensions), so interception must happen via `downloads.onCreated` → `cancel` → `erase`, not by blocking the request. Non-blocking `chrome.webRequest.onHeadersReceived`/`onBeforeSendHeaders` (with `extraHeaders`) can still observe Content-Type/Content-Disposition/Content-Length and request headers for: (a) pre-deciding capture by MIME/size, (b) detecting `.m3u8`/`.mpd`/`application/vnd.apple.mpegurl`/`application/dash+xml` streams to show an IDM-style "Download this video" button via a content script.
- Get cookies with the `cookies` permission (`chrome.cookies.getAll({url})`, including partitioned cookies where relevant) plus host permissions `<all_urls>`; forward `Cookie`, `Referer`, `User-Agent`, `Origin`, and `Authorization` if observed, so the app's request matches the browser's and avoids 403.
- Native messaging vs localhost HTTP: native messaging is authenticated by `allowed_origins`/registry (only your extension can talk to the host) and needs no open port; a localhost HTTP/WebSocket server is simpler for multi-browser and portable mode but is reachable by any web page/local process, so it needs a token, Origin checks, and DNS-rebinding protection. Recommended: native messaging host (tiny shim exe) that relays to the main app over a named pipe; optional localhost API with auth for power users/web UI.
- A race exists: the browser download may start writing before `onCreated` fires; cancel immediately and erase; to avoid a "failed download" entry flash, some managers use `onDeterminingFilename` to hold the download until the app ACKs.
- AMO: Firefox release builds require Mozilla-signed add-ons (listed or unlisted/self-distributed); Edge Add-ons is free to publish. (General knowledge; not confirmed by fetched sources.)

### Gaps
- Exact current CWS policies on `<all_urls>` + `cookies` permission justification and in-depth review triggers were not fetched.
- Confirmation of Firefox MV3 status of blocking webRequest (Firefox kept blocking webRequest in MV3) was not fetched in this session.
- No source fetched on Chrome's 2025–2026 behavior for intercepting downloads initiated with blob:/data: URLs (relevant for sites that build files in JS).

---

## 4. Feature checklist (what to build)

### Takeaway
Table stakes in 2026: segmented/multi-connection downloading with resume, reliable browser capture (Chrome/Edge/Firefox MV3), queues + scheduler, speed limiter, categories/auto-sort, clipboard monitoring, batch/link grabber, dark mode, notifications, post-download actions, proxy support, localization. New-entrant standard: torrents/magnets, HLS/DASH + yt-dlp, archive extraction, checksums, REST/RPC API, headless/web UI, plugin system.

### Cited Findings
- IDM baseline: dynamic segmentation, connection reuse, resume/repair, multi-browser capture, media grabber, scheduler w/ shutdown, categories, themes — [IDM official](https://www.internetdownloadmanager.com/)
- FDM baseline: parallel connections, scheduler, traffic control, remote control from Android, torrents, media preview/convert, 24 languages, site explorer, HTML spider — [FDM features](https://www.freedownloadmanager.org/features.htm); [Wikipedia](https://en.wikipedia.org/wiki/Free_Download_Manager)
- Gopeed: HLS, BT/magnet/ed2k, JS extensions + WASM FFmpeg, REST/CLI/web UI, webhooks, post-download scripts, MCP, auto archive extraction, proxy, 20+ languages, notifications — [Gopeed GitHub](https://github.com/GopeedLab/gopeed)
- Motrix 2: multiple speed-limit profiles, per-file torrent selection, UPnP/NAT-PMP, SQLite session restore, sandboxed plugin marketplace, headless server + web UI, CLI — [Motrix GitHub](https://github.com/agalwood/Motrix)
- Hydra: checksum manifests, mirrors, Reed-Solomon bitrot protection, stall detection, range stealing — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- Mister DM: link grabber, yt-dlp + gallery-dl, archive extraction (zip/7z/rar), debrid, 86 languages; no screen-reader (Orca) support on Linux — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- AB DM: DNS-over-HTTPS — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- JDownloader/pyLoad niche: hoster and decrypter plugins, premium accounts, CAPTCHA handling — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- Video legal risk: FDM removed YouTube after a Google complaint (2021) — [Wikipedia](https://en.wikipedia.org/wiki/Free_Download_Manager). RIAA's Oct 2020 DMCA §1201 takedown of youtube-dl was reversed by GitHub in Nov 2020 after EFF argued §1201 doesn't apply; GitHub created a $1M developer defense fund — [GitHub blog](https://github.blog/2020-11-16-standing-up-for-developers-youtube-dl-is-back/); [EFF](https://www.eff.org/deeplinks/2020/11/github-reinstates-youtube-dl-after-riaas-abuse-dmca)

### Inferences — prioritized build list
**P0 (MVP, must beat FDM on day one)**
1. Engine: dynamic segmentation (split largest remaining segment when a connection frees up, IDM-style), connection reuse/keep-alive, HTTP/2 where possible, robust resume with ETag/Last-Modified validation, per-segment retry with backoff, stall detection.
2. Browser capture MV3 (Chrome/Edge/Firefox) with cookies/headers/referrer forwarding and **link refresh on 403/expired** (key differentiator vs FDM).
3. Queues, scheduler, global + per-download speed limiter with modes/profiles, categories with auto-sort by extension/MIME, clipboard monitor, batch/link grabber (paste many URLs, pattern URLs like file[001-100].zip), post-download actions (shutdown/sleep/run command), toast notifications.
4. Native, light UI (target: tens of MB RAM idle, not hundreds), dark/light, tray, portable mode.
5. Security baseline: signed builds, signed auto-update, Mark-of-the-Web on downloaded files, optional Defender scan via `IAttachmentExecute`/AMSI.
**P1** — HLS/DASH sniffing + merge (FFmpeg), optional yt-dlp module (user-installed/auto-updated separately to isolate legal risk), checksum verification (paste SHA-256/auto-detect .sha256 files), auto-extract archives, proxy (HTTP/SOCKS5, system proxy, per-site), per-site credentials (Windows Credential Manager), import from IDM/FDM, localization infra, accessibility (UIA/Narrator).
**P2** — torrents/magnets (libtorrent), site crawler/spider, REST/JSON-RPC (aria2-compatible for ecosystem tools), web UI remote control, plugin system, mobile companion/remote add, sync of queue/settings, MCP endpoint.

### Gaps
- No source fetched on IDM/FDM import formats (IDM stores its queue in registry/`DwnlData` folder; unverified).
- No source fetched on Windows Defender/AMSI APIs for post-download scanning or MOTW best practice.
- No user survey data quantifying which features users rank highest.

---

## 5. Differentiators vs table stakes

### Takeaway
Table stakes: segmented speed, resume, queue/scheduler, limiter, browser extension, categories, dark mode. Differentiators: IDM's capture reliability and in-page video button; JDownloader's hoster/decrypter plugin ecosystem; Gopeed/Motrix's API + headless + plugins; Hydra's integrity features; and — unclaimed by anyone — "never 403" authenticated-session handling plus verifiable trust (open source, signed, reproducible).

### Cited Findings
- IDM retains heavy users due to stability/speed and video grabbing — [dev.to 2025](https://dev.to/xamacih439/why-i-still-stick-with-idm-642-build-45-plus-the-free-managers-i-recommend-in-2025-2n9b); [search summary](https://alternativeto.net/software/internet-download-manager)
- JDownloader valued for file-hoster links; pyLoad for hoster plugins/CAPTCHAs/premium accounts — [Linux DM gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)
- FDM's differentiator is "free + torrents in one app" — [dev.to 2025](https://dev.to/xamacih439/why-i-still-stick-with-idm-642-build-45-plus-the-free-managers-i-recommend-in-2025-2n9b)
- New entrants differentiate on APIs/MCP and plugins (Gopeed, FluxDown, Mister DM, Motrix) — [Gopeed](https://github.com/GopeedLab/gopeed); [Motrix](https://github.com/agalwood/Motrix); [gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)

### Inferences
- The winning wedge for a Windows-first free app: (1) IDM-grade capture + video button, (2) auth-aware resume (refresh expiring links via the extension), (3) tiny native footprint, (4) trust story. Torrents/hoster plugins are nice-to-have and can come later or via plugins.
- Benchmark transparency (publish reproducible tests vs IDM/FDM/AB DM) can differentiate in a market full of self-reported numbers.

### Gaps
- No quantitative data on how often capture fails per manager.

---

## 6. Monetization/sustainability and trust & security

### Takeaway
Viable non-scammy models observed: donations/GitHub Sponsors (Gopeed, FDM), sponsor placements (Gopeed's proxy sponsor), and paid "Pro" tiers (Folx). Avoid bundled offers (JDownloader's reputation damage) and ads. Trust requires open source, code signing, a single canonical distribution domain + package managers, and secure auto-update — precisely where FDM failed (its website served a malicious redirect for ~2 years undetected).

### Cited Findings
- Gopeed: GitHub Sponsors, donation page, commercial sponsor with promo code, JetBrains credit — [Gopeed GitHub](https://github.com/GopeedLab/gopeed)
- FDM: free, no ads, Donate page — [FDM features](https://www.freedownloadmanager.org/features.htm)
- Folx: freemium with $19.95 PRO, scheduling paywalled — [Eltima](https://mac.eltima.com/list-best-download-managers-mac.html)
- JDownloader bundled-offers installer has caused lasting adware criticism — [Wikipedia](https://en.wikipedia.org/wiki/JDownloader); [AlternativeTo](https://alternativeto.net/software/jdownloader/about)
- FDM supply-chain: malicious redirect via website, lookalike subdomain, undetected for years — [Securelist](https://securelist.com/backdoored-free-download-manager-linux-malware/110465/)
- Scam forks/clones are an active threat for OSS download managers — [AB DM GitHub](https://github.com/amir1376/ab-download-manager); XDM extension delisted as potentially malicious — [Extpose](https://extpose.com/ext/181652/en)
- Free signing for OSS: SignPath Foundation offers free OV-level signing for qualifying open-source projects — [MS Learn code signing options](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)
- Signing a packaged MCP server for Windows agent registration requires a Trusted Root Program certificate (pre-release feature) — [MS Learn](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)

### Inferences
- Recommended model: fully free + open source (Apache-2.0/MIT for adoption, or GPL to deter closed forks), funded by GitHub Sponsors/Open Collective, optional cosmetic/supporter perks or a paid cloud-sync/remote-access service; never bundle, never inject ads.
- Security design: sign every binary and the installer; auto-updater must verify signatures (e.g., minisign/Ed25519 signatures on update manifests pinned in app, plus Authenticode check) and use TUF-like metadata; publish SHA-256s and SLSA/GitHub artifact attestations; aim for reproducible builds; host releases on GitHub Releases + winget + Store so users don't depend on the website alone; monitor the website for unauthorized redirects (FDM lesson); register look-alike domains; sign browser extensions via stores only.

### Gaps
- No source fetched on reproducible-build tooling for Windows (e.g., .NET/Rust determinism) or Sigstore adoption for Windows apps.
- No data on donation revenue achieved by comparable OSS download managers.

---

## 7. Distribution on Windows (MSIX vs installers, winget, Store, Scoop/Chocolatey, SmartScreen, signing costs)

### Takeaway
Best 2026 path: ship via Microsoft Store as MSIX (Microsoft re-signs for free, no SmartScreen warnings) AND a signed EXE installer (Inno Setup/NSIS/WiX) + portable ZIP for winget/Scoop/Chocolatey. For non-Store signing, Azure Artifact Signing (~$9.99/mo) if eligible (US/Canada individuals; US/CA/EU/UK orgs), otherwise SignPath Foundation (free for OSS) or an OV cert ($150–300/yr). EV no longer bypasses SmartScreen (since 2024).

### Cited Findings
- Store MSIX: "code signing is free and handled for you automatically — Microsoft re-signs the package"; no SmartScreen warnings; free developer account at storedeveloper.microsoft.com — [MS Learn code signing options (updated Nov 2026)](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)
- Store MSI/EXE path: publisher must Authenticode-sign with a Trusted Root Program CA; no SmartScreen prompts during Store install — [MS Learn](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)
- Azure Artifact Signing (formerly Trusted Signing): ~$9.99/month; orgs in USA, Canada, EU, UK; individuals USA/Canada only; no hardware token, CI/CD integration (GitHub Actions); "does not provide instant SmartScreen trust" — reputation builds over time with a consistent identity — [MS Learn](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options); Basic plan 5,000 signatures/month, $0.005 per extra — [Azure pricing](https://azure.microsoft.com/en-us/pricing/details/artifact-signing/)
- OV certs $150–300/yr; private keys must be on HSM/hardware token since June 2023 — [MS Learn](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)
- EV certs $400+/yr; instant SmartScreen bypass "removed in 2024" — [MS Learn](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)
- Unsigned: "Strong SmartScreen block; enterprises may block entirely" — [MS Learn](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)
- winget: submit YAML manifests to the open-source `microsoft/winget-pkgs` repo; must follow repository policies; community members can also submit — [MS Learn winget submit](https://learn.microsoft.com/en-us/windows/package-manager/package/)
- AB DM ships via winget + Scoop; Gopeed via winget — [AB DM GitHub](https://github.com/amir1376/ab-download-manager); [WindowsForum](https://windowsforum.com/news/gopeed-for-windows-browser-download-manager-setup-torrents-and-security-caveats.447955/)
- XDM ships x64 and ARM64 Windows builds — [XDM official](https://xtremedownloadmanager.com/download/windows/)

### Inferences
- MSIX caveats for a download manager (from general knowledge; verify): native messaging host registration writes HKCU registry keys pointing to a manifest path — MSIX virtualizes registry/filesystem, so the host manifest must be in a location browsers can read (e.g., written at first run to `%LOCALAPPDATA%` outside the package, or via package `desktop` extensions); "start at login," shell context menus, and `--parent-window` behavior need testing. Hence keep a classic signed installer as primary for direct download, with Store/MSIX as the SmartScreen-free channel.
- Ship ARM64 builds (XDM already does) — Windows on ARM is a growing segment.
- Build SmartScreen reputation by signing every release with the same identity from day one and pushing users toward Store/winget initially.

### Gaps
- Chocolatey moderation requirements and Scoop bucket acceptance criteria not fetched.
- winget-pkgs specific validation (Defender/SmartScreen scans, silent switches) not captured from the fetched page (it only linked to policies).
- No source on MSIX + native messaging host compatibility specifically.
