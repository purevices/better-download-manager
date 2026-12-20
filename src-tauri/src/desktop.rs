mod power;
mod updates;
use crate::{engine::*, extension, platform};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::{Emitter, Manager, RunEvent, State, ipc::Channel, webview::PageLoadEvent};

#[derive(Default)]
struct Page(Arc<AtomicU64>);

struct ExtBridge {
    tracker: Arc<extension::ConnectionTracker>,
    data_dir: parking_lot::Mutex<Option<PathBuf>>,
}

impl Default for ExtBridge {
    fn default() -> Self {
        Self {
            tracker: Arc::new(extension::ConnectionTracker::new()),
            data_dir: parking_lot::Mutex::new(None),
        }
    }
}

impl ExtBridge {
    fn dir<R: tauri::Runtime>(&self, app: &tauri::AppHandle<R>) -> Result<PathBuf, String> {
        if let Some(d) = self.data_dir.lock().clone() {
            return Ok(d);
        }
        app.path().app_data_dir().map_err(|e| e.to_string())
    }
}

#[tauri::command]
async fn subscribe_events(
    engine: State<'_, Engine>,
    page: State<'_, Page>,
    on_event: Channel<EngineEvent>,
) -> Result<(), String> {
    let generation = page.0.clone();
    let subscribed = generation.load(Ordering::Acquire);
    engine
        .subscribe(move |event| {
            generation.load(Ordering::Acquire) == subscribed && on_event.send(event).is_ok()
        })
        .await
}

#[tauri::command]
async fn list_downloads(engine: State<'_, Engine>) -> Result<Vec<Download>, String> {
    engine.list_downloads().await
}

#[tauri::command]
async fn probe_url(
    engine: State<'_, Engine>,
    url: String,
    headers: Option<Headers>,
) -> Result<ProbeResult, String> {
    engine.probe_url(url, headers).await
}

#[tauri::command]
async fn add_download(
    engine: State<'_, Engine>,
    request: AddDownloadRequest,
) -> Result<Download, String> {
    engine.add_download(request).await
}

#[tauri::command]
async fn pause_download(engine: State<'_, Engine>, id: String) -> Result<(), String> {
    engine.pause_download(id).await
}

#[tauri::command]
async fn resume_download(engine: State<'_, Engine>, id: String) -> Result<(), String> {
    engine.resume_download(id).await
}

#[tauri::command]
async fn remove_download(
    engine: State<'_, Engine>,
    id: String,
    delete_file: bool,
) -> Result<(), String> {
    engine.remove_download(id, delete_file).await
}

#[tauri::command]
async fn refresh_url(engine: State<'_, Engine>, id: String, url: String) -> Result<(), String> {
    engine.refresh_url(id, url).await
}

#[tauri::command]
async fn pause_all(engine: State<'_, Engine>) -> Result<(), String> {
    engine.pause_all().await
}

#[tauri::command]
async fn resume_all(engine: State<'_, Engine>) -> Result<(), String> {
    engine.resume_all().await
}

#[tauri::command]
async fn set_file_limit(
    engine: State<'_, Engine>,
    id: String,
    rate: Option<u64>,
) -> Result<(), String> {
    engine.set_file_limit(id, rate).await
}

#[tauri::command]
async fn verify_download(
    engine: State<'_, Engine>,
    id: String,
    expected: String,
) -> Result<String, String> {
    engine.verify_download(id, expected).await
}

#[tauri::command]
async fn set_priority(
    engine: State<'_, Engine>,
    id: String,
    priority: Priority,
) -> Result<(), String> {
    engine.set_priority(id, priority).await
}

#[tauri::command]
async fn get_download_detail(
    engine: State<'_, Engine>,
    id: String,
) -> Result<DownloadDetail, String> {
    engine.get_download_detail(id).await
}

#[tauri::command]
async fn open_file(engine: State<'_, Engine>, id: String) -> Result<(), String> {
    let path = engine.file_path(id, true).await?;
    tokio::task::spawn_blocking(move || platform::open_file(&path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn show_in_folder(engine: State<'_, Engine>, id: String) -> Result<(), String> {
    let path = engine.file_path(id, false).await?;
    tokio::task::spawn_blocking(move || platform::show_in_folder(&path))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn get_settings(engine: State<'_, Engine>) -> Result<Settings, String> {
    engine.get_settings().await
}

#[tauri::command]
async fn update_settings(
    prefs: State<'_, Preferences>,
    engine: State<'_, Engine>,
    settings: Settings,
) -> Result<Settings, String> {
    let saved = engine.update_settings(settings).await?;
    prefs.apply(&saved);
    Ok(saved)
}

#[tauri::command]
async fn get_tool_status() -> Result<ToolStatus, String> {
    tokio::task::spawn_blocking(tool_status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_wifi_info() -> Result<Option<WifiInfo>, String> {
    tokio::task::spawn_blocking(platform::wifi_info)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn form_transfers(bridge: State<'_, ExtBridge>) -> Vec<extension::FormTransfer> {
    bridge.tracker.forms()
}

#[tauri::command]
async fn get_extension_status<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    bridge: State<'_, ExtBridge>,
) -> Result<extension::ExtensionStatus, String> {
    let dir = bridge.dir(&app)?;
    let tracker = bridge.tracker.clone();
    tokio::task::spawn_blocking(move || extension::status(&dir, &tracker))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn setup_extension<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    bridge: State<'_, ExtBridge>,
    custom_extension_ids: Option<Vec<String>>,
) -> Result<extension::ExtensionStatus, String> {
    let dir = bridge.dir(&app)?;
    let tracker = bridge.tracker.clone();
    tokio::task::spawn_blocking(move || extension::install(&dir, custom_extension_ids, &tracker))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn remove_extension_registration<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    bridge: State<'_, ExtBridge>,
) -> Result<extension::ExtensionStatus, String> {
    let dir = bridge.dir(&app)?;
    let tracker = bridge.tracker.clone();
    tokio::task::spawn_blocking(move || extension::uninstall(&dir, &tracker))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_extension_folder<R: tauri::Runtime>(
    firefox: Option<bool>,
    app: tauri::AppHandle<R>,
    bridge: State<'_, ExtBridge>,
) -> Result<(), String> {
    let dir = bridge.dir(&app)?;
    let ext_dir = if firefox.unwrap_or(false) {
        extension::firefox_dir(&dir)
    } else {
        extension::extension_dir(&dir)
    };
    tokio::task::spawn_blocking(move || {
        if !ext_dir.exists() {
            extension::extract_extension_bundle(&dir)?;
        }
        platform::show_in_folder(&ext_dir)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_browser_extensions_page(browser: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || extension::open_extensions_page(&browser))
        .await
        .map_err(|e| e.to_string())?
}

fn with_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .manage(Page::default())
        .manage(Preferences::default())
        .manage(power::Power::default())
        .manage(ExtBridge::default())
        .on_page_load(|webview, load| {
            if webview.label() == "main" && load.event() == PageLoadEvent::Started {
                webview.state::<Page>().0.fetch_add(1, Ordering::AcqRel);
            }
        })
        .invoke_handler(tauri::generate_handler![
            updates::update_support,
            updates::check_update,
            updates::install_update,
            updates::open_releases,
            power::arm_power,
            power::power_status,
            window_ready,
            quit_app,
            subscribe_events,
            list_downloads,
            probe_url,
            add_download,
            pause_download,
            resume_download,
            remove_download,
            refresh_url,
            pause_all,
            resume_all,
            set_file_limit,
            verify_download,
            set_priority,
            get_download_detail,
            open_file,
            show_in_folder,
            get_settings,
            update_settings,
            get_wifi_info,
            get_tool_status,
            form_transfers,
            get_extension_status,
            setup_extension,
            remove_extension_registration,
            open_extension_folder,
            open_browser_extensions_page,
        ])
}

#[derive(Default)]
struct Preferences {
    close_to_tray: std::sync::atomic::AtomicBool,
    notifications: std::sync::atomic::AtomicBool,
    clipboard: std::sync::atomic::AtomicBool,
    tray_ready: std::sync::atomic::AtomicBool,
    minimized: std::sync::atomic::AtomicBool,
    exiting: std::sync::atomic::AtomicBool,
}

impl Preferences {
    fn apply(&self, s: &Settings) {
        self.close_to_tray.store(s.close_to_tray, Ordering::Release);
        self.notifications.store(s.notifications, Ordering::Release);
        self.clipboard.store(s.monitor_clipboard, Ordering::Release);
    }
}

fn reveal<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    app.state::<Preferences>()
        .minimized
        .store(false, Ordering::Release);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[tauri::command]
fn window_ready<R: tauri::Runtime>(app: tauri::AppHandle<R>) {
    if !app.state::<Preferences>().minimized.load(Ordering::Acquire) {
        reveal(&app);
    }
}

#[tauri::command]
fn quit_app<R: tauri::Runtime>(app: tauri::AppHandle<R>) {
    if app
        .state::<Preferences>()
        .exiting
        .swap(true, Ordering::AcqRel)
    {
        return;
    }
    tauri::async_runtime::spawn(async move {
        if let Err(error) = app.state::<Engine>().shutdown().await {
            eprintln!("Could not save all downloads during shutdown: {error}");
        }
        app.exit(0);
    });
}

fn install_tray(app: &tauri::App) -> tauri::Result<()> {
    use tauri::{
        menu::MenuBuilder,
        tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    };
    let menu = MenuBuilder::new(app)
        .text("open", "Open Better Download Manager")
        .separator()
        .text("pause", "Pause all")
        .text("resume", "Resume all")
        .separator()
        .text("quit", "Quit")
        .build()?;
    let Some(icon) = app.default_window_icon() else {
        return Ok(());
    };
    TrayIconBuilder::with_id("bdm")
        .icon(icon.clone())
        .tooltip("Better Download Manager")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => reveal(app),
            "quit" => quit_app(app.clone()),
            op @ ("pause" | "resume") => {
                let engine = app.state::<Engine>().inner().clone();
                let pause = op == "pause";
                tauri::async_runtime::spawn(async move {
                    let result = if pause {
                        engine.pause_all().await
                    } else {
                        engine.resume_all().await
                    };
                    if let Err(e) = result {
                        eprintln!("Tray action failed: {e}");
                    }
                });
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                reveal(tray.app_handle());
            }
        })
        .build(app)?;
    app.state::<Preferences>()
        .tray_ready
        .store(true, Ordering::Release);
    Ok(())
}

fn notify(app: &tauri::AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    if app
        .state::<Preferences>()
        .notifications
        .load(Ordering::Acquire)
        && !app
            .get_webview_window("main")
            .is_some_and(|w| w.is_focused().unwrap_or(false))
    {
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

fn watch_downloads(app: tauri::AppHandle, engine: &Engine) -> Result<(), String> {
    let mut previous = std::collections::HashMap::new();
    tauri::async_runtime::block_on(engine.subscribe(move |event| {
        let d = match event {
            EngineEvent::Snapshot { downloads } => {
                previous.extend(downloads.into_iter().map(|d| (d.id, d.status)));
                return true;
            }
            EngineEvent::Removed { id } => {
                previous.remove(&id);
                return true;
            }
            EngineEvent::Added { download } | EngineEvent::Updated { download } => download,
            _ => return true,
        };
        if previous.insert(d.id.clone(), d.status) == Some(d.status) {
            return true;
        }
        let title = match d.status {
            DownloadStatus::Completed if d.checksum_warning() => "Checksum mismatch",
            DownloadStatus::Completed => "Download complete",
            DownloadStatus::Error => "Download failed",
            DownloadStatus::NeedsRefresh => "Link expired",
            _ => return true,
        };
        let handle = app.clone();
        tauri::async_runtime::spawn_blocking(move || notify(&handle, title, &d.file_name));
        true
    }))
}

#[cfg(windows)]
fn watch_clipboard(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut seq = None;
        let mut recent = std::collections::VecDeque::new();
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(650)).await;
            let prefs = app.state::<Preferences>();
            if prefs.exiting.load(Ordering::Acquire) {
                break;
            }
            if !prefs.clipboard.load(Ordering::Acquire) {
                seq = None;
                recent.clear();
                continue;
            }
            let next = platform::clipboard_sequence();
            if seq.replace(next).is_none_or(|old| old == next) {
                continue;
            }
            let Ok(Some(link)) = tokio::task::spawn_blocking(platform::clipboard_link).await else {
                continue;
            };
            if !prefs.clipboard.load(Ordering::Acquire) || recent.contains(&link) {
                continue;
            }
            if app
                .state::<Engine>()
                .list_downloads()
                .await
                .is_ok_and(|ds| ds.iter().any(|d| d.url == link))
            {
                continue;
            }
            if recent.len() == 32 {
                recent.pop_front();
            }
            recent.push_back(link.clone());
            // Only the user's explicit Review action may initiate a probe.
            let _ = app.emit_to("main", "clipboard-offer", link);
            notify(
                &app,
                "Download link copied",
                "Open Better Download Manager to review it.",
            );
        }
    });
}

#[cfg(windows)]
fn claim_profile(
    dir: &std::path::Path,
    urls: &[String],
    minimized: bool,
) -> std::io::Result<Option<std::fs::File>> {
    use std::{fs, io, time::Duration};
    fs::create_dir_all(dir)?;
    let file = fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("desktop.lock"))?;
    let request = extension::NativeRequest {
        id: None,
        op: "launch".into(),
        extension_id: None,
        payload: Some(serde_json::json!({ "urls": urls, "minimized": minimized })),
    };
    // The first instance can still be initializing WebView2. Retry only before
    // connecting, never after an ambiguous response that might duplicate a job.
    for _ in 0..100 {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(fs::TryLockError::Error(e)) => return Err(e),
            Err(fs::TryLockError::WouldBlock) => {}
        }
        match extension::call_desktop_pipe(&request) {
            Ok(reply) if reply.ok => return Ok(None),
            Ok(reply) => return Err(io::Error::other(reply.error.unwrap_or_default())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                std::thread::sleep(Duration::from_millis(100))
            }
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other(
        "The running download manager did not respond.",
    ))
}

pub fn run() -> tauri::Result<()> {
    platform::prefer_performance();
    let portable = extension::portable_dir();
    let data_dir = portable.clone().unwrap_or_else(|| {
        dirs::data_dir()
            .unwrap_or_default()
            .join(extension::HOST_NAME)
    });
    let urls: Vec<_> = std::env::args()
        .skip(1)
        .filter(|arg| valid_link(arg))
        .collect();
    let minimized = urls.is_empty() && std::env::args().any(|s| s == "--minimized");
    #[cfg(windows)]
    let Some(_instance) = claim_profile(&data_dir, &urls, minimized)? else {
        return Ok(());
    };
    let app = with_commands(tauri::Builder::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let engine = tauri::async_runtime::block_on(async { Engine::open(&data_dir) })
                .map_err(std::io::Error::other)?;
            let settings = tauri::async_runtime::block_on(engine.get_settings())
                .map_err(std::io::Error::other)?;
            app.manage(engine.clone());
            *app.state::<ExtBridge>().data_dir.lock() = Some(data_dir);
            app.state::<Preferences>().apply(&settings);
            if let Err(e) = install_tray(app) {
                eprintln!("Tray unavailable, using normal window controls: {e}");
            }
            let prefs = app.state::<Preferences>();
            prefs.minimized.store(
                minimized && prefs.tray_ready.load(Ordering::Acquire),
                Ordering::Release,
            );
            let mut builder =
                tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
            if let Some(dir) = portable {
                builder = builder.data_directory(dir.join("WebView2"));
            }
            builder.build()?;
            watch_downloads(app.handle().clone(), &engine).map_err(std::io::Error::other)?;
            #[cfg(windows)]
            {
                watch_clipboard(app.handle().clone());
                let handle = app.handle().clone();
                extension::start_pipe_server(
                    engine.clone(),
                    app.state::<ExtBridge>().tracker.clone(),
                    Arc::new(move || reveal(&handle)),
                    tauri::async_runtime::handle().inner().clone(),
                );
            }
            for url in urls {
                tauri::async_runtime::block_on(engine.add_download(AddDownloadRequest::link(&url)))
                    .map_err(std::io::Error::other)?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let prefs = window.state::<Preferences>();
                api.prevent_close();
                if prefs.tray_ready.load(Ordering::Acquire)
                    && prefs.close_to_tray.load(Ordering::Acquire)
                    && window.hide().is_ok()
                {
                    return;
                }
                quit_app(window.app_handle().clone());
            }
        })
        .build(tauri::generate_context!())?;
    app.run(move |app, event| {
        if let RunEvent::ExitRequested {
            api, code: None, ..
        } = event
        {
            api.prevent_exit();
            quit_app(app.clone());
        }
    });
    Ok(())
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
