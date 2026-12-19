#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> tauri::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if better_download_manager::extension::is_native_host_invocation(&args) {
        if let Err(err) = better_download_manager::run_native_host() {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return Ok(());
    }
    better_download_manager::run()
}
