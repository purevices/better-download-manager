# UI Technology Stack for a Premium, Animation-Rich Windows Download Manager (late 2026)

Research date: 2026-12-19. About 20 tool calls (searches and fetches). Sources are cited inline. Items marked "(background knowledge, not re-verified this session)" come from the researcher's prior knowledge and could not be checked against a live source within the tool budget. The report writer should treat them as lower confidence.

## 1. Per-stack comparison: startup, RAM, binary size, animation, GPU, productivity, maturity

### Takeaway
No public benchmark puts all of these stacks side by side on Windows under the same conditions. The figures below come from separate tests. Tauri 2 typically uses 2–4x less RAM than Electron and has a much smaller bundle, but startup time is roughly the same. WinUI 3 with Native AOT starts fastest of the .NET options. The big framework news of 2026 is that Flutter (3.47) and Avalonia (12.x) both matured on Windows: Flutter now uses Impeller by default, and Avalonia can render at the display's maximum refresh rate. Zed's GPUI now has a DirectX 11 Windows backend, but it is still a young, sparsely documented toolkit.

### Cited Findings

**Tauri 2 vs Electron (RAM, size, startup)**
- Hopp benchmark (July 2025, macOS, a single run, with six windows open): Tauri about 172 MB vs Electron about 409 MB. Bundle size was 8.6 MiB for Tauri vs 244 MiB for Electron. The startup difference was "negligible". The author says to take the numbers "with a grain of salt". The first Tauri build took about 81 s vs about 16 s for Electron. **Flag: measured on macOS (WKWebView), not WebView2 on Windows.** — [DEV/Hopp](https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4)
- Tech Insider (Tauri 2.x vs Electron 34.x): idle memory 42 MB (Tauri) vs 168 MB (Electron). It also notes that results vary with app complexity. — [Tech Insider](https://tech-insider.org/tauri-vs-electron-desktop-app-framework-2026/)
- Better Stack (updated July 2026): startup 311 ms (Tauri) vs 273 ms (Electron), so Electron was slightly faster in this test. Tauri idle memory was about 109 MB. — [Better Stack](https://betterstack.com/community/guides/scaling-nodejs/tauri-vs-electron-vs-deno-vs-electrobun/)
- Tauri's own GitHub benchmark issue questions how memory is measured, and notes that Tauri memory "seem[s] to increase very rapidly given actual real-world usage". — [tauri-apps/tauri #5889](https://github.com/tauri-apps/tauri/issues/5889)
- A counter-view argues that many articles exaggerate how much lighter Tauri is, since the system webview still runs Chromium (on Windows) in separate processes. — [DEV/vorillaz](https://dev.to/vorillaz/tauri-vs-electron-a-technical-comparison-5f37)
- Microsoft's WebView2 docs say WebView2 uses the GPU by default, and that GPU drivers plus extra buffers need additional memory. — [Microsoft Learn: WebView2 performance](https://learn.microsoft.com/microsoft-edge/webview2/concepts/performance)

**Electron's RAM reputation (2025–2026)**
- In December 2025, Discord admitted its Windows app's RAM use was excessive. It began testing auto-restart when RAM goes above 4 GB, while saying normal use should stay under 1 GB. — [Windows Latest](https://www.windowslatest.com/2025/12/06/discord-admits-its-windows-11-app-is-a-resource-hog-tests-auto-restart-when-ram-usage-exceeds-4gb); [AlternativeTo](https://alternativeto.net/news/2025/12/discord-admits-excessive-ram-usage-on-windows-app-and-tests-auto-restarts-as-temporary-fix)
- In November 2026, Windows Central reported that Discord had rebuilt its desktop app in Rust, "cutting memory usage". The article excerpt names no UI framework and gives no numbers. Another source claims a Rust/GPUI rebuild using 290 MB vs 1–2 GB, but that comes from a screenshot, not a controlled benchmark. **Unverified: do not state that Discord uses GPUI without a primary source.** — [Windows Central](https://www.windowscentral.com/microsoft/microsoft-teams/discord-is-ditching-electron-and-the-result-is-a-faster-app-that-uses-less-ram); [HWBusters](https://hwbusters.com/?p=122173)
- Late 2025 coverage tied rising RAM prices to the memory use of Electron and WebView apps (WhatsApp, Discord, Teams). — [Windows Latest](https://windowslatest.com/2025/12/07/ram-prices-soar-but-popular-windows-11-apps-are-using-more-ram-due-to-electron-web-components)
- Microsoft Teams moved to WebView2. A GigaOm report commissioned by Microsoft found idle memory down 42%. This is a vendor-commissioned figure. — (as summarized in search results; primary report not fetched)

**WinUI 3 / Windows App SDK**
- Windows App SDK 1.6 added Native AOT. In Microsoft's Contoso Camera sample, startup dropped about 50% and the package got substantially smaller. Microsoft notes that results may vary. — [Windows Report](https://windowsreport.com/microsoft-unveils-windows-app-sdk-1-6-with-native-aot-support-improved-controls-and-more/); [TechSpot](https://techspot.com/news/104744-windows-app-sdk-update-delivers-incredible-performance-gains.html)
- An independent measurement on Zenn (.NET 8) found a WinUI 3 Native AOT self-contained app had about 0.1–0.2 s startup overhead, vs about 0.5–0.6 s for WPF. This was a single test. — [Zenn](https://zenn.dev/suusanex/articles/f642d91df412c9?locale=en)
- Microsoft's WinUI 3 framework work cut the time File Explorer spends running WinUI code at launch by 25%. — [TweakTown](https://www.tweaktown.com/news/111592/microsoft-is-improving-the-responsiveness-of-windows-11-with-winui-3/index.html)
- The system backdrop docs (updated 2026-08-19) mention **Windows App SDK 2.0**, which adds `SystemBackdropElement` for applying Mica or Acrylic to any XAML region with a CornerRadius. This suggests WinAppSDK 2.0 had shipped by late 2026. — [Microsoft Learn: System backdrops](https://learn.microsoft.com/en-us/windows/apps/develop/ui/system-backdrops)

**Flutter for Windows**
- Flutter 3.47 (around August 2026) made Impeller the default renderer on Windows, macOS and Linux. Opting out with `--no-enable-impeller` is still possible but will be removed in a future release. — [Flutter docs: Impeller](https://docs.flutter.dev/perf/impeller); [What's new in Flutter 3.47](https://flutter.dev/blog/whats-new-in-flutter-3-47)
- A third-party guide says that on desktop, Impeller runs its GLES backend on the same GL context Skia used, and that the visible changes are mostly in text rendering and anti-aliasing. The same guide contradicts itself about the backend, so this is low confidence. — [startdebugging.net](https://startdebugging.net/2026/10/migrate-a-flutter-windows-or-linux-desktop-app-to-impeller/)
- **Outdated-source flag:** a February 2026 blog said the Windows Impeller work was "still in progress". That is superseded by 3.47. — [Ditto blog](https://www.ditto.com/blog/the-future-is-bright-for-flutter-in-2026)

**Avalonia**
- Avalonia 12 rebuilt the renderer. The 12.1 notes list Windows "support for rendering at max refresh rate of current displays" and reduced premultiplied-alpha overhead. 12.1.4 drives Win32 composition effects from render-thread scene information. — [Avalonia 12.1 blog](https://avaloniaui.net/blog/release-12-1); [Avalonia 12 blog](https://avaloniaui.net/blog/avalonia-12); [12.1.4 release](https://newreleases.io/project/github/AvaloniaUI/Avalonia/release/12.1.4)
- Avalonia's composition animations are "a code-driven animation system that runs directly on the render thread" with an API similar to UWP/WinUI Composition. — [Avalonia docs](https://docs.avaloniaui.net/docs/graphics-animation/composition-animations)

**GPUI (Zed) and Rust-native UIs**
- Zed's Windows port first used a Vulkan backend (Blade). Users on machines without working Vulkan couldn't run it, so Zed wrote a DirectX 11 renderer (commit #34374). There were also ARM64 problems. — [Zed Windows progress report](https://zed.dev/blog/windows-progress-report); [The Register](https://www.theregister.com/2025/08/22/everything_is_different_on_windows/); [commit](https://git.secluded.site/zed/commit/15ad9863296d427966098f6b9864d5b819725101)
- GPUI's 120 FPS engineering is documented for the Metal (macOS) pipeline. I found no source confirming 120 Hz frame pacing on Windows. — [Zed: 120fps](https://zed.dev/blog/120fps)
- GPUI moved to its own repository, and Zed publishes "This Month in GPUI" (November 2026). This points to growing use outside Zed, but it is still pre-1.0 (crate 0.2.x). — [Zed: GPUI own repo](https://zed.dev/blog/gpui-own-repository); [This month in GPUI 2026-11](https://zed.dev/blog/this-month-in-gpui-2026-11); [docs.rs gpui 0.2.2](https://docs.rs/crate/gpui/0.2.2/source/src/platform/windows/platform.rs)

**Compose Multiplatform (AB Download Manager)**
- LinuxLinks measured AB Download Manager at about 637 MB with ps_mem, "not particularly lean". No version or test conditions were given. — [LinuxLinks](https://linuxlinks.com/ab-download-manager-manage-organize-downloading-files/2)

### Inferences
- **RAM ranking, from inference and scattered sources, roughly lowest to highest:** native Win32/C++ and Rust-native (Slint, egui, GPUI) < WinUI 3 Native AOT ≈ Avalonia AOT ≈ Flutter < Tauri (WebView2 processes) < Compose Desktop (JVM) ≈ Electron. Tauri's RAM advantage over Electron on Windows is smaller than on macOS or Linux, because WebView2 is also Chromium. Most of the gain comes from no bundled Node, a shared runtime, and a smaller installer. The WebView2 runtime is evergreen and shared, and Tauri installers are typically a few MB to about 10 MB.
- No source gives Windows-specific, like-for-like numbers across all candidates. A real decision should rest on a one-day spike: build the same 200-row list and spring-animated detail panel in the top 2–3 stacks, then measure idle and working set in Task Manager (private working set) plus PresentMon frame times.
- **Productivity:** Tauri + React/Svelte/Solid has the largest ecosystem of animation and UI tooling. WinUI 3 has the best Windows-native integration but is Windows-only, with a XAML toolchain that has a reputation for friction. GPUI has the steepest learning curve and the thinnest docs.

### Gaps
- No Windows-specific, same-hardware benchmark compares WinUI 3, Avalonia, Flutter, Qt, Slint, GPUI and Tauri for idle RAM and cold start.
- No Flutter Windows RAM or startup numbers after 3.47 (Impeller) were found.
- No Qt 6/QML, Slint, egui or iced Windows benchmarks were fetched (tool budget).
- .NET MAUI and WPF-UI were not researched in this session. (Background knowledge, not re-verified: MAUI on Windows runs on WinUI 3, so it inherits WinUI's capabilities plus abstraction overhead and is generally a worse choice than WinUI 3 directly for a Windows-only app. WPF-UI, lepoco/wpfui, gives WPF a Fluent/Mica look, but WPF's DirectX 9-era renderer has weak high-refresh composition and no native spring animations.)
- Uno Platform was not researched.

## 2. Which stacks can do iOS-like interruptible spring physics and "Liquid Glass"/backdrop blur on Windows? What does backdrop-filter cost in WebView2?

### Takeaway
Real interruptible, velocity-preserving springs are available in three places: on the web through Motion (formerly Framer Motion), in WinUI or Windows.UI.Composition through the NaturalMotion spring classes (these run off the UI thread in the system compositor), and natively in Flutter, Qt/QML and Avalonia. CSS `linear()` can play a spring curve but cannot keep velocity when an animation is interrupted. For "glass", Windows gives you OS-level Mica and Acrylic window backdrops, and Tauri, WinUI and others can expose them. True in-content refractive "Liquid Glass" is macOS 26 only. On Windows it has to be approximated with backdrop blur, which costs GPU time and degrades badly under software rendering, for example over RDP.

### Cited Findings
**Web (Tauri/Electron)**
- Motion springs take `stiffness`, `damping`, `mass`, `bounce` (−1..1) and `visualDuration`. A `visualDuration` spring "incorporates the velocity of an animation or gesture it interrupts", with `velocity` defaulting to the current value's velocity. A `duration`-based spring always starts from rest. Motion can also generate CSS transitions or `linear()` easing from a spring. — [motion.dev/docs/spring](https://motion.dev/docs/spring)
- CSS `linear()` can recreate bounce and spring curves (unlike `cubic-bezier`). Chrome and Edge have supported it since 113 and Firefox since 112. Curves are usually generated with tools. For "high-fidelity physics" Chrome suggests JS libraries like Motion or GSAP. — [Chrome: linear() easing](https://developer.chrome.com/docs/css-ui/css-linear-easing-function); [Chrome: Physics-based easing](https://developer.chrome.com/docs/modern-web-guidance/guides/ui-behaviors/physics-based-easing)
- I found no WebView2-specific `backdrop-filter` benchmarks. Browser bug trackers show backdrop blur depends on the GPU. Firefox recorded about 2x Chrome's GPU use for an animated backdrop blur, Chromium handles CPU fallback better than Firefox, and blur is "laggy when GPU acceleration isn't available". Chrome's own animated-blur write-up shows long GPU-busy periods. — [Mozilla bug 1769944](https://bugzilla.mozilla.org/show_bug.cgi?id=1769944); [Red Hat bug 2395768](https://bugzilla.redhat.com/show_bug.cgi?id=2395768); [Chrome: animated blur](https://developer.chrome.com/blog/animated-blur.md.txt)

**WinUI 3 / Windows Composition**
- `SpringVector3NaturalMotionAnimation` is "a spring physics-based animation" with `DampingRatio`, `Period`, `InitialValue`, `FinalValue` and `InitialVelocity`. It is created via `Compositor.CreateSpringVector3Animation` and has been available since the Windows 10 Fall Creators Update. — [Microsoft Learn API](https://learn.microsoft.com/en-us/uwp/api/windows.ui.composition.springvector3naturalmotionanimation); [Spring animations guide](https://learn.microsoft.com/en-us/WINDOWS/APPS/develop/composition/spring-animations); [Natural motion](https://learn.microsoft.com/en-us/WINDOWS/APPS/develop/composition/natural-animations)
- Every CompositionObject has an `ImplicitAnimations` collection, so animations run automatically when a property changes. — [NaturalMotionAnimation](https://learn.microsoft.com/en-us/uwp/api/windows.ui.composition.naturalmotionanimation); [Motion in practice](https://learn.microsoft.com/en-us/windows/apps/develop/motion/motion-in-practice)
- Microsoft says Mica "is designed for performance as it only captures the background wallpaper once" and recommends it for the base layer and title bar. Acrylic is semi-transparent frosted glass, meant for transient, light-dismiss surfaces. WinAppSDK 2.0 adds `SystemBackdropElement`, which applies Mica or Acrylic to arbitrary rounded regions inside the app. This is the closest native Windows equivalent of in-content glass cards. — [Microsoft Learn: System backdrops](https://learn.microsoft.com/en-us/windows/apps/develop/ui/system-backdrops)

**Tauri window effects**
- The Tauri `Effect` enum includes Mica (Windows 11 only), Acrylic (Windows 10/11, "bad performance when resizing/dragging the window on Windows 10 v1903+ and Windows 11 build 22000"), Blur (poor resize/drag performance on Windows 11 22621), Tabbed/TabbedDark/TabbedLight (Windows 11), and `liquidGlassRegular`/`liquidGlassClear` (**macOS 26+ only**). — [Tauri JS API: window](https://v2.tauri.app/reference/javascript/api/namespacewindow/)
- The `window-vibrancy` crate supports blur, acrylic and mica on Windows, and vibrancy plus Liquid Glass on macOS 26+. On Windows 11 22523+, Mica uses `DwmSetWindowAttribute` with `DWMSBT_MAINWINDOW`. It needs a transparent webview background. — [window-vibrancy](https://docsearch.algolia.com/mcp/docs/repo/tauri-apps/window-vibrancy); [tauri-plugin-vibrancy](https://github.com/tauri-apps/tauri-plugin-vibrancy)

**Avalonia, Qt, Flutter**
- Avalonia composition animations run on the render thread with a WinUI-like API. — [Avalonia docs](https://docs.avaloniaui.net/docs/graphics-animation/composition-animations)
- Qt Quick has `SpringAnimation` (QML type). Background knowledge, not re-verified: it uses spring/damping/mass parameters and retargets smoothly. Flutter has `SpringSimulation` and `SpringDescription` in the physics library, with velocity-preserving animation controllers. — (no source fetched this session)

### Inferences
- **Best "iOS feel" on Windows:**
  - (a) Tauri/WebView2 + Motion. Its springs are interruptible and carry velocity, and it has layout and shared-element animations (`layout`/`layoutId`, background knowledge). It also benefits from Chromium's compositor-thread transform and opacity animation.
  - (b) WinUI 3 Composition springs. These run in the OS compositor (DWM-adjacent), so frame pacing holds even when the UI thread is busy, which is the strongest guarantee for jank-free motion. The API is lower-level and more verbose.
  - (c) Flutter. Its physics simulations are mature, and Impeller is now default on Windows.
- In WebView2, animate only `transform` and `opacity` to stay on the compositor. Use `backdrop-filter: blur()` sparingly: a few static surfaces such as the title bar or a modal sheet, never per row in a list of hundreds, and never animate blur radius. Prefer OS Mica behind a transparent webview for the window base. Mica is cheap because it samples the wallpaper once. Offer a "reduce transparency" fallback that also respects Windows' Transparency effects setting.
- A black-and-white aesthetic works well here. Mica Alt with dark or light tint plus flat monochrome surfaces avoids heavy blur entirely, saving GPU cost while still looking native to Windows 11.

### Gaps
- No measured WebView2 `backdrop-filter` frame-time or GPU numbers exist. Measure locally with PresentMon or Edge DevTools.
- No confirmation of 120 Hz frame pacing for WebView2, GPUI or Flutter on Windows was found. Avalonia 12.1 explicitly claims max-refresh rendering.
- Motion `layoutId` shared-element docs and Motion's license (MIT, background knowledge) were not fetched.

## 3. OS integration: custom chrome, Mica/Acrylic, tray, notifications, taskbar progress, jump lists, autostart, auto-update

### Takeaway
WinUI 3 integrates most fully with the Windows shell, because it is Microsoft's own stack: Mica/Acrylic, title bar customization, and the full Win32/WinRT surface. Tauri 2 covers almost all of the list through core APIs and official plugins, including a built-in `setProgressBar` (taskbar progress) and Mica/Acrylic effects. Jump lists are the main item you'd write by hand, in Rust via the `windows` crate. Flutter, Qt and Rust-native toolkits depend on community packages or direct Win32 calls.

### Cited Findings
- Tauri's Window API lists `setProgressBar`, `setEffects`, `setDecorations`, `startDragging`, `setOverlayIcon` and `setBadgeCount` (`setBadgeCount` is unsupported on Windows, so use `setOverlayIcon` instead). — [Tauri JS API: window](https://v2.tauri.app/reference/javascript/api/namespacewindow/)
- Tauri's tray is part of core (`tray-icon` feature). — [docs.rs tauri 2.11.2 tray](https://docs.rs/crate/tauri/2.11.2/source/src/tray/plugin.rs); [DEV guide](https://dev.to/hiyoyok/complete-guide-to-building-a-macos-menu-bar-app-with-tauri-v2-aji)
- `tauri-plugin-taskbar` 0.1.0, a community plugin, adds Windows thumbnail toolbar buttons (prev/play-pause/next). That could serve as pause/resume-all for a download manager. — [docs.rs tauri-plugin-taskbar](https://docs.rs/crate/tauri-plugin-taskbar/0.1.0)
- WinUI 3: `Window.SystemBackdrop` supports MicaBackdrop (Base and BaseAlt) and DesktopAcrylicBackdrop. The MicaController and DesktopAcrylicController give fine control (tint, luminosity, fallback color) and need a `SystemBackdropConfiguration` to track activation and theme. — [Microsoft Learn: System backdrops](https://learn.microsoft.com/en-us/windows/apps/develop/ui/system-backdrops)
- Microsoft documents Mica for plain Win32 apps, which makes it reachable from any stack that can get an HWND: Qt, Flutter, Slint, GPUI, Avalonia. — [Microsoft Learn: System backdrops (linked "Apply Mica in Win32 desktop apps")](https://learn.microsoft.com/en-us/windows/apps/develop/ui/system-backdrops)

### Inferences
- Background knowledge, not re-verified this session:
  - Tauri 2 has official plugins for notifications (`tauri-plugin-notification`), autostart (`tauri-plugin-autostart`), signed auto-update (`tauri-plugin-updater`), single-instance, deep-link (for `magnet:` or custom protocol handlers), global-shortcut, clipboard and window-state. Frameless windows use `decorations: false` plus `data-tauri-drag-region`. Windows 11 Snap Layouts on a custom maximize button need extra work (hit-testing `HTMAXBUTTON`).
  - WinUI 3 has `ExtendsContentIntoTitleBar`/`AppWindowTitleBar` (Snap Layouts work natively), `AppNotificationManager` for toasts, and direct `ITaskbarList3` and JumpList via WinRT/COM. Auto-update is via MSIX/App Installer, or Velopack for unpackaged apps.
  - Flutter on Windows relies on community packages (`window_manager`, `tray_manager`, `flutter_acrylic`, `local_notifier`, `launch_at_startup`, `auto_updater`/WinSparkle).
- For a download manager, add-ons like browser-extension handoff, `magnet:`/protocol registration and clipboard monitoring are equally easy in Rust (Tauri) or C# (WinUI). In Rust they can live in the same binary as the engine.

### Gaps
- Exact docs for Tauri's `setProgressBar` signature and states (Normal, Indeterminate, Paused, Error) were truncated in the fetch.
- Jump-list support in Tauri, Flutter and Avalonia was not verified.
- Snap Layouts behavior with frameless windows in each stack was not verified.

## 4. How real modern apps do it

### Takeaway
Open-source download managers have split across stacks: Gopeed uses Flutter with a Go engine over HTTP, AB Download Manager uses Compose Multiplatform/JVM and was measured as heavy at about 637 MB, and Motrix uses Electron with aria2. The "premium feel" leaders are mostly Electron (Linear, Notion, Discord historically) or custom GPU-native (Zed/GPUI). Discord reportedly moved its desktop app away from Electron to Rust in late 2026.

### Cited Findings
- **Gopeed:** Go backend and Flutter frontend talking over HTTP: a unix socket on Unix, TCP on Windows. Over 24.6k stars in early 2026, and v1.9.3 in March 2026. — [Gopeed README](https://raw.githubusercontent.com/GopeedLab/gopeed/main/README.md); [DEV review](https://dev.to/pickuma/gopeed-review-a-fast-scriptable-no-bloat-download-manager-for-developers-4e8l)
- **AB Download Manager:** Compose Multiplatform (Android, Windows, Linux, Mac). Measured at about 637 MB with ps_mem (undated). — [AB DM README](https://cdn.jsdelivr.net/gh/amir1376/ab-download-manager@master/README.md); [LinuxLinks](https://linuxlinks.com/ab-download-manager-manage-organize-downloading-files/2)
- **Zed:** GPUI, with a DirectX 11 renderer on Windows. — [Zed Windows progress report](https://zed.dev/blog/windows-progress-report)
- **Discord:** Electron client with RAM problems (December 2025), then a reported Rust rewrite (November 2026; no framework named in the excerpt). — [Windows Latest](https://www.windowslatest.com/2025/12/06/discord-admits-its-windows-11-app-is-a-resource-hog-tests-auto-restart-when-ram-usage-exceeds-4gb); [Windows Central](https://www.windowscentral.com/microsoft/microsoft-teams/discord-is-ditching-electron-and-the-result-is-a-faster-app-that-uses-less-ram)
- **Microsoft Teams:** moved to WebView2, with a vendor-commissioned 42% idle-memory reduction (from search summaries).

### Inferences
- Background knowledge, not re-verified:
  - Motrix is Electron + Vue driving aria2 over JSON-RPC.
  - The Files app (files-community/Files) is C#/WinUI 3 and has a history of startup and memory complaints, which shows WinUI 3 is not automatically light.
  - Clash Verge Rev and Spacedrive use Tauri (Spacedrive with React).
  - Raycast for Windows is reported to be built on a web/React UI with a native shell.
  - The Browser Company's Arc for Windows used Swift on Windows with WinRT/WinUI bindings. The company later shifted focus to Dia, so Arc for Windows is not a model to copy.
  - Warp is Rust with a custom GPU UI.
  - Linear and Notion are Electron.
- The lesson: the polished feel of Linear and Raycast comes from design and motion discipline, not from the framework. Web stacks reach that level when animations stay on the compositor and lists are virtualized.

### Gaps
- Raycast for Windows's stack, Arc for Windows' current status, and Spacedrive's and Clash Verge's current frameworks were not verified this session.
- No memory figures for Gopeed on Windows were found.

## 5. UI ↔ download engine communication and high-frequency progress streaming

### Takeaway
Keep the engine in-process (Tauri + Rust) or out-of-process over a local socket or named pipe. Either way, never push every byte-count event to the UI. Aggregate engine-side, emit coalesced batched snapshots at 10–30 Hz (or once per requestAnimationFrame), and render only visible rows with a virtualized list. In Tauri, use **Channels** for this, not the event system.

### Cited Findings
- Tauri docs: "The event system is not designed for low latency or high throughput situations." Event payloads are JSON strings. "Channels are designed to be fast and deliver ordered data" and are used internally for streaming such as download progress. The docs' own example streams `DownloadEvent::Progress` through a `Channel<DownloadEvent>` passed from the frontend to a Rust command. — [Tauri: Calling the frontend from Rust](https://v2.tauri.app/develop/calling-frontend/)
- Gopeed uses HTTP between its Flutter UI and Go engine, over TCP on Windows. — [Gopeed README](https://raw.githubusercontent.com/GopeedLab/gopeed/main/README.md)

### Inferences
- **Recommended pattern** (engineering inference):
  1. The engine keeps per-download atomic counters.
  2. A single aggregator task ticks every 33–100 ms and computes speed with an EMA, ETA and percentage.
  3. It sends one batched delta message containing only the downloads that changed: `[{id, bytes, speed, state}]`, using compact arrays or MessagePack if JSON cost shows up.
  4. The UI stores it in a normalized store (Zustand, Jotai, Solid store or a Svelte rune) keyed by id, so only the affected row components re-render.
  5. A virtualized list (TanStack Virtual, react-window, or Solid/Svelte equivalents) renders about 20–40 visible rows.
  6. Progress bars animate with `transform: scaleX()` on the compositor, smoothing between ticks via a CSS transition or a Motion spring on the value.

  60 updates/sec × hundreds of downloads sent unbatched would flood the IPC bridge and the React reconciler. Batching to about 20 Hz is visually indistinguishable once the bar is interpolated.
- **Out-of-process engine** (Go, C++, or a separate Rust daemon so downloads survive UI restarts):
  - Named pipes or loopback with JSON-RPC (the aria2 model) or gRPC work fine. Named pipes avoid firewall prompts and port conflicts on Windows.
  - A Tauri sidecar can host the engine binary.
  - For WinUI, Avalonia or Flutter, the same batching applies. WinUI's `ItemsRepeater`/`ListView` and Flutter's `ListView.builder` are virtualized by default.
- An in-process Rust engine in Tauri removes serialization hops, and lets the engine and UI host share one binary and one installer.

### Gaps
- No published benchmark of Tauri Channel throughput (messages/sec or MB/s) on Windows was found.
- No public data on WebView2 IPC latency vs named pipes was found.

## 6. Recommendation for a solo or small team: "iOS-quality animation" plus "fast and light"

### Takeaway
**Primary recommendation: Tauri 2 + Rust download engine (in-process) + SolidJS or Svelte 5 (or React if the team knows it) + Motion for springs and layout transitions + OS Mica/Acrylic via `setEffects`.** This combination has the richest animation tooling, the fastest iteration, a small installer, and RAM far below Electron. Every OS integration item is covered, and the engine shares a language with the shell. **Runner-up for maximum native polish and lowest resource use on Windows only: WinUI 3 (C#, Native AOT) with Composition spring animations.** **Watch list:** GPUI, for teams willing to bet on a pre-1.0 toolkit to get the lightest footprint; Flutter 3.47+ (Impeller default) if cross-platform with physics-based motion matters; Avalonia 12.1 for .NET teams wanting cross-platform with max-refresh rendering.

### Cited Findings
- Tauri has a much smaller bundle and RAM than Electron, with comparable startup. — [DEV/Hopp](https://dev.to/gethopp/tauri-vs-electron-performance-bundle-size-and-the-real-trade-offs-1el4); [Better Stack](https://betterstack.com/community/guides/scaling-nodejs/tauri-vs-electron-vs-deno-vs-electrobun/)
- Motion springs are interruptible and preserve velocity. — [motion.dev](https://motion.dev/docs/spring)
- Tauri has Channels built for streaming download progress, plus window effects (Mica/Acrylic) and taskbar progress. — [Tauri calling frontend](https://v2.tauri.app/develop/calling-frontend/); [Tauri window API](https://v2.tauri.app/reference/javascript/api/namespacewindow/)
- WinUI 3: Native AOT startup gains, Composition springs, and first-class Mica/Acrylic, including per-element backdrops in WinAppSDK 2.0. — [Windows Report](https://windowsreport.com/microsoft-unveils-windows-app-sdk-1-6-with-native-aot-support-improved-controls-and-more/); [Spring animations](https://learn.microsoft.com/en-us/WINDOWS/APPS/develop/composition/spring-animations); [System backdrops](https://learn.microsoft.com/en-us/windows/apps/develop/ui/system-backdrops)

**Licensing (the app is free)**
- **Slint:** GPLv3, a Royalty-free license (free for proprietary desktop, mobile and web, but you **must display the AboutSlint widget or attribution**, and embedded is excluded), or a commercial license. The terms changed between v1.0.1 (badge on a public webpage) and v2.0 (AboutSlint in an About screen). — [Slint Royalty-free 2.0](https://unpkg.com/slint-ui@1.12.0/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md); [Slint LICENSE.md](https://raw.githubusercontent.com/slint-ui/slint/HEAD/LICENSE.md)
- **Qt:** LGPLv3 requires that users can replace or relink Qt (in practice dynamic linking), shipping the LGPL text, and a prominent notice. Some modules are GPL-only (Qt Charts, Data Visualization, Virtual Keyboard). Non-compliant apps "may not be distributed". The commercial license removes these obligations. — [Qt LGPL obligations](https://www.qt.io/development/open-source-lgpl-obligations); [Qt FAQ 3.7](https://www.qt.io/faq/3.7.-what-are-my-obligations-when-using-qt-under-the-lgpl)
- Background knowledge, not re-verified: Tauri (MIT/Apache-2.0), Electron (MIT), Flutter (BSD-3), Avalonia (MIT core; some "Accelerate" add-ons are paid), WinUI 3/Windows App SDK (MIT, OSS), GPUI (Apache-2.0), egui and iced (MIT/Apache), Motion (MIT), GSAP (free for all uses, including commercial, since Webflow's 2025 change).

### Inferences
- **Why Tauri over WinUI for this brief:**
  - The brief puts "iOS-quality spring/fluid animations" first, and the web ecosystem has the most mature high-level tools for them. Motion's layout/`layoutId` shared-element transitions, gesture-driven drag with velocity handoff, and `AnimatePresence` exit animations have no equally ergonomic equivalent in WinUI XAML. There, connected animations and Composition springs exist but are verbose.
  - A Rust download engine in the same process, with typed commands and Channels, is very productive for one developer.
- **When WinUI 3 wins:** the developer is a C# or C++ person, wants the absolute lowest RAM and startup on Windows, wants animations guaranteed to stay smooth under UI-thread load (the compositor runs them), and accepts being Windows-only.
- **Why not Electron:** it brings no animation advantage over Tauri, since both are Chromium on Windows, but costs about 2–4x the RAM and a 100+ MB installer. A download manager is a tray-resident app that runs all day, so idle RAM matters a lot.
- **Why not GPUI, Slint or egui as the primary choice:**
  - GPUI is pre-1.0 with sparse docs, and Windows 120 Hz pacing is unconfirmed.
  - egui is immediate-mode, which makes iOS-style polish hard.
  - iced has limited animation primitives (background knowledge).
  - Slint's royalty-free license needs attribution in the UI, and its animation system is declarative but less physics-rich (background knowledge).
- **Why not Compose Multiplatform:** the JVM footprint (about 637 MB measured for AB DM) contradicts "light".
- **Tauri mitigation checklist:**
  - Use Solid or Svelte (less reconciliation overhead than React for high-frequency updates).
  - Virtualize lists.
  - Animate only transform and opacity.
  - Use OS Mica for the base material, and CSS blur only on 1–2 static surfaces.
  - Use Channels with batched progress at 15–30 Hz.
  - Lazy-load secondary routes for faster first paint.
  - Hide the window until the first frame is ready, to avoid the white WebView2 flash.
  - Keep the engine alive when the window closes (tray mode). Consider destroying the webview when the window is hidden to bring background RAM down to near engine-only levels.

### Gaps
- No head-to-head Windows benchmark validates the RAM ranking. Recommend a measurement spike.
- No source confirms whether WebView2 holds 120/144 Hz frame pacing for Motion-driven (JS main-thread) animations under heavy IPC load. Motion uses WAAPI for some properties (background knowledge), which helps, but this should be measured.
- Uno Platform, .NET MAUI, WPF-UI, iced and egui were not researched in depth this session.
