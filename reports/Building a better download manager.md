# Beat FDM with smarter engines, quieter glass

You beat Free Download Manager by keeping its layout and outclassing it in three places. First, the engine: IDM-style dynamic segmentation, slow-connection replacement and resume that survives expired links. Second, a light shell: Tauri 2 running an in-process Rust engine, with Motion springs and native Windows materials. Third, a disciplined monochrome design, where glass appears only on floating chrome and springs settle without bounce unless the user flung something. The engine and the reliability work produce the speed people actually notice. Parallel range connections help when a server throttles each connection or the path has high latency, and an engine that never sits idle on a stalled segment finishes sooner. The animation and design work produce the "premium" feel, and that comes from restraint more than spectacle. Be honest about Wi-Fi: no app can make the radio faster. On Wi-Fi the bottleneck is usually airtime and signal, so the most an app can do is find the bottleneck, keep the PC awake and avoid Windows power throttling. The market leaves a real opening. FDM has been closed source since version 5, and a compromise of its website served malware to Linux users for years. Each open-source rival has an obvious weakness. No free Windows app yet combines IDM-grade browser capture, a tiny footprint, resume that doesn't fail with 403 errors, and trust users can check for themselves.

## Dynamic segmentation and resume that survives 403s make the engine faster

### Segment the file, then keep every connection busy until the last byte

Segmented downloading means N concurrent `GET` requests, each carrying a `Range: bytes=a-b` header. Each response counts only if the server answers `206` with a matching `Content-Range`. The parts can be stitched together only if they "all have in common the same strong validator" (an ETag that changes whenever the file's bytes change) ([RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html#name-206-partial-content)). Servers may ignore `Range` and send back a `200` with the whole file, so the engine must check every response rather than assume ([RFC 9110 §15.5.17](https://www.rfc-editor.org/rfc/rfc9110.html#name-416-range-not-satisfiable)).

Probe with a `GET` for `bytes=0-0` rather than a `HEAD` request, because many CDNs and signed-URL hosts mishandle `HEAD`. A `206` reply carries the total size. A `200` means a single stream. Record the ETag, Last-Modified, final URL and the filename from `Content-Disposition`. Send `Accept-Encoding: identity` on every request. Otherwise the server may gzip the response, the byte ranges then refer to the compressed version, and the sizes won't match the file on disk.

The part that makes IDM fast is not the connection count. It is what happens when a connection finishes. IDM's documentation says a free connection "helps by dividing the largest segment in half," and it never splits a segment that is too small ([IDM](https://1mirror2.internetdownloadmanager.com/support/segmentation.html)). aria2 encodes the minimum-size rule as **"does not split less than 2*SIZE byte range,"** with a default size of 20 MiB ([aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)). Surge, an MIT-licensed Go engine, adds "work stealing" and "slow-worker handling" on top of this ([Surge](https://raw.githubusercontent.com/SurgeDM/Surge/main/README.md)).

Model the download as a list of segments that together cover the file from byte 0 to the end. Each segment records its start, end, bytes written, owner and state. When a worker goes idle, it takes the largest remaining segment and splits it at a 64 KiB-aligned midpoint. Better still, place the split according to each worker's measured speed rather than at the plain halfway mark. The worker that loses the tail must stop when it reaches its new end. Separately, drop any connection whose smoothed speed sits well below the median for several seconds, then re-split its remaining range. aria2's `--lowest-speed-limit` option is the precedent for this ([aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)).

Start from IDM's default of 8 connections ([HelpDeskGeek](https://helpdeskgeek.com/does-internet-download-manager-increase-download-speed/)), but ramp adaptively and cap connections per host (see the speed section). Treat vendor benchmarks with care. Surge reports a 1 GB file in **28.9 s against aria2c's 40.0 s** on a 360 Mbps line, but that partly reflects aria2's conservative default of one connection per server ([Surge](https://raw.githubusercontent.com/SurgeDM/Surge/main/README.md)).

### Persist safely and validate before trusting partial data

Every mature engine keeps a control record holding the validator, the total size and each segment's progress. aria2 writes a `.aria2` file next to the download and saves it every 60 s by default ([aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)). IDM saves positions "several times per minute" so a download survives a power loss ([IDM](https://1mirror2.internetdownloadmanager.com/support/segmentation.html)).

The design to beat both uses three files. Data goes to `name.ext.part`, preallocated to full size. State lives in a SQLite database in WAL mode, with an optional sidecar file so the download can be recovered if the database is lost. The file gets its final name only after verification, using an atomic `MoveFileEx` rename. The crash-safety rule is strict ordering: flush the data to disk first, then commit the metadata. Saved progress must never claim bytes that aren't on disk yet.

On resume, probe the server again and send `If-Range` with each segment request, so the server confirms the file hasn't changed. If the size or ETag differs, discard the partial data rather than silently splicing two different files together.

### Treat Windows disk I/O as a design problem, not an afterthought

Do not use `SetFileValidData` to preallocate. It needs administrator privilege, and it can expose "existing data on disk from previously existing files". Microsoft calls it "not recommended for general purpose use" ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setfilevaliddata)). Reserve space instead with `SetFileInformationByHandle(FileAllocationInfo)` followed by `SetEndOfFile`.

Have the network tasks feed a bounded channel into one writer per file. The writer merges adjacent chunks into 1–4 MiB writes, each at an explicit file offset. When the disk is slow, the bounded channel makes the sockets slow down rather than letting memory balloon. aria2's 16 MiB disk cache does the same thing: it writes "larger, offset-ordered blocks" ([aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)). Unbuffered I/O requires reads and writes aligned to disk sectors ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/fileio/file-buffering)), and it rarely pays off for an app whose bottleneck is the network.

Keep the `.part` extension until the download finishes, so Defender doesn't rescan an executable on every write. Expect sharing-violation errors when renaming a file that antivirus is scanning, and retry. After the rename, write the Mark-of-the-Web yourself, as Firefox does: a `Zone.Identifier` alternate data stream with `ZoneId=3`. Firefox avoids the official `IAttachmentExecute::Save()` call because it "triggers operations that can hang the application" ([Firefox docs](https://firefox-source-docs.mozilla.org/toolkit/components/downloads/index.html)).

### Handle every failure mode explicitly

Most "403 Forbidden" failures in FDM-style apps are not server bans. A signed CDN link has expired, or the download is missing cookies or a Referer header that the browser had sent ([GOG forum](https://www.gog.com/forum/general/downthemall_generating_403_errors_on_gog); [Dropbox forum](https://www.dropboxforum.com/discussions/101001012/403-error-when-using-free-download-manager/526582)). The engine therefore needs a "needs refresh" state as well as the obvious ones. The table below summarises a status-handling policy synthesised from RFC 9110 and the behaviour of aria2.

| Response | Engine action |
|---|---|
| `206` | Check the Content-Range start, total length and ETag against the probe |
| `200` to a ranged request | The file changed or the server dropped ranges: restart, or fall back to a single stream |
| `3xx` | Follow (about 10 hops at most); store the final URL per segment; keep the original URL for refreshing |
| `403/410` during resume | Mark "Link expired". The extension supplies a fresh URL, and progress is kept if size and ETag match |
| `416` | If `bytes */N` equals the local size, the file is complete; otherwise restart |
| `429/503` | Honour `Retry-After` and halve the per-host connection limit, restoring it slowly (AIMD) |
| `5xx` / reset | Exponential backoff with jitter. aria2 defaults to 5 tries ([aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html)) |

### Protocols and licenses: embed permissive libraries, keep GPL at arm's length

Use **separate TCP connections** per segment, even when the server speaks HTTP/2. Multiplexed streams share one congestion window, so they lose the parallel-flow benefit. Keep HTTP/3 opt-in (see the speed section).

FDM's own table has an Upload column, and its main differentiator is "free + torrents in one app" ([dev.to](https://dev.to/xamacih439/why-i-still-stick-with-idm-642-build-45-plus-the-free-managers-i-recommend-in-2025-2n9b)), so you need torrents at some point. Embed librqbit, a Rust library with DHT, magnet links, uTP and memory use "usually tens of megabytes" ([rqbit](https://github.com/ikatson/rqbit)), rather than writing a BitTorrent client yourself.

Delegate streaming sites to yt-dlp as a separately updated subprocess. It needs updating on its own schedule because sites change constantly, and keeping it separate also limits legal exposure.

Watch the licenses. aria2 is GPL-2.0-or-later, Gopeed is GPLv3 and the current XDM app is GPL-3.0 ([aria2/Motrix Next](https://github.com/AnInsomniacy/motrix-next); [Gopeed](https://github.com/GopeedLab/gopeed); [XDM](https://github.com/subhra74/xdm)). Copying their code binds your app to the GPL. AB Download Manager (Apache-2.0) and Surge (MIT) are safe to study and reuse ([AB DM](https://github.com/amir1376/ab-download-manager)). Some license details in these notes (for libtorrent, curl and yt-dlp) were not checked against the repositories' LICENSE files. Do that before shipping.

## Tauri 2 with an in-process Rust engine fits the brief best

The brief asks for iOS-quality springs, low resource use and a single developer's productivity. The web layer has the most mature spring tooling, and Rust gives the leanest permissive engine. Tauri 2 joins the two in one binary and one installer.

**Motion** (formerly Framer Motion) springs, configured by `visualDuration`, "incorporate the velocity of an animation or gesture it interrupts" ([Motion](https://motion.dev/docs/spring)). That velocity hand-off is the defining property of iOS motion. CSS `linear()` can play a spring curve, but it cannot carry velocity into an interrupted animation ([Chrome](https://developer.chrome.com/docs/css-ui/css-linear-easing-function)).

The resource case against Electron matters for a tray app that runs all day. One benchmark measured **42 MB idle for Tauri against 168 MB for Electron** ([Tech Insider](https://tech-insider.org/tauri-vs-electron-desktop-app-framework-2026/)). Another found bundles of **8.6 MiB against 244 MiB** ([DEV/Hopp](https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4)), with startup roughly equal ([Better Stack](https://betterstack.com/community/guides/scaling-nodejs/tauri-vs-electron-vs-deno-vs-electrobun/)). Be skeptical of the size of that gap on Windows, though. WebView2 is itself Chromium, and Tauri maintainers note that real-world memory "seem[s] to increase very rapidly" ([tauri #5889](https://github.com/tauri-apps/tauri/issues/5889)). No same-hardware Windows benchmark compares all the candidates.

| Stack | Spring motion | Footprint | Verdict |
|---|---|---|---|
| **Tauri 2 + Rust + Solid/Svelte + Motion** | Interruptible, velocity-preserving, layout and shared-element transitions | Small installer; WebView2 RAM | **Primary pick** |
| WinUI 3 (C#, Native AOT) | Composition `SpringVector3NaturalMotionAnimation` runs in the OS compositor, off the UI thread ([Microsoft Learn](https://learn.microsoft.com/en-us/WINDOWS/APPS/develop/composition/spring-animations)) | Lowest of the .NET options; about 50% faster startup with AOT ([Windows Report](https://windowsreport.com/microsoft-unveils-windows-app-sdk-1-6-with-native-aot-support-improved-controls-and-more/)) | **Runner-up** for C# developers who accept Windows only |
| Flutter 3.47 | Mature physics; Impeller now the default renderer on Windows ([Flutter](https://docs.flutter.dev/perf/impeller)) | Moderate | Watch; looks non-native (a known Gopeed criticism) |
| Avalonia 12.1 | Composition animations on the render thread; renders at the display's max refresh rate ([Avalonia](https://avaloniaui.net/blog/release-12-1)) | Moderate | Watch for cross-platform .NET |
| GPUI (Zed) | DirectX 11 backend exists ([Zed](https://zed.dev/blog/windows-progress-report)); 120 Hz on Windows unconfirmed | Very low | Pre-1.0, sparse docs |
| Compose Desktop (JVM) | Adequate | AB DM measured at about 637 MB ([LinuxLinks](https://linuxlinks.com/ab-download-manager-manage-organize-downloading-files/2)) | Contradicts "light" |
| Electron | Same as Tauri | 2–4× Tauri | No animation advantage, much heavier |

Tauri also covers the Windows integrations the app needs. It has built-in `setProgressBar` for taskbar progress, `setEffects` for Mica and Acrylic, `setOverlayIcon`, frameless windows and a tray ([Tauri API](https://v2.tauri.app/reference/javascript/api/namespacewindow/)). A community plugin adds thumbnail toolbar buttons, which could serve as pause-all and resume-all ([tauri-plugin-taskbar](https://docs.rs/crate/tauri-plugin-taskbar/0.1.0)). Jump lists are the one integration you would write by hand.

The critical technical detail is progress streaming. Tauri's docs warn that "the event system is not designed for low latency or high throughput," and point to **Channels**, using a download-progress stream as their own example ([Tauri](https://v2.tauri.app/develop/calling-frontend/)). The engine should keep atomic counters per download. One aggregator task, ticking every 50–100 ms, sends a batched delta containing only the downloads that changed. The UI applies it to a store keyed by download ID, and a virtualized table renders only the 20–40 visible rows.

Several further rules keep the shell lean:

- Animate only `transform` and `opacity`.
- Keep CSS blur off rows.
- Hide the window until its first frame is ready, to avoid WebView2's white flash.
- When the window closes to the tray, consider destroying the webview so background RAM falls to roughly the engine alone.

Before committing, spend a day on a measurement spike. Build the same 200-row table with a spring-animated detail panel in Tauri and in WinUI 3, then compare private working set and PresentMon frame times. The research found no Windows benchmark that settles the question.

## Monochrome Liquid Glass belongs only on chrome that floats

### Borrow Apple's hierarchy, not its spectacle

Apple defines Liquid Glass by lensing: material that "bends, shapes, and concentrates light". It also adds specular highlights, adaptive shadows, nested rounded corners that share a centre (concentric radii), and controls that morph. Its own rules are strict. Glass is "best reserved for the navigation layer that floats above the content". Making a table view glass "would make it compete with other elements and muddy the hierarchy". "Always avoid glass on glass" ([WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)).

The first year exposed the risks. Nielsen Norman Group (NN/g) found text over text becoming "an illegible mess", objected to wiggling tabs ("motion for motion's sake is not usability"), and concluded that Apple was "prioritizing spectacle over usability" ([NN/g](https://www.nngroup.com/articles/liquid-glass/)). iOS 27 responded with better diffusion, a darkened edge around glass elements, brighter specular highlights, a uniform scroll-edge toolbar, and a slider running from "ultra clear" to "fully tinted" ([MacRumors](https://www.macrumors.com/2026/06/10/how-liquid-glass-is-changing-in-ios-27/)). For a "mature, not cyberpunk" brief, adopt the iOS 27 position:

- Keep the download table, detail panel and status bar opaque.
- Use frosted glass only for the toolbar pill, the Add-download sheet, menus, the tray popup and a floating mini-progress widget.
- Offer a Clear / Frosted / Solid slider that defaults to Frosted.
- Switch to Solid automatically when Windows "Transparency effects" is off.

Mica is a trap for strict monochrome. It is "subtly tinted with the user's desktop background color" ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/materials)), so a blue wallpaper tints your black-and-white window. Use a solid near-black base, offer Mica only as an opt-in, and keep Acrylic-style blur for transient surfaces, which matches Microsoft's own rule. True refractive Liquid Glass is a macOS 26 effect in Tauri ([Tauri API](https://v2.tauri.app/reference/javascript/api/namespacewindow/)).

On Windows, the following approximation reads convincingly as Liquid Glass. Apple publishes no blur or opacity values, so all of these numbers are proposals to tune:

- Background: `rgba(28,28,30,0.72)`.
- Blur: `backdrop-filter: blur(24px)`.
- Top-edge highlight: an inner 1px line at 8% white.
- Border: 1px at 10% white.
- Outer dark edge: a 60% black ring with a soft 40px shadow.

### Use luminance for elevation and white as the only accent

Build the palette on Vercel's Geist structure: a neutral scale where each step has a fixed role, from background through hover, active, three border weights, and secondary and primary text ([Geist](https://vercel.com/geist/colors)). Linear's redesign shows why to raise elevation through lightness rather than colour. It worked in the LCH colour space "to deal with different elevations," and cut accent colour for a "more neutral and timeless appearance" ([Linear](https://linear.app/now/how-we-redesigned-the-linear-ui)). The hex values below are a proposed starting scale. Contrast must meet WCAG's **4.5:1 for body text and 3:1 for UI boundaries** ([W3C 1.4.3](https://www.w3.org/WAI/WCAG21/Understanding/contrast-minimum.html); [W3C 1.4.11](https://www.w3.org/WAI/WCAG21/Understanding/non-text-contrast.html)).

| Token | Value | Role |
|---|---|---|
| `bg.base` | `#0A0A0B` | Window (near-black; offer a "True Black" toggle for OLED) |
| `bg.sunken` | `#070708` | Status bar, table header |
| `surface.1` / `.2` / `.3` | `#111113` / `#18181B` / `#1F1F23` | Table and panel, hovered row, selected row and active tab |
| `surface.4` | `#27272B` | Menus and popovers (with blur) |
| `border.subtle` / `.default` / `.strong` | white at 6% / 10% / 18% | Dividers, inputs, hover borders |
| `text.secondary` / `.primary` | `#A1A1AA` / `#EDEDEF` | Labels and values (about 7:1 and 17:1 against the base) |
| `fill.inverse` | `#FAFAFA` | "Add download" capsule, progress fill, focus ring |

Apple says to tint only primary actions and "avoid tinting all your elements" ([WWDC25](https://developer.apple.com/videos/play/wwdc2025/219/)). The monochrome version of that is a single white capsule, "Add download", with black text. Status is then carried by shape and motion instead of hue:

- **Downloading:** solid white fill with a moving sheen.
- **Queued:** a hollow, dotted track labelled "Queued · #3".
- **Paused:** the fill freezes at 40% white with a pause glyph.
- **Completed:** the bar contracts into a check mark and the row dims to secondary text.
- **Seeding:** an inverted bar.
- **Error:** the one permitted colour, a desaturated red applied only to the icon and label, always paired with text as WCAG 1.4.1 requires.

Typography proposal: Inter or Geist Sans for interface text, Geist Mono or tabular numerals for every size and speed, and a 13 px table body. Do not ship SF Pro, whose license is understood to restrict it to Apple platforms.

### Spring tokens derived from Apple's own formula

Apple describes springs with two designer-facing numbers, perceptual duration and bounce, and converts them to physics with mass 1: stiffness = (2π/duration)² and damping = 4π(1−bounce)/duration. Apple's documentation confirms this with an example: `Spring(duration: 0.5, bounce: 0.3)` gives stiffness 157.9 and damping 17.6 ([Apple](https://developer.apple.com/documentation/swiftui/spring.md)).

Apple's guidance on bounce is explicit. "When you're not sure, use a spring with bounce 0". Above about 0.4 is "too exaggerated for a UI element" ([WWDC23](https://developer.apple.com/videos/play/wwdc2023/10158/)). Reserve overshoot for gestures that carry momentum: the Music app uses 100% damping for tap-to-open and 80% for swipe-to-dismiss ([WWDC18](https://developer.apple.com/videos/play/wwdc2018/803/)). The tokens below follow those rules. Motion accepts them directly as `{type:"spring", visualDuration, bounce}`.

| Token | Use | Duration | Bounce | Stiffness | Damping |
|---|---|---|---|---|---|
| `spring.micro` | Press, toggle, checkbox, sort chevron | 0.25 s | 0 | 631.7 | 50.3 |
| `spring.snappy` | Tab indicator, menus, reorder, speed-mode thumb | 0.30 s | 0 | 438.6 | 41.9 |
| `spring.smooth` | Panel resize, row insert, toasts | 0.35 s | 0 | 322.3 | 35.9 |
| `spring.sheet` | Add-download sheet, mini-widget expand | 0.45 s | 0.12 | 194.9 | 24.6 |
| `spring.fling` | Splitter or widget release after a throw | 0.50 s | 0.15 | 157.9 | 21.4 |
| `spring.progress` | Progress bar chasing its target | 0.60 s | 0 | 109.7 | 20.9 |

If you build on WinUI instead, `DampingRatio` maps to 1 − bounce. Whether Composition's `Period` equals Apple's duration is unverified, so compare the two side by side before trusting it.

### Animate information, keep frequent actions instant

Emil Kowalski's rules are to keep most UI motion under 300 ms, prefer interruptible transitions, and "never animate keyboard initiated actions" ([Kowalski](https://emilkowal.ski/ui/great-animations)). Rauno Freiberg adds that context and command menus should appear instantly, and that an element should grow from the control that launched it ([Rauno](https://rauno.me/craft/interaction-design)).

Applied to the FDM layout, that gives the following component specs:

- **Progress bar:** 4 px, fully rounded. Each 250–500 ms engine update becomes a new `spring.progress` target, so the fill glides and keeps its velocity instead of jumping.
- **Speed and size figures:** roll like an odometer, in the style of NumberFlow, which recommends tabular numerals and respects reduced motion by default ([NumberFlow](https://number-flow.barvian.me/)). Smooth speeds with an exponential moving average before display.
- **Add-download sheet:** morphs out of the "Add download" button with `spring.sheet` over a smoke-coloured scrim, and exits faster than it entered.
- **Detail panel tabs (General / Progress / Connections):** a sliding indicator pill and a 150 ms crossfade, with no horizontal slide and no wiggle.
- **Progress tab:** a monochrome piece map, a grid of squares lighting from `surface.3` to white. It updates FDM's piece view and doubles as the Connections visual.
- **Rows:** insert with a height spring, remove faster than they insert, and reorder with FLIP (animating from old to new position) only on an explicit sort. Never re-sort by live speed every second.
- **Completion:** the bar collapses into a drawn check mark and a single sheen passes once. No confetti, no colour.
- **Status bar:** the speed mode becomes a segmented pill with a sliding white thumb, and the limiter becomes an iOS-style switch.

The modernisation itself should come from hierarchy and motion, not from moving controls. NN/g's central complaint was controls that moved or disappeared ([NN/g](https://www.nngroup.com/articles/liquid-glass/)), and FDM is itself only cautiously testing a "new desktop UI style" beta behind a toggle ([Neowin](https://www.neowin.net/software/free-download-manager-62506016/)). Keep the toolbar order, the columns, the three tabs and the status bar. Within that layout:

- Make Name the dominant column, with the domain as a smaller second line.
- Merge Status and percentage into one cell.
- Auto-hide Upload when nothing is seeding.
- Fold "Select all" into a checkbox in the table header.
- Make Sort and Filter quiet ghost pills.
- Let the detail panel collapse to a handle. Older FDM's show/hide-pane control was lost in v5 ([TechSupportAlert](https://www.techsupportalert.com/node/8591)), so this restores it.

Chromium derives `prefers-reduced-motion` from Windows' Animation effects switch ([Chromium](https://chromium.googlesource.com/chromium/src.git/+/HEAD/ui/gfx/animation/animation_win.cc)). Honour it: springs become 150 ms fades, sheens and rolling digits disappear, and progress still moves because the movement carries information.

## Real speed gains come from servers and stalls, not from the Wi-Fi radio

### Parallel connections help in specific cases, with steep diminishing returns

Multiple connections pay off when a single TCP flow cannot fill the path. That happens when servers throttle each connection, when high round-trip times and packet loss keep one congestion window small, or during slow start. Microsoft Research's model of parallel sockets shows that a small number of connections already approaches full utilisation of the link ([MSR TR-2005-130](https://microsoft.com/en-us/research/wp-content/uploads/2016/02/tr-2005-130.pdf)). The simple "n connections give n× throughput" model breaks down because loss rises as n grows ([Northwestern](https://users.cs.northwestern.edu/~pdinda/Papers/NWU-CS-04-35.pdf)). Too many connections also carry a real cost: they "may get your IP address blacklisted" ([Tom's Guide](https://forums.tomsguide.com/faq/internet-download-manager-doesn%E2%80%99t-download-more-than-one-file-at-a-time.337984/)).

IDM allows up to 32 connections ([Neowin](https://www.neowin.net/software/internet-download-manager-61881/)), but bigger numbers are marketing, not engineering. A better default is adaptive:

1. Start with 2–4 connections.
2. Add a connection, by splitting the largest segment, only while the previous addition raised total throughput by more than about 5–10%.
3. Cap at 8 per host by default, with 16 as the user maximum.
4. Back off on 429, 503 or connection resets, and keep a per-server exceptions table as IDM does ([IDM options](https://mirror5.internetdownloadmanager.com/support/options.html)).

For CDNs that return several IP addresses, use Happy Eyeballs (RFC 8305, which races IPv6 and IPv4 with a 50 ms resolution delay) to connect fast ([RFC 8305](https://www.rfc-editor.org/rfc/rfc8305)). Spreading connections across edge IPs is plausible but unproven.

### What the app can, cannot, and must not touch

The most important rule for Windows networking is a negative one: **never set SO_RCVBUF**. Microsoft's transports team measured **11.3 Mbps with a static buffer against 126 Mbps with autotuning** on a 173 ms path, roughly 10× worse with the "optimisation" ([Microsoft Networking Blog](https://techcommunity.microsoft.com/blog/networkingblog/windows-network-performance-suffering-from-bad-buffering/339668)).

Windows already autotunes the receive window and ships modern loss recovery: HyStart++, PRR, RACK and TLP ([Microsoft](https://techcommunity.microsoft.com/blog/networkingblog/algorithmic-improvements-boost-tcp-performance-on-the-internet/2347061)). For downloads, congestion control is mostly the sender's choice. Forcing BBR2 on Windows 11 is system-wide and needs admin rights ([Coxxs guide](https://hn.jakechampion.name/reader/https://dev.moe/en/3021)), and users report that it breaks Steam and other programs ([Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/3879946/fix-bbr2-bugs-on-windows-11)).

HTTP/3 is not a bulk-speed lever either. On fast links, QUIC delivered **up to 45.2% less throughput than TCP with HTTP/2**, falling behind above about 500 Mbps, because of the CPU cost of processing UDP packets on the receiving side ([arXiv 2310.09423](https://arxiv.org/abs/2310.09423?context=cs)).

| Lever | Category | Reality |
|---|---|---|
| Adaptive segmentation, work stealing, slow-connection replacement, warm keep-alive connections, large reads | App, no admin | The real speed gains |
| Opt out of EcoQoS via `SetProcessInformation(ProcessPowerThrottling)` | App, no admin | Prevents Windows from throttling the app's CPU ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-setprocessinformation)) |
| `SetThreadExecutionState(ES_CONTINUOUS\|ES_SYSTEM_REQUIRED)` while downloading | App, no admin | Prevents idle sleep; clear it when done ([Microsoft Learn](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-setthreadexecutionstate)) |
| Autotuning level, BBR2, adapter power, roaming aggressiveness, Defender exclusions | Admin or system | Diagnose and explain at most; never change silently |
| "TCP Optimizer" registry window tweaks, static buffers, "Wi-Fi boosters", disabling antivirus for speed | Myth | Obsolete since Vista, harmful, or irrelevant |

### Wi-Fi: diagnose the bottleneck honestly

Radio conditions cap Wi-Fi throughput, and no app changes them. Cisco plans for **real throughput of about 0.65× the link rate on 802.11ac and 0.7× on 802.11ax** ([Cisco](https://www.cisco.com/c/en/us/support/docs/wireless-mobility/wireless-lan-wlan/212892-802-11ac-wireless-throughput-testing-and.html)). Measured Wi-Fi 6 throughput was about 1.65 Gbps at 160 MHz against 0.93 Gbps at 80 MHz, and at 160 MHz it "drops fast" as distance grows ([IFIP 2024](https://dl.ifip.org/db/conf/networking/networking2024/1571003562.pdf)). Extra connections compete for the same airtime and cannot fix a weak signal. Bonding services like Speedify "did not help download speeds at all" in PCWorld's test ([PCWorld](https://www.pcworld.com/article/3256210/security/speedify-vpn-review.html)).

What the app *can* do is turn the vague complaint "my download is slow" into a diagnosis. The WLAN API's real-time connection-quality query returns:

- the Wi-Fi standard in use (PHY type);
- link quality, which maps linearly to signal strength from −100 to −50 dBm;
- the receive and transmit rates;
- Wi-Fi 7 multi-link (MLO) status, with per-link frequency, so you can derive the band.

This query needs no location consent on Windows 11 24H2 ([Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/api/wlanapi/ns-wlanapi-wlan_realtime_connection_quality); [location changes](https://learn.microsoft.com/en-us/windows/win32/nativewifi/wi-fi-access-location-changes)).

Show a compact Wi-Fi card in the Connections tab. When throughput approaches 0.65× the receive rate, say plainly "Wi-Fi is the bottleneck." Then suggest 5 or 6 GHz, moving closer, Ethernet or plugging in power. When throughput is well below that ceiling, point to the server or the ISP instead. Show speeds in both MB/s and Mbps, because users compare against ISP plans quoted in megabits. A diagnostics wizard should run a single-connection versus 8-connection test, a disk-write test and a power-state check. Together they can locate the bottleneck honestly, which no competitor does today.

## Capture reliability and verifiable trust are the open wedge

The incumbents leave clear gaps. **FDM** is free, ad-free and feature-rich: segmented downloads, torrents, a scheduler, traffic control and 24 languages ([FDM](https://www.freedownloadmanager.org/features.htm)). But it has been proprietary since v5, it removed YouTube support after a Google complaint in 2021 ([Wikipedia](https://en.wikipedia.org/wiki/Free_Download_Manager)), and its website redirected some Linux users to a backdoored package from 2020 to 2022 ([Securelist](https://securelist.com/backdoored-free-download-manager-linux-malware/110465/)). A 2026 roundup calls it "dated" and says its resume is unreliable on long downloads ([dev.to](https://dev.to/soroushpng/best-download-managers-in-2026-macos-windows-linux-opb)).

**IDM** remains the paid benchmark heavy users won't leave ([dev.to](https://dev.to/xamacih439/why-i-still-stick-with-idm-642-build-45-plus-the-free-managers-i-recommend-in-2025-2n9b)). In one competitor-published test its interface peaked at just **14 MiB**, against **501 MiB for AB Download Manager** ([gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)). That shows Windows users reward a tiny native footprint.

The open-source wave is strong but flawed in each case:

| Project | Strength | Exploitable weakness |
|---|---|---|
| Motrix (about 60k stars) | aria2 fork, plugin marketplace, headless mode ([GitHub](https://github.com/agalwood/Motrix)) | Electron weight; v1 stalled for years |
| Gopeed (about 30k stars) | HTTP/BitTorrent/HLS/ed2k, JS extensions, REST API, MCP endpoint ([GitHub](https://github.com/GopeedLab/gopeed)) | GPLv3, Flutter UI looks non-native, 2.0 still in beta |
| AB Download Manager (about 20k stars) | Apache-2.0, modern UI ([GitHub](https://github.com/amir1376/ab-download-manager)) | 500–640 MB RAM; no torrents or streams documented |
| XDM | HLS/DASH muxing, small RAM claim ([Show HN](https://news.ycombinator.com/item?id=50521479)) | Chrome extension delisted as potentially malicious ([Extpose](https://extpose.com/ext/181652/en)); confusing maintenance status |
| Hydra, FluxDown, Mister DM (late 2026) | Rust engines, range stealing, MCP endpoints | Pre-1.0; GPL/AGPL; self-published benchmarks; at least one unsigned installer |

Speed claims across these projects are self-reported and not comparable. Hydra, for example, reports 8.2 MB/s against IDM's 5.7 MB/s in its own test ([gist](https://gist.github.com/itachi-re/446d6c84ed2955435bc32f889d4b9da6)). A reproducible public benchmark against IDM, FDM and AB DM would itself be a marketing asset.

### Priorities: beat FDM where users actually hurt

**P0, the day-one MVP:**

- The dynamic-segmentation engine with validated resume.
- A Manifest V3 extension for Chrome, Edge and Firefox that forwards cookies, Referer and User-Agent, and refreshes the link on a 403.
- Queues, a scheduler, a global and per-download limiter with speed modes, categories with auto-sort, a clipboard monitor, and a batch link grabber.
- Post-download actions and toast notifications.
- A tray mode and a portable build.
- Signed builds and updates, plus Mark-of-the-Web.

**P1:**

- Torrents via librqbit, promoted from P2 because FDM's layout and value proposition assume them.
- HLS/DASH detection with FFmpeg merging.
- An optional yt-dlp module, updated separately.
- Checksum verification and archive auto-extraction.
- Proxies and stored credentials.
- Import from IDM and FDM.
- Accessibility.

**P2:**

- An aria2-compatible JSON-RPC and REST API, a web remote and a plugin system.
- An MCP endpoint, already becoming standard among new entrants.

The browser extension is where most managers break. It should listen to `downloads.onCreated` (or `onDeterminingFilename` to hold the download until the app acknowledges), then cancel and erase the browser's copy. It should pass along `url`, `finalUrl`, the referrer and cookies ([Chrome downloads API](https://developer.chrome.com/docs/extensions/reference/api/downloads)) through **native messaging**, not an open localhost port. Native messaging is restricted to your own extension by `allowed_origins`, needs no listening port, and `connectNative` keeps the Manifest V3 service worker alive ([native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging); [SW lifecycle](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle)). Firefox needs its own manifest keyed to the add-on ID ([MDN](https://developer.mozilla.org/en-US/Add-ons/WebExtensions/Native_manifests)). Publishing on the Chrome Web Store costs $5 once ([CWS](https://developer.chrome.com/docs/webstore/register)).

### Trust is a feature, so ship it like one

Distribute through the Microsoft Store as an MSIX package. Microsoft re-signs it for free and it raises no SmartScreen warnings. Alongside it, ship a signed EXE installer and a portable ZIP for winget and Scoop. Sign those with Azure Artifact Signing at about **$9.99/month**, available to individuals in the US and Canada, or with SignPath's free signing for open-source projects. EV certificates no longer bypass SmartScreen; that changed in 2024 ([Microsoft Learn](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options)). Test the MSIX build early with native-messaging registration, because packaging virtualises registry writes, and keep the classic installer as the primary download.

Go open source under a permissive license, fund the project through GitHub Sponsors as Gopeed does ([Gopeed](https://github.com/GopeedLab/gopeed)), and never bundle offers. JDownloader still carries its adware reputation ([AlternativeTo](https://alternativeto.net/software/jdownloader/about)). Sign update manifests, publish hashes and provenance attestations, and monitor your own website for unauthorized redirects. That last point is exactly FDM's failure.

## Conclusion

Beating FDM is less a speed race than a reliability and craft race. Once Windows autotuning and modern CDNs have done their part, raw throughput differences between competent engines are small. What users remember is the download that failed at 97% with a 403, the manager that used 600 MB in the tray, and the website that served malware. An engine that refreshes links instead of failing, a shell that idles in tens of megabytes, and a release pipeline that users can verify close those gaps. Each of them is easier to build than a faster TCP stack, which no app can build anyway.

On design, the iOS 27 lesson applies directly. Apple's own retreat toward frosted, darker-edged glass and a user transparency slider confirms that restraint is the mature reading of Liquid Glass. Opaque content, glass only on floating chrome, zero-bounce springs that preserve velocity, and motion that carries information (progress, completion, list membership) will feel more Apple-like than any refraction effect. On Wi-Fi, a diagnostics card that tells users "your radio is the bottleneck, not us" builds more trust than any "accelerator" claim. Two open questions remain: the RAM ranking between Tauri and WinUI 3 on Windows, and whether WebView2 holds 120 Hz frame pacing under heavy progress traffic. Settle both with a one-day measurement spike before writing the production UI.
