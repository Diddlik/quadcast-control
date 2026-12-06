use std::{path::Path, sync::Mutex, time::Duration};

use semver::Version;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Time between two checks after the one at start.
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Default)]
pub struct UpdateState(Mutex<Option<Update>>);

/// What the window and the tray show about a found update.
#[derive(Clone, Serialize)]
pub struct Available {
    pub version: String,
    /// Installed programs update themselves; the portable exe only links to the release.
    pub installable: bool,
}

pub fn available(app: &AppHandle) -> Option<Available> {
    app.state::<UpdateState>().0.lock().unwrap().as_ref().map(|u| Available {
        version: u.version.clone(),
        installable: std::env::current_exe().is_ok_and(|exe| is_installed(&exe)),
    })
}

/// Checks GitHub Releases at start and then every few hours.
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || loop {
        if let Err(e) = tauri::async_runtime::block_on(check(&app)) {
            eprintln!("update check failed: {e}");
        }
        std::thread::sleep(CHECK_INTERVAL);
    });
}

async fn check(app: &AppHandle) -> tauri_plugin_updater::Result<()> {
    let update = app
        .updater_builder()
        .version_comparator(|current, remote| is_newer(&current, &remote.version))
        .build()?
        .check()
        .await?;
    let Some(update) = update else { return Ok(()) };
    *app.state::<UpdateState>().0.lock().unwrap() = Some(update);
    crate::tray::refresh(app);
    let _ = app.emit("update-available", available(app));
    Ok(())
}

/// Installed: downloads, verifies the signature, installs and restarts. Portable: opens the release page.
pub fn run(app: &AppHandle) {
    let Some(update) = app.state::<UpdateState>().0.lock().unwrap().clone() else { return };
    let Some(info) = available(app) else { return };
    if !info.installable {
        if let Err(e) = tauri_plugin_opener::open_url(release_url(&update.version), None::<&str>) {
            let _ = app.emit("update-error", e.to_string());
        }
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        match update.download_and_install(|_, _| {}, || {}).await {
            Ok(()) => app.restart(),
            Err(e) => {
                crate::tray::show_window(&app);
                let _ = app.emit("update-error", e.to_string());
            }
        }
    });
}

#[tauri::command]
pub fn get_update(app: AppHandle) -> Option<Available> {
    available(&app)
}

#[tauri::command]
pub fn run_update(app: AppHandle) {
    run(&app);
}

/// A release newer than the running version is offered as update.
pub fn is_newer(current: &Version, latest: &Version) -> bool {
    latest > current
}

/// The NSIS installer puts `uninstall.exe` next to the program; the portable exe has none.
pub fn is_installed(exe: &Path) -> bool {
    exe.with_file_name("uninstall.exe").is_file()
}

/// Release page the portable exe links to.
pub fn release_url(version: &str) -> String {
    format!("https://github.com/Diddlik/quadcast-control/releases/tag/v{version}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }

    #[test]
    fn higher_release_is_newer() {
        assert!(is_newer(&v("0.1.0"), &v("0.2.0")));
        assert!(is_newer(&v("0.1.0"), &v("0.1.1")));
        assert!(is_newer(&v("0.9.0"), &v("1.0.0")));
    }

    #[test]
    fn numbers_compare_as_numbers_not_text() {
        assert!(is_newer(&v("0.9.0"), &v("0.10.0")));
        assert!(!is_newer(&v("0.10.0"), &v("0.9.0")));
    }

    #[test]
    fn same_or_older_release_is_not_newer() {
        assert!(!is_newer(&v("0.2.0"), &v("0.2.0")));
        assert!(!is_newer(&v("0.2.0"), &v("0.1.5")));
    }

    #[test]
    fn final_release_is_newer_than_its_prerelease() {
        assert!(is_newer(&v("0.2.0-beta.1"), &v("0.2.0")));
        assert!(!is_newer(&v("0.2.0"), &v("0.2.0-beta.1")));
    }

    #[test]
    fn exe_with_uninstaller_beside_it_is_installed() {
        let dir = std::env::temp_dir().join("qc-update-installed");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("uninstall.exe"), b"").unwrap();
        assert!(is_installed(&dir.join("quadcast-control.exe")));
    }

    #[test]
    fn exe_without_uninstaller_is_portable() {
        let dir = std::env::temp_dir().join("qc-update-portable");
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::fs::remove_file(dir.join("uninstall.exe"));
        assert!(!is_installed(&dir.join("QuadCast-Control_0.1.0_x64-portable.exe")));
    }

    #[test]
    fn release_url_points_to_the_version_tag() {
        assert_eq!(
            release_url("0.2.0"),
            "https://github.com/Diddlik/quadcast-control/releases/tag/v0.2.0"
        );
    }
}
