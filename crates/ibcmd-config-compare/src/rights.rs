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

/// The object-right vocabulary: the kind folders and right labels the
/// platform prints in a role's rights tree, measured on the role corpus
/// (`Catalog.CovRightsCatalog`, both languages).
#[derive(Deserialize)]
struct ObjectRights {
    folders: HashMap<String, Label>,
    rights: HashMap<String, Label>,
    order: HashMap<String, Vec<String>>,
}

static OBJECT_RIGHTS: LazyLock<ObjectRights> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/object-rights.json"))
        .expect("the bundled object-rights vocabulary is valid JSON")
});

/// The platform's name of one object right (`Read` -> `Чтение`/`Read`).
pub fn object_right_label(name: &str, language: Language) -> Option<&'static str> {
    let label = OBJECT_RIGHTS.rights.get(name)?;
    Some(match language {
        Language::Russian => label.ru.as_str(),
        Language::English => label.en.as_str(),
    })
}

/// The folder label a kind's objects print under (`Catalog` ->
/// `Справочники`/`Catalogs`).
pub fn rights_folder(kind: &str, language: Language) -> Option<&'static str> {
    let label = OBJECT_RIGHTS.folders.get(kind)?;
    Some(match language {
        Language::Russian => label.ru.as_str(),
        Language::English => label.en.as_str(),
    })
}

/// The platform's order of one kind's object rights, or `None` for a kind
/// whose order is not measured yet.
pub fn object_right_order(kind: &str) -> Option<&'static [String]> {
    OBJECT_RIGHTS.order.get(kind).map(Vec::as_slice)
}

#[cfg(test)]
mod object_rights_tests {
    use super::*;

    #[test]
    fn a_catalog_right_has_both_languages() {
        assert_eq!(
            object_right_label("Read", Language::Russian),
            Some("Чтение")
        );
        assert_eq!(object_right_label("Read", Language::English), Some("Read"));
        assert_eq!(
            object_right_label("InputByString", Language::English),
            Some("Autocomplete")
        );
        assert_eq!(
            object_right_label("SwitchToDataHistoryVersion", Language::Russian),
            Some("Переход на версию истории данных")
        );
    }

    #[test]
    fn a_kind_folder_has_both_languages() {
        assert_eq!(
            rights_folder("Catalog", Language::Russian),
            Some("Справочники")
        );
        assert_eq!(
            rights_folder("Catalog", Language::English),
            Some("Catalogs")
        );
        assert_eq!(rights_folder("Unknown", Language::Russian), None);
    }

    #[test]
    fn the_measured_catalog_order_follows_the_platform() {
        let order = object_right_order("Catalog").expect("catalog order");
        assert_eq!(order.first().map(String::as_str), Some("Read"));
        assert_eq!(order.get(1).map(String::as_str), Some("Insert"));
        assert_eq!(
            order.last().map(String::as_str),
            Some("SwitchToDataHistoryVersion")
        );
        assert_eq!(order.len(), 21);
    }
}
