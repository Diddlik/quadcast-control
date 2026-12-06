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
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(settings)?)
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
}
