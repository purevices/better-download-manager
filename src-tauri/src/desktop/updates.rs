use super::*;
use tauri_plugin_updater::{Update, UpdaterExt};

const UPDATE_KEY: Option<&str> = option_env!("BDM_UPDATER_PUBLIC_KEY");
const RELEASES: &str = "https://github.com/purevices/better-download-manager/releases/latest";

#[tauri::command]
pub(super) fn update_support() -> bool {
    extension::portable_dir().is_none() && UPDATE_KEY.is_some_and(|key| !key.trim().is_empty())
}

#[tauri::command]
pub(super) fn open_releases() -> Result<(), String> {
    #[cfg(windows)]
    return platform::open_file(std::path::Path::new(RELEASES));
    #[cfg(not(windows))]
    Err(format!("Visit {RELEASES}"))
}

async fn latest<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<Option<Update>, String> {
    if !update_support() {
        return Err("This build uses manual updates.".into());
    }
    app.updater_builder()
        .pubkey(UPDATE_KEY.unwrap_or_default().trim())
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| format!("Could not check for updates. {e}"))
}

#[tauri::command]
pub(super) async fn check_update<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Option<String>, String> {
    Ok(latest(&app).await?.map(|update| update.version))
}

#[tauri::command]
pub(super) async fn install_update<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    version: String,
) -> Result<(), String> {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
    let update = latest(&app)
        .await?
        .filter(|u| u.version == version)
        .ok_or("The release changed. Check for updates again.")?;
    // Prevent user-supplied URL arguments from being passed through the
    // installer or re-added on its post-install restart.
    if std::env::args().len() > 1 {
        return Err("Quit and open the app normally before updating.".into());
    }
    let dialog = app
        .dialog()
        .message(format!(
            "Install version {version}? Downloads will pause and the app will close."
        ))
        .title("Better Download Manager")
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Install".into(),
            "Cancel".into(),
        ));
    if !tokio::task::spawn_blocking(move || dialog.blocking_show())
        .await
        .map_err(|e| e.to_string())?
    {
        return Ok(());
    }
    // The plugin verifies the installer AND the version in its signed comment
    // before returning bytes. A network/signature failure leaves jobs alone.
    let bytes = update
        .download(|_, _| {}, || {})
        .await
        .map_err(|e| format!("Update rejected. {e}"))?;
    let engine = app.state::<Engine>().inner().clone();
    engine.pause_all().await?;
    let prefs = app.state::<Preferences>();
    if prefs.exiting.swap(true, Ordering::AcqRel) {
        return Err("Already closing.".into());
    }
    if engine.shutdown().await.is_err() {
        app.restart();
    }
    if update.install(bytes).is_err() {
        // Once the scheduler is drained, returning to the existing WebView
        // would leave an unusable window. Restart the same version instead.
        app.restart();
    }
    Ok(())
}
