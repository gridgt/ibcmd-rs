//! The platform's presentation of a property value.
//!
//! The form is derived from the value itself: a string is printed in quotes, a
//! number or a boolean after `Значение:`, a reference and an enumeration by
//! their presentation, an empty element as `Значение:`. Nothing here is keyed
//! by an object kind or by a measured case; the only table is the platform's
//! vocabulary of enumeration members, keyed by the property and the XML token
//! (`DataLockControlMode` + `Automatic`). That vocabulary is data, like the
//! property names in `labels`, and is regenerated from platform reports; a
//! token it does not carry is still printed as a bare token instead of a
//! quoted string, so a new value does not turn into a wrong literal.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use serde::Deserialize;

/// The report language of the vocabulary lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Russian,
    English,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// A presentation without `Значение:`: a reference, an enumeration, a
    /// type name, or an unrecognized bare token.
    Bare,
    /// A scalar literal after `Значение:`.
    Prefixed,
    /// A string in quotes after `Значение:`.
    Quoted,
    /// A localized string, printed bare as the platform's `"ru" - "<text>"`.
    Localized,
    /// A localized string printed after `Значение:`.
    LocalizedPrefixed,
    /// A localizable string that is present but empty: `Значение:`.
    Empty,
    /// A structured value the report prints as no value line at all (for
    /// example `СвязьПоТипу`, whose value is a data path and a link item).
    Nothing,
    /// A shortcut set: `Значения:Ctrl+Shift+S`.
    ShortcutSet,
    /// A set of references: `Значения: ...`.
    SetValues,
    /// A logical value; the caller chooses the localized word and whether the
    /// platform prints it bare or after `Значение:`.
    Boolean(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presentation {
    pub form: Form,
    pub text: String,
}

impl Presentation {
    fn new(form: Form, text: impl Into<String>) -> Self {
        Self {
            form,
            text: text.into(),
        }
    }
}

/// The measured enumeration vocabulary: property tag and XML token to the
/// platform's presentation. Generated from the `/CompareCfg` reports in
/// `openspec/changes/add-config-compare-report/evidence/matrix`; the key is
/// never an object kind or a test case.
const ENUM_PRESENTATIONS: &str = include_str!("../data/enum-presentations.json");
/// The same vocabulary in the platform's English report language.
const ENUM_PRESENTATIONS_EN: &str = include_str!("../data/enum-presentations-en.json");
/// EventSubscription's event names are a closed platform vocabulary.
const EVENT_PRESENTATIONS: &str = include_str!("../data/event-presentations.json");
/// The measured form of a property's value (`Значение:` or bare, quotes or
/// not), keyed by owner class and XML tag. It is a type table, not a table of
/// values.
const PROPERTY_FORMS: &str = include_str!("../data/property-forms.json");
/// The platform's Russian names of the standard pictures.
const STANDARD_PICTURES: &str = include_str!("../data/standard-pictures.json");

#[derive(Deserialize)]
struct Vocabulary {
    entries: HashMap<String, String>,
}

static ENUMS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str::<Vocabulary>(ENUM_PRESENTATIONS)
        .expect("the bundled enumeration vocabulary is valid JSON")
        .entries
});

static ENUMS_EN: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str::<Vocabulary>(ENUM_PRESENTATIONS_EN)
        .expect("the bundled English enumeration vocabulary is valid JSON")
        .entries
});

/// The properties measured as enumerations. A token of such a property is
/// printed bare even when its own member is new; a token of a string property
/// stays quoted.
static ENUM_TAGS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    ENUMS
        .keys()
        .filter_map(|key| key.split_once('|').map(|(tag, _)| tag))
        .collect()
});

static EVENTS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str::<Vocabulary>(EVENT_PRESENTATIONS)
        .expect("the bundled event vocabulary is valid JSON")
        .entries
});

#[derive(Deserialize)]
struct Forms {
    forms: HashMap<String, String>,
}

static FORMS: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str::<Forms>(PROPERTY_FORMS)
        .expect("the bundled property forms are valid JSON")
        .forms
});

#[derive(Deserialize)]
struct Pictures {
    entries: HashMap<String, String>,
}

static PICTURES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str::<Pictures>(STANDARD_PICTURES)
        .expect("the bundled standard pictures are valid JSON")
        .entries
});

fn standard_picture(name: &str) -> Option<&'static str> {
    PICTURES.get(name).map(String::as_str)
}

fn property_form(owner: &str, tag: &str) -> Option<&'static str> {
    FORMS.get(&format!("{owner}|{tag}")).map(String::as_str)
}

fn enum_presentation(tag: &str, token: &str, language: Language) -> Option<&'static str> {
    let table = match language {
        Language::Russian => &*ENUMS,
        Language::English => &*ENUMS_EN,
    };
    table.get(&format!("{tag}|{token}")).map(String::as_str)
}

pub fn event_presentation(token: &str) -> Option<&'static str> {
    EVENTS.get(token).map(String::as_str)
}

/// The presentation of a value the XML writes as a reference.
fn reference_value(text: &str) -> Presentation {
    let reference = text.trim();
    if let Some(inner) = reference
        .strip_prefix("<xr:Ref>")
        .and_then(|value| value.strip_suffix("</xr:Ref>"))
    {
        return reference_value(inner);
    }
    if let Some(inner) = reference
        .strip_prefix("<xr:DataPath>")
        .and_then(|value| value.strip_suffix("</xr:DataPath>"))
    {
        return reference_value(inner);
    }
    if let Some(inner) = reference
        .strip_prefix("<xr:Value>")
        .and_then(|value| value.strip_suffix("</xr:Value>"))
    {
        return reference_value(inner);
    }

    let Some((kind, rest)) = reference.split_once('.') else {
        return Presentation::new(Form::Bare, reference);
    };
    match kind {
        // `Enum.<Enum>.<EnumValue>.<Value>`.
        "Enum" => {
            let parts = rest.split('.').collect::<Vec<_>>();
            if let [name, _, value] = parts.as_slice() {
                return Presentation::new(Form::Bare, format!("ПеречислениеСсылка.{name}.{value}"));
            }
        }
        // `StdPicture.<Name>`: the platform writes the picture's own name.
        "StdPicture" => {
            return Presentation::new(
                Form::Bare,
                standard_picture(&format!("StdPicture.{rest}")).unwrap_or(rest),
            );
        }
        // A common form, picture or template is printed by its own name.
        "CommonForm" | "CommonPicture" | "CommonModule" | "CommonTemplate" | "CommonCommand"
        | "StyleItem" => {
            return Presentation::new(Form::Bare, rest);
        }
        _ => {
            if let Some(prefix) = reference_prefix(kind) {
                return Presentation::new(Form::Bare, format!("{prefix}.{rest}"));
            }
        }
    }
    Presentation::new(Form::Bare, reference)
}

/// The platform's reference type for a metadata kind, when the report prints
/// one (`СправочникСсылка`, `ДокументСсылка`, ...).
fn reference_prefix(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "Catalog" => "СправочникСсылка",
        "Document" => "ДокументСсылка",
        "Enum" => "ПеречислениеСсылка",
        "ChartOfCharacteristicTypes" => "ПланВидовХарактеристикСсылка",
        "ChartOfAccounts" => "ПланСчетовСсылка",
        "ChartOfCalculationTypes" => "ПланВидовРасчетаСсылка",
        "ExchangePlan" => "ПланОбменаСсылка",
        "BusinessProcess" => "БизнесПроцессСсылка",
        "Task" => "ЗадачаСсылка",
        "DataProcessor" => "ОбработкаСсылка",
        "Report" => "ОтчетСсылка",
        "WSReference" => "WSСсылка",
        "CommandGroup" => "ГруппаКоманд",
        "CatalogObject" => "СправочникОбъект",
        "CatalogSelection" => "СправочникВыборка",
        "CatalogList" => "СправочникСписок",
        "ConstantManager" => "КонстантаМенеджер",
        "DocumentObject" => "ДокументОбъект",
        "DocumentSelection" => "ДокументВыборка",
        "DocumentList" => "ДокументСписок",
        _ => return None,
    })
}

/// The type name of a `<v8:Type>` value (`xs:string` -> `Строка`), with the
/// qualifiers the platform prints for a number or a string.
fn type_presentation(raw: &str) -> Option<Presentation> {
    let name = raw
        .strip_prefix("<v8:Type>")
        .and_then(|value| value.split_once("</v8:Type>"))
        .map(|(name, _)| name.trim())?;
    let text = match name {
        "xs:string" => "Строка",
        "xs:decimal" => "Число",
        "xs:boolean" => "Булево",
        "xs:dateTime" => "Дата",
        "v8:ValueStorage" => "Хранилище значения",
        "v8:UUID" => "Уникальный идентификатор",
        other => other,
    };
    Some(Presentation::new(Form::Bare, text))
}

fn is_number(value: &str) -> bool {
    value.parse::<i64>().is_ok() || value.parse::<f64>().is_ok()
}

fn is_localized(value: &str) -> bool {
    value.starts_with('"') && value.contains("\" - \"")
}

/// Properties whose empty value is a localizable string: the platform prints
/// `Значение:` rather than an empty quoted literal. They are property types,
/// not measured values.
pub(crate) fn is_localizable_tag(tag: &str) -> bool {
    matches!(
        tag,
        "ObjectPresentation"
            | "ExtendedObjectPresentation"
            | "ListPresentation"
            | "ExtendedListPresentation"
            | "Explanation"
            | "ExtendedPresentation"
            | "RecordPresentation"
            | "ExtendedRecordPresentation"
            | "ToolTip"
            | "Format"
            | "EditFormat"
            | "Synonym"
    )
}

fn is_bare_token(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic())
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn presentation_text(value: &str, tag: &str, language: Language) -> String {
    if value.starts_with('<') && (value.contains("<xr:Ref>") || value.contains("<xr:Value>")) {
        return reference_value(value).text;
    }
    if let Some(presentation) = enum_presentation(tag, value, language) {
        return presentation.to_owned();
    }
    if value.contains('.')
        && !value.contains(' ')
        && value
            .split('.')
            .all(|part| part.chars().next().is_some_and(char::is_uppercase))
    {
        return reference_value(value).text;
    }
    value.to_owned()
}

/// How the platform prints `raw`, a value of the property `tag`.
/// A common attribute or a constant is a configuration-level object: the
/// platform prefixes its value properties with `Значение:`.
fn prefixed_owner(owner: &str) -> bool {
    matches!(owner, "CommonAttribute" | "Constant")
}

fn invalid_value(language: Language) -> &'static str {
    match language {
        Language::Russian => "Ошибочное значение",
        Language::English => "Erroneous value",
    }
}

fn no_picture(language: Language) -> &'static str {
    match language {
        Language::Russian => "Нет картинки",
        Language::English => "No picture",
    }
}

fn empty_value(language: Language) -> &'static str {
    match language {
        Language::Russian => "Пустое значение",
        Language::English => "Empty value",
    }
}

/// The platform's own wording for "the compatibility is not restricted":
/// the report prints it when the configuration's mode equals the comparing
/// platform's release.
fn not_used(language: Language) -> &'static str {
    match language {
        Language::Russian => "Не используется",
        Language::English => "None",
    }
}

/// `Version8_3_27` -> `80327`; `None` for the legacy small codes and other
/// values, which the vocabulary table handles.
fn packed_compatibility(value: &str) -> Option<u32> {
    let rest = value.strip_prefix("Version")?;
    let parts = rest
        .split('_')
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let [major, minor, patch] = parts.as_slice() else {
        return None;
    };
    Some(major * 10000 + minor * 100 + patch)
}

/// A compatibility property depends on the platform that runs the
/// comparison: without one the report always prints the explicit version
/// (`Версия 8.3.27`); with `--platform` the platform's own release prints as
/// `Не используется` / `None` and every other version as `Версия X.Y.Z`.
/// Measured on 8.5.1 (`Version8_5_1` -> `None`, `Version8_3_27` ->
/// `Version 8.3.27`) and on 8.3.27 (`Version8_3_27` -> `Не используется`).
fn compatibility_presentation(
    tag: &str,
    value: &str,
    platform: Option<u32>,
    language: Language,
) -> Option<String> {
    if !matches!(
        tag,
        "CompatibilityMode" | "ConfigurationExtensionCompatibilityMode"
    ) {
        return None;
    }
    let packed = packed_compatibility(value)?;
    if platform == Some(packed) {
        return Some(not_used(language).to_owned());
    }
    let [major, minor, patch] = [packed / 10000, (packed / 100) % 100, packed % 100];
    Some(match language {
        Language::Russian => format!("Версия {major}.{minor}.{patch}"),
        Language::English => format!("Version {major}.{minor}.{patch}"),
    })
}

pub fn render(raw: &str, owner: &str, tag: &str, language: Language) -> Presentation {
    render_for_platform(raw, owner, tag, language, None)
}

/// [`render`] for the platform that runs the comparison, packed as the rows
/// store it (`80327`, `80501`); `None` prints every compatibility explicitly.
pub fn render_for_platform(
    raw: &str,
    owner: &str,
    tag: &str,
    language: Language,
    platform: Option<u32>,
) -> Presentation {
    if let Some(text) = compatibility_presentation(tag, raw.trim(), platform, language) {
        return Presentation::new(Form::Bare, text);
    }
    // A standard attribute's own properties share the forms of an ordinary
    // attribute; the report's own vocabulary keeps their names separately.
    let standard_attribute = owner.starts_with("StandardAttribute");
    let owner = if standard_attribute {
        "Attribute"
    } else {
        owner
    };
    let attribute_value = !standard_attribute
        && matches!(
            owner,
            "Attribute" | "Dimension" | "Resource" | "TabularAttribute"
        );
    let value = raw.trim();
    // A preformatted line (the common-attribute fill value carries its own
    // `Значение:` prefix and quotes); print it exactly as measured.
    if tag == "FillValueDisplay" {
        return Presentation::new(Form::Bare, value);
    }
    if tag == "Handler" {
        // An event subscription keeps a method reference: the platform prints
        // its presentation (`Модуль.Метод`), not the stored string. A web
        // service method keeps a plain string, quoted.
        if owner == "EventSubscription" {
            return Presentation::new(Form::Bare, reference_value(value).text);
        }
        return Presentation::new(Form::Quoted, value.to_owned());
    }
    if tag == "XDTOValueType" && !value.is_empty() {
        return Presentation::new(
            Form::Bare,
            value.rsplit(':').next().unwrap_or(value).to_owned(),
        );
    }
    if tag == "XDTOReturningValueType" && !value.is_empty() {
        // The platform names an operation's return type by its local XDTO
        // name (`string`, `decimal`), not by the prefixed QName.
        return Presentation::new(
            Form::Bare,
            value.rsplit(':').next().unwrap_or(value).to_owned(),
        );
    }
    if tag == "ChoiceParameters" {
        return if standard_attribute {
            Presentation::new(Form::Nothing, "")
        } else {
            Presentation::new(Form::ShortcutSet, value.to_owned())
        };
    }
    if tag == "PeriodAdjustmentLength" && value == "-1" {
        return Presentation::new(Form::Prefixed, "0");
    }
    if tag == "ChoiceParameterLinks" || tag == "LinkByType" {
        return if standard_attribute || value.is_empty() || value.starts_with('<') {
            Presentation::new(Form::Nothing, "")
        } else {
            Presentation::new(Form::ShortcutSet, value.to_owned())
        };
    }
    // The platform prints a mask as a quoted literal: bare for an attribute,
    // after `Значение:` for a common attribute or a constant.
    if tag == "Mask" {
        let form = if prefixed_owner(owner) {
            Form::Prefixed
        } else {
            Form::Bare
        };
        return Presentation::new(form, format!("\"{value}\""));
    }
    if tag == "MinValue" || tag == "MaxValue" {
        let form = if prefixed_owner(owner) {
            Form::Prefixed
        } else {
            Form::Bare
        };
        if value.is_empty() {
            return Presentation::new(form, invalid_value(language));
        }
        if is_number(value) {
            return Presentation::new(Form::Prefixed, value);
        }
        return Presentation::new(form, format!("\"{value}\""));
    }
    if tag == "UsePurposes" {
        return Presentation::new(Form::Bare, value);
    }
    if tag == "Group" {
        return Presentation::new(Form::SetValues, reference_value(value).text);
    }
    if tag == "Shortcut" {
        return Presentation::new(Form::ShortcutSet, value);
    }
    if tag == "FillValue" {
        let prefixed = prefixed_owner(owner) || attribute_value;
        if value.is_empty() {
            return if prefixed {
                Presentation::new(Form::Prefixed, invalid_value(language))
            } else {
                Presentation::new(Form::Bare, invalid_value(language))
            };
        }
        if is_number(value) {
            return Presentation::new(Form::Prefixed, value);
        }
        // A boolean fill value: the platform prints the word, not the token
        // (`Значение: Истина`, measured on an accounting flag's fill value).
        if value == "true" || value == "false" {
            return Presentation::new(Form::Boolean(value == "true"), "");
        }
        if value.starts_with('<')
            || (value.contains('.')
                && !value.contains(' ')
                && value
                    .split('.')
                    .all(|part| part.chars().next().is_some_and(char::is_uppercase)))
        {
            let presentation = reference_value(value);
            return Presentation::new(
                if prefixed {
                    Form::Prefixed
                } else {
                    presentation.form
                },
                presentation.text,
            );
        }
        // A common attribute's fill value is a property of the configuration
        // (`Значение: "A"`), an attribute's own fill value is bare (`"A"`).
        return Presentation::new(
            if prefixed { Form::Prefixed } else { Form::Bare },
            format!("\"{value}\""),
        );
    }
    if tag == "LocalizedPresentation" {
        return if value.is_empty() {
            Presentation::new(Form::Nothing, "")
        } else {
            Presentation::new(Form::Localized, value)
        };
    }
    if tag == "FillValuePresentation" {
        return if value.is_empty() {
            Presentation::new(Form::Quoted, "")
        } else {
            Presentation::new(Form::Bare, value)
        };
    }
    if value.is_empty() {
        if tag == "Picture" {
            return Presentation::new(Form::Bare, no_picture(language));
        }
        if is_localizable_tag(tag) {
            return Presentation::new(Form::Empty, "");
        }
        return match property_form(owner, tag) {
            // A reference/enumeration property with no value is a presentation,
            // not an empty quoted string.
            Some("bare") => Presentation::new(Form::Bare, empty_value(language)),
            Some("prefixed") => Presentation::new(Form::Empty, ""),
            Some("localized") => Presentation::new(Form::Nothing, ""),
            _ => Presentation::new(Form::Quoted, ""),
        };
    }
    if value == "true" || value == "false" {
        return Presentation::new(Form::Boolean(value == "true"), "");
    }
    if is_localized(value) {
        let prefixed = matches!(
            tag,
            "ObjectPresentation"
                | "ExtendedObjectPresentation"
                | "ListPresentation"
                | "ExtendedListPresentation"
                | "ExtendedPresentation"
                | "RecordPresentation"
                | "ExtendedRecordPresentation"
                | "Explanation"
                | "Synonym"
                | "DetailedInformation"
                | "BriefInformation"
                | "Caption"
                | "ShortCaption"
                | "Copyright"
                | "VendorInformationAddress"
                | "ConfigurationInformationAddress"
        );
        let prefixed = prefixed
            || (matches!(
                owner,
                "Command" | "CommonAttribute" | "CommonCommand" | "CommandGroup" | "Constant"
            ) && matches!(tag, "EditFormat" | "ToolTip" | "Format"));
        return Presentation::new(
            if prefixed {
                Form::LocalizedPrefixed
            } else {
                Form::Localized
            },
            value,
        );
    }
    if value.starts_with('<') {
        if let Some(presentation) = type_presentation(value) {
            return presentation;
        }
        // A link description carries a data path and a link item; the report
        // prints neither, so the property has no value line.
        if value.contains("<xr:DataPath>") {
            return Presentation::new(Form::Nothing, "");
        }
        if value.contains("<xr:Ref>") || value.contains("<xr:Value>") {
            return reference_value(value);
        }
        return Presentation::new(Form::Nothing, "");
    }
    if value.contains('.')
        && !value.contains(' ')
        && value
            .split('.')
            .all(|part| part.chars().next().is_some_and(char::is_uppercase))
    {
        return reference_value(value);
    }
    if tag == "Event" && is_bare_token(value) {
        return Presentation::new(Form::Bare, value);
    }
    if tag == "EventPresentation" {
        return Presentation::new(Form::Bare, event_presentation(value).unwrap_or(value));
    }
    if let Some(form) = property_form(owner, tag) {
        return match form {
            "bare" => Presentation::new(Form::Bare, presentation_text(value, tag, language)),
            "prefixed" => {
                Presentation::new(Form::Prefixed, presentation_text(value, tag, language))
            }
            "quoted" => Presentation::new(Form::Quoted, value),
            "localized" => Presentation::new(Form::Localized, value),
            _ => Presentation::new(Form::Quoted, value),
        };
    }
    if let Some(presentation) = enum_presentation(tag, value, language) {
        return Presentation::new(Form::Bare, presentation);
    }
    if is_number(value) {
        return Presentation::new(Form::Prefixed, value);
    }
    if ENUM_TAGS.contains(tag) && is_bare_token(value) {
        // An enumeration member the vocabulary has not measured. Printing the
        // token bare is still the platform's form; it never becomes a quoted
        // string literal.
        return Presentation::new(Form::Bare, value);
    }
    Presentation::new(Form::Quoted, value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_is_quoted_and_a_number_is_prefixed() {
        assert_eq!(
            render("changed", "Catalog", "Comment", Language::Russian),
            Presentation::new(Form::Quoted, "changed")
        );
        assert_eq!(
            render("20", "Catalog", "Length", Language::Russian),
            Presentation::new(Form::Prefixed, "20")
        );
    }

    #[test]
    fn a_boolean_is_classified_not_baked() {
        assert_eq!(
            render("true", "Catalog", "QuickChoice", Language::Russian),
            Presentation::new(Form::Boolean(true), "")
        );
        assert_eq!(
            render(
                "false",
                "Attribute",
                "FillFromFillingValue",
                Language::Russian
            ),
            Presentation::new(Form::Boolean(false), "")
        );
    }

    #[test]
    fn an_enumeration_uses_the_property_vocabulary() {
        assert_eq!(
            render("DontUse", "Catalog", "FullTextSearch", Language::Russian),
            Presentation::new(Form::Bare, "Не использовать")
        );
        // An unmeasured member keeps the bare form instead of becoming a
        // quoted string.
        assert_eq!(
            render(
                "SomeNewMode",
                "Catalog",
                "FullTextSearch",
                Language::Russian
            ),
            Presentation::new(Form::Bare, "SomeNewMode")
        );
    }

    #[test]
    fn a_reference_is_its_presentation_not_xml() {
        assert_eq!(
            render(
                "<xr:Ref>CommonForm.Форма</xr:Ref>",
                "Catalog",
                "ChoiceForm",
                Language::Russian
            ),
            Presentation::new(Form::Bare, "Форма")
        );
        assert_eq!(
            render(
                "Enum.Перечисление.EnumValue.Значение",
                "Catalog",
                "FillValue",
                Language::Russian,
            ),
            Presentation::new(Form::Bare, "ПеречислениеСсылка.Перечисление.Значение")
        );
    }

    #[test]
    fn an_empty_or_structured_value_is_not_a_quoted_string() {
        assert_eq!(
            render("", "Catalog", "Comment", Language::Russian),
            Presentation::new(Form::Quoted, "")
        );
        assert_eq!(
            render("", "Catalog", "ObjectPresentation", Language::Russian),
            Presentation::new(Form::Empty, "")
        );
        assert_eq!(
            render(
                "<xr:DataPath>Catalog.X</xr:DataPath>",
                "Catalog",
                "LinkByType",
                Language::Russian,
            ),
            Presentation::new(Form::Nothing, "")
        );
    }

    #[test]
    fn compatibility_wording_follows_the_platform() {
        let russian = |value: &str, platform| {
            render_for_platform(
                value,
                "Configuration",
                "CompatibilityMode",
                Language::Russian,
                platform,
            )
            .text
        };
        // Without `--platform` the version is always explicit.
        assert_eq!(russian("Version8_5_1", None), "Версия 8.5.1");
        assert_eq!(russian("Version8_3_27", None), "Версия 8.3.27");
        // 8.5.1: its own mode is "not used", an older mode keeps its number.
        assert_eq!(russian("Version8_5_1", Some(80501)), "Не используется");
        assert_eq!(russian("Version8_3_27", Some(80501)), "Версия 8.3.27");
        // 8.3.27: its own mode is "not used" there.
        assert_eq!(russian("Version8_3_27", Some(80327)), "Не используется");
        assert_eq!(
            render_for_platform(
                "Version8_5_1",
                "Configuration",
                "CompatibilityMode",
                Language::English,
                Some(80501),
            )
            .text,
            "None"
        );
    }
}
