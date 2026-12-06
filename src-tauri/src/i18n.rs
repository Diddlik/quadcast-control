use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    De,
    En,
}

/// The chosen language wins; without a choice the system locale decides, falling back to English.
pub fn resolve(choice: Option<Lang>, system_locale: Option<&str>) -> Lang {
    choice.unwrap_or_else(|| match system_locale {
        Some(l) if l.to_ascii_lowercase().starts_with("de") => Lang::De,
        _ => Lang::En,
    })
}

/// All visible UI texts for a language, keyed by text id.
pub fn strings(lang: Lang) -> BTreeMap<String, String> {
    let json = match lang {
        Lang::De => include_str!("../locales/de.json"),
        Lang::En => include_str!("../locales/en.json"),
    };
    serde_json::from_str(json).expect("valid locale file")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_choice_german_system_gives_german() {
        assert_eq!(resolve(None, Some("de-DE")), Lang::De);
    }

    #[test]
    fn without_choice_other_or_unknown_system_falls_back_to_english() {
        assert_eq!(resolve(None, Some("fr-FR")), Lang::En);
        assert_eq!(resolve(None, None), Lang::En);
        assert_eq!(resolve(None, Some("en-US")), Lang::En);
    }

    #[test]
    fn german_and_english_have_the_same_keys() {
        let (de, en) = (strings(Lang::De), strings(Lang::En));
        assert!(de.keys().eq(en.keys()));
    }

    #[test]
    fn tray_menu_texts_are_translated() {
        assert_eq!(strings(Lang::De)["tray_open"], "Öffnen");
        assert_eq!(strings(Lang::En)["tray_quit"], "Quit");
    }

    #[test]
    fn choice_overrides_system() {
        assert_eq!(resolve(Some(Lang::En), Some("de-DE")), Lang::En);
        assert_eq!(resolve(Some(Lang::De), Some("en-US")), Lang::De);
    }
}
