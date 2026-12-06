use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

/// Launch argument the autostart entry passes, so a login start can stay in the tray.
pub const ARG: &str = "--autostart";

/// True when the process was started by the autostart entry.
pub fn launched_by_autostart(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().any(|a| a == ARG)
}

/// Whether the autostart entry exists; off by default because nothing creates it until the user does.
#[tauri::command]
pub fn get_autostart(app: AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let launcher = app.autolaunch();
    if enabled { launcher.enable() } else { launcher.disable() }.map_err(|e| e.to_string())?;
    launcher.is_enabled().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn autostart_argument_marks_an_autostart() {
        assert!(launched_by_autostart(args(&["quadcast-control.exe", "--autostart"])));
    }

    #[test]
    fn manual_start_is_not_an_autostart() {
        assert!(!launched_by_autostart(args(&["quadcast-control.exe"])));
    }
}
