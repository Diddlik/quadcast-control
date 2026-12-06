use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

/// App-wide settings, stored as JSON in the user's config folder.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    /// `None` follows the system language.
    pub language: Option<Lang>,
}

/// Missing or unreadable file gives the defaults.
pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> std::io::Result<()> {
    save_json(path, settings)
}

/// Writes pretty JSON to a temp file next to `path` and renames it over `path`,
/// so a crash mid-write never leaves a half-written file.
pub fn save_json(path: &Path, value: &impl Serialize) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, serde_json::to_string_pretty(value)?)?;
    std::fs::rename(&temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("qc-settings-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("settings.json")
    }

    #[test]
    fn missing_file_means_no_language_choice() {
        assert_eq!(load(&temp_file("missing")).language, None);
    }

    #[test]
    fn saved_language_survives_reload() {
        let path = temp_file("roundtrip");
        save(&path, &Settings { language: Some(Lang::De) }).unwrap();
        assert_eq!(load(&path).language, Some(Lang::De));
    }

    #[test]
    fn json_files_are_replaced_whole_without_a_leftover_temp_file() {
        let path = temp_file("atomic");
        save_json(&path, &vec![1, 2, 3]).unwrap();
        save_json(&path, &vec![4]).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[
  4
]");
        let files: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(files, ["settings.json"]);
    }
}
