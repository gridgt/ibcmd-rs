//! The platform's `/CompareCfg` report built on the apply check's tree diff.
//!
//! The crate does not read XML or `.cf`: it takes the objects and element
//! changes `ibcmd_apply_check::diff_trees` found and renders them in the
//! platform's text form (`Brief`/`Full`, UTF-16LE) or as JSON.

pub mod bodies;
pub mod body_text;
pub mod build;
pub mod hierarchy;
pub mod labels;
pub mod order;
pub mod render;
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
    attach_body_property, build_report, build_report_with_sides, content_group,
    sort_configuration_properties,
};
pub use rights::{
    RightsText, configuration_right_label, object_right_label, object_right_order, rights_folder,
    rights_text,
};
pub use text::{
    ENGLISH_MAIN_VS_FILE_TEXTS, ENGLISH_TEXTS, MAIN_VS_FILE_TEXTS, RUSSIAN_TEXTS, Texts,
    render_text,
};
pub use values::Language;

use ibcmd_apply_check::apply_check::ConfigurationObjects;

/// Whether metadata kind names are printed in English. The platform follows
/// the configuration's default language, not the report language: a Russian
/// report of an English-default configuration still names kinds in English
/// (`Language.Русский`), measured on the all-kinds matrix and on the 8.5.1
/// fixtures.
pub fn kinds_are_english(objects: &ConfigurationObjects, _report: &str) -> bool {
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
    let code = default
        .as_ref()
        .and_then(|default| {
            // `DefaultLanguage` holds a reference (`Language.Русский`), and
            // a hand-written tree may hold the bare name or code.
            let wanted = default.rsplit('.').next().unwrap_or(default);
            languages
                .iter()
                .find(|(name, _)| {
                    name == wanted || name == default || name.rsplit('.').next() == Some(wanted)
                })
                .map(|(_, code)| code.clone())
                .or_else(|| {
                    let lowered = wanted.to_ascii_lowercase();
                    (lowered.len() == 2 && lowered.chars().all(|c| c.is_ascii_alphabetic()))
                        .then_some(lowered)
                })
        })
        .unwrap_or_else(|| "en".to_owned());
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
