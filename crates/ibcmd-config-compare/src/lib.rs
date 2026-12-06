//! The platform's `/CompareCfg` report built on the apply check's tree diff.
//!
//! The crate does not read XML or `.cf`: it takes the objects and element
//! changes `ibcmd_apply_check::diff_trees` found and renders them in the
//! platform's text form (`Brief`/`Full`, UTF-16LE) or as JSON.

pub mod bodies;
pub mod body_text;
pub mod hierarchy;
pub mod labels;
pub mod report;
pub mod rights;
pub mod text;
pub mod values;

pub use bodies::{BodyFileNode, BodyNode, diff_bodies};
pub use body_text::{BodyTextInfo, Hunk, HunkKind, TextDiff};
pub use hierarchy::expand_inline_children;
pub use labels::{English, Labels, ReportVocabulary, Russian};
pub use report::{
    Inline, ObjectNode, Property, PropertyNode, Report, Status, add_mapping_reference_changes,
    attach_body_property, build_report, content_group, sort_configuration_properties,
};
pub use rights::{RightsText, configuration_right_label, rights_text};
pub use text::{
    ENGLISH_MAIN_VS_FILE_TEXTS, ENGLISH_TEXTS, MAIN_VS_FILE_TEXTS, RUSSIAN_TEXTS, Texts,
    render_text,
};
pub use values::Language;

use ibcmd_apply_check::apply_check::ConfigurationObjects;

/// Whether metadata kind names are printed in English. The platform names a
/// kind in the report language when the first configuration has a language
/// object for it, else in the configuration's default language, else by the
/// internal name.
pub fn kinds_are_english(objects: &ConfigurationObjects, report: &str) -> bool {
    let mut languages = Vec::<(String, String)>::new();
    let mut default = None::<String>;
    for object in objects.objects.values() {
        match object.kind.as_str() {
            "Language" => {
                let Some(properties) = object.element.child("Properties") else {
                    continue;
                };
                let code = properties
                    .child("LanguageCode")
                    .map(|node| node.text.trim().to_owned())
                    .unwrap_or_default();
                if !code.is_empty() {
                    languages.push((object.name.clone(), code));
                }
            }
            "Configuration" => {
                default = object
                    .element
                    .child("Properties")
                    .and_then(|properties| properties.child("DefaultLanguage"))
                    .map(|node| node.text.trim().to_owned())
                    .filter(|text| !text.is_empty());
            }
            _ => {}
        }
    }
    let code = if languages.iter().any(|(_, code)| code == report) {
        report.to_owned()
    } else if let Some(default) = &default {
        languages
            .iter()
            .find(|(name, _)| name == default)
            .map(|(_, code)| code.clone())
            .unwrap_or_else(|| "en".to_owned())
    } else {
        "en".to_owned()
    };
    code != "ru"
}

/// The configuration's own name from its root element, the `Configuration`
/// header's second half.
pub fn configuration_name(objects: &ConfigurationObjects) -> Option<String> {
    objects
        .objects
        .values()
        .find(|object| object.kind == "Configuration")
        .and_then(|object| object.element.child("Properties"))
        .and_then(|properties| properties.child("Name"))
        .map(|node| node.text.trim().to_owned())
        .filter(|text| !text.is_empty())
}
