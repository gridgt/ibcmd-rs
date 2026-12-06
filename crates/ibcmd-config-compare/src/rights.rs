//! The measured names of the configuration root's rights, and the fixed words
//! the platform prints around them (`Объекты`, `Права`, `Значение`,
//! `Запрещено`/`Разрешено`).
//!
//! The table is measured on the `/CompareCfg` reports of a role whose
//! `setForNewObjects` differs: every configuration right changes then, so the
//! report names each one in both languages.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::values::Language;

#[derive(Deserialize)]
struct Vocabulary {
    entries: HashMap<String, Label>,
}

#[derive(Deserialize)]
struct Label {
    ru: String,
    en: String,
}

static LABELS: LazyLock<HashMap<String, Label>> = LazyLock::new(|| {
    serde_json::from_str::<Vocabulary>(include_str!("../data/configuration-rights.json"))
        .expect("the bundled configuration-rights vocabulary is valid JSON")
        .entries
});

/// The platform's name of one configuration right.
pub fn configuration_right_label(name: &str, language: Language) -> Option<&'static str> {
    let label = LABELS.get(name)?;
    Some(match language {
        Language::Russian => label.ru.as_str(),
        Language::English => label.en.as_str(),
    })
}

/// The words around the rights tree.
pub fn rights_text(language: Language) -> RightsText {
    match language {
        Language::Russian => RightsText {
            set_for_new_objects: "Устанавливать права для новых объектов",
            objects: "Объекты",
            rights: "Права",
            value: "Значение",
            allowed: "Разрешено",
            denied: "Запрещено",
        },
        Language::English => RightsText {
            set_for_new_objects: "Set rights for new objects",
            objects: "Objects",
            rights: "Rights",
            value: "Value",
            allowed: "Allowed",
            denied: "Not allowed",
        },
    }
}

/// The fixed words of the rights tree in one language.
pub struct RightsText {
    pub set_for_new_objects: &'static str,
    pub objects: &'static str,
    pub rights: &'static str,
    pub value: &'static str,
    pub allowed: &'static str,
    pub denied: &'static str,
}

impl RightsText {
    /// The leaf for one side's right value.
    pub fn state(&self, allowed: bool) -> &'static str {
        if allowed { self.allowed } else { self.denied }
    }
}
