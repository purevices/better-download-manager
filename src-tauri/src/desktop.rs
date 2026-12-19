use crate::{engine::*, extension, platform};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::{Manager, RunEvent, State, ipc::Channel, webview::PageLoadEvent};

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
    engine: State<'_, Engine>,
    settings: Settings,
) -> Result<Settings, String> {
    engine.update_settings(settings).await
}

#[tauri::command]
async fn get_wifi_info() -> Result<Option<WifiInfo>, String> {
    tokio::task::spawn_blocking(platform::wifi_info)
        .await
        .map_err(|e| e.to_string())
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
    app: tauri::AppHandle<R>,
    bridge: State<'_, ExtBridge>,
) -> Result<(), String> {
    let dir = bridge.dir(&app)?;
    let ext_dir = extension::extension_dir(&dir);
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
        .manage(ExtBridge::default())
        .on_page_load(|webview, load| {
            if webview.label() == "main" && load.event() == PageLoadEvent::Started {
                webview.state::<Page>().0.fetch_add(1, Ordering::AcqRel);
            }
        })
        .invoke_handler(tauri::generate_handler![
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
            set_priority,
            get_download_detail,
            open_file,
            show_in_folder,
            get_settings,
            update_settings,
            get_wifi_info,
            get_extension_status,
            setup_extension,
            remove_extension_registration,
            open_extension_folder,
            open_browser_extensions_page,
        ])
}

pub fn run() -> tauri::Result<()> {
    platform::prefer_performance();
    let app = with_commands(tauri::Builder::default())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let engine = tauri::async_runtime::block_on(async { Engine::open(&data_dir) })
                .map_err(std::io::Error::other)?;
            *app.state::<ExtBridge>().data_dir.lock() = Some(data_dir);
            let tracker = app.state::<ExtBridge>().tracker.clone();
            #[cfg(windows)]
            {
                let handle = app.handle().clone();
                let on_open_app = Arc::new(move || {
                    if let Some(w) = handle.get_webview_window("main") {
                        let _ = w.show();
                        let _ = w.unminimize();
                        let _ = w.set_focus();
                    }
                });
                extension::start_pipe_server(
                    engine.clone(),
                    tracker,
                    on_open_app,
                    tauri::async_runtime::handle().inner().clone(),
                );
            }
            let _ = tracker;
            app.manage(engine);
            Ok(())
        })
        .build(tauri::generate_context!())?;

    // A second, programmatic exit follows the async drain. Do not block the
    // WebView2 message loop while the final events and disk writes complete.
    let mut closing = false;
    app.run(move |app, event| {
        if let RunEvent::ExitRequested {
            api, code: None, ..
        } = event
        {
            api.prevent_exit();
            if closing {
                return;
            }
            closing = true;
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                if let Err(error) = app.state::<Engine>().shutdown().await {
                    eprintln!("Could not save all downloads during shutdown: {error}");
                }
                app.exit(0);
            });
        }
    });
    Ok(())
}

#[cfg(all(test, feature = "ipc-tests"))]
mod tests;
