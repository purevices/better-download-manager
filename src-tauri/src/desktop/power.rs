//! One-shot power actions must be armed explicitly for a nonempty queue.
//! They are never saved, automatically rearmed, or run on failed jobs.
use super::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Action {
    Sleep,
    Shutdown,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Self::Sleep => "Sleep",
            Self::Shutdown => "Shut down",
        }
    }
}

#[derive(Clone, Default, Serialize)]
pub(super) struct Status {
    pub action: Option<Action>,
    seconds: Option<u64>,
}

#[derive(Default)]
pub(super) struct Power(parking_lot::Mutex<(u64, Status)>);

#[tauri::command]
pub(super) fn power_status(state: State<'_, Power>) -> Status {
    state.0.lock().1.clone()
}

fn pending(download: &Download) -> bool {
    matches!(
        download.status,
        DownloadStatus::Queued
            | DownloadStatus::Downloading
            | DownloadStatus::Probing
            | DownloadStatus::Verifying
    )
}

fn check_queue(ids: &mut HashSet<String>, downloads: &[Download]) -> Result<bool, ()> {
    let mut waiting = false;
    for d in downloads {
        if pending(d) {
            ids.insert(d.id.clone());
            waiting = true;
        }
    }
    for id in ids.iter() {
        match downloads.iter().find(|d| &d.id == id) {
            Some(d) if d.status == DownloadStatus::Completed && !d.checksum_warning() => {}
            Some(d) if pending(d) || d.status == DownloadStatus::Paused => waiting = true,
            _ => return Err(()),
        }
    }
    Ok(!waiting)
}

#[tauri::command]
pub(super) async fn arm_power<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    action: Option<Action>,
) -> Result<(), String> {
    let generation = {
        let state = app.state::<Power>();
        let mut state = state.0.lock();
        state.0 += 1;
        state.1 = Status::default();
        state.0
    };
    let Some(action) = action else { return Ok(()) };
    let engine = app.state::<Engine>().inner().clone();
    let mut ids: HashSet<_> = engine
        .list_downloads()
        .await?
        .into_iter()
        .filter(pending)
        .map(|d| d.id)
        .collect();
    if ids.is_empty() {
        return Err("Start or queue a download first.".into());
    }
    let dialog = app.dialog().message(format!("{} this PC 60 seconds after all queued files finish? Save your work first. You can cancel in the app at any time.", action.label()))
        .title("After downloads finish")
        .buttons(MessageDialogButtons::OkCancelCustom("Enable once".into(), "Cancel".into()));
    if !tokio::task::spawn_blocking(move || dialog.blocking_show())
        .await
        .map_err(|e| e.to_string())?
    {
        return Ok(());
    }
    {
        let state = app.state::<Power>();
        let mut state = state.0.lock();
        if state.0 != generation {
            return Ok(());
        }
        state.1.action = Some(action);
    }
    tauri::async_runtime::spawn(async move {
        let mut countdown = None;
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let status = engine
                .list_downloads()
                .await
                .map_err(|_| ())
                .and_then(|downloads| check_queue(&mut ids, &downloads));
            let state = app.state::<Power>();
            let mut guard = state.0.lock();
            if guard.0 != generation || app.state::<Preferences>().exiting.load(Ordering::Acquire) {
                return;
            }
            match status {
                Err(()) => {
                    guard.1 = Status::default();
                    drop(guard);
                    let _ = app.emit("power-error", "Power action canceled. The queue could not be verified, a job failed or was removed, or a checksum differed.");
                    return;
                }
                Ok(false) => {
                    countdown = None;
                    guard.1.seconds = None;
                }
                Ok(true) => {
                    let first = countdown.is_none();
                    let left = 60_u64.saturating_sub(
                        countdown
                            .get_or_insert_with(Instant::now)
                            .elapsed()
                            .as_secs(),
                    );
                    guard.1.seconds = Some(left);
                    if left == 0 {
                        guard.1 = Status::default();
                        drop(guard);
                        if let Err(e) = execute(action) {
                            let _ = app.emit("power-error", format!("Power action failed. {e}"));
                        }
                        return;
                    }
                    drop(guard);
                    if first {
                        reveal(&app);
                    }
                }
            }
        }
    });
    Ok(())
}

#[cfg(windows)]
fn execute(action: Action) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    match action {
        Action::Sleep => {
            // SAFETY: called only after explicit confirmation and a countdown.
            if !unsafe { windows_sys::Win32::System::Power::SetSuspendState(false, false, false) } {
                return Err(std::io::Error::last_os_error());
            }
        }
        Action::Shutdown => {
            let root = std::env::var_os("SystemRoot")
                .ok_or(std::io::Error::other("Windows directory unavailable"))?;
            // Zero delay avoids shutdown.exe implicitly forcing other apps closed.
            let status =
                std::process::Command::new(PathBuf::from(root).join("System32/shutdown.exe"))
                    .args(["/s", "/t", "0"])
                    .creation_flags(0x08000000)
                    .status()?;
            if !status.success() {
                return Err(std::io::Error::other("Windows declined shutdown."));
            }
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn execute(_: Action) -> std::io::Result<()> {
    Err(std::io::Error::other("Requires Windows."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, status: DownloadStatus) -> Download {
        serde_json::from_value(serde_json::json!({
            "id": id, "url":"https://example.test/file", "fileName":"file", "saveDir":"test",
            "downloadedBytes":0, "speedBps":0, "connections":0, "status": status,
            "resumable":true, "priority":"normal", "category":"other", "addedAt":0
        }))
        .unwrap()
    }

    #[test]
    fn power_requires_every_tracked_download_to_complete_without_a_warning() {
        let mut ids = HashSet::from(["a".to_owned()]);
        let done = job("a", DownloadStatus::Completed);
        assert_eq!(check_queue(&mut ids, &[]), Err(()));
        assert_eq!(
            check_queue(&mut ids, &[job("a", DownloadStatus::Error)]),
            Err(())
        );
        assert_eq!(
            check_queue(&mut ids, &[job("a", DownloadStatus::NeedsRefresh)]),
            Err(())
        );
        assert_eq!(
            check_queue(&mut ids, &[job("a", DownloadStatus::Paused)]),
            Ok(false)
        );
        let mut bad = done.clone();
        bad.checksum = Some("a".repeat(64));
        bad.expected_checksum = Some("b".repeat(64));
        assert_eq!(check_queue(&mut ids, &[bad]), Err(()));
        assert_eq!(check_queue(&mut ids, std::slice::from_ref(&done)), Ok(true));
        assert_eq!(
            check_queue(&mut ids, &[done.clone(), job("b", DownloadStatus::Queued)]),
            Ok(false)
        );
        assert_eq!(check_queue(&mut ids, std::slice::from_ref(&done)), Err(()));
        assert_eq!(
            check_queue(&mut ids, &[done, job("b", DownloadStatus::Completed)]),
            Ok(true)
        );
    }
}
