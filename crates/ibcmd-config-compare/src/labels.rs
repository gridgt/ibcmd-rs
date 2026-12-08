//! The platform's names of the report: the kind of an object, and the
//! property of an object or of an attribute (an ordinary attribute, a
//! standard attribute or a dimension — one class for the platform).

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Deserialize;

/// The metadata class of the node whose property the report names. The
/// platform keeps one vocabulary per class: an ordinary attribute, a standard
/// attribute and an external data source field spell the same XML tag
/// differently, and the platform's English report translates them separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeClass {
    Object,
    StandardAttribute,
    StandardTabularSection,
    Attribute,
    TabularSection,
    Dimension,
    Resource,
    Column,
    LineNumber,
    TurnoversOnly,
    Predefined,
    PredefinedItem,
    ExtDimensionType,
    CalculationType,
    AddressingAttribute,
    Field,
    Table,
    Cube,
    DimensionTable,
    Function,
    Form,
    Template,
    Command,
    EnumValue,
    Operation,
    Parameter,
    Method,
    UrlTemplate,
    IntegrationServiceChannel,
    Recalculation,
}

impl NodeClass {
    /// The class of the XML element a change path steps through.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let class = match tag {
            "StandardAttribute" | "StandardAttributes" => Self::StandardAttribute,
            "StandardTabularSection" | "StandardTabularSections" => Self::StandardTabularSection,
            "Attribute" => Self::Attribute,
            "TabularSection" => Self::TabularSection,
            "Dimension" => Self::Dimension,
            "Resource" => Self::Resource,
            "Column" => Self::Column,
            "LineNumber" => Self::LineNumber,
            "TurnoversOnly" => Self::TurnoversOnly,
            "Predefined" => Self::Predefined,
            "ExtDimensionType" => Self::ExtDimensionType,
            "CalculationType" => Self::CalculationType,
            "AddressingAttribute" => Self::AddressingAttribute,
            "Field" => Self::Field,
            "Table" => Self::Table,
            "Cube" => Self::Cube,
            "DimensionTable" => Self::DimensionTable,
            "Function" => Self::Function,
            "Form" => Self::Form,
            "Template" => Self::Template,
            "Command" => Self::Command,
            "EnumValue" => Self::EnumValue,
            "Operation" => Self::Operation,
            "Parameter" => Self::Parameter,
            "Method" => Self::Method,
            "URLTemplate" => Self::UrlTemplate,
            "IntegrationServiceChannel" => Self::IntegrationServiceChannel,
            "Recalculation" => Self::Recalculation,
            _ => return None,
        };
        Some(class)
    }

    /// The class whose vocabulary this one borrows: a predefined item borrows
    /// the predefined section's names.
    fn family(self) -> Self {
        match self {
            Self::PredefinedItem => Self::Predefined,
            other => other,
        }
    }

    /// The class keeps the concatenated identifiers the platform prints even
    /// in an English report (`СвязиПараметровВыбора`, `БыстрыйВыбор`).
    fn is_standard(self) -> bool {
        matches!(
            self.family(),
            Self::StandardAttribute
                | Self::StandardTabularSection
                | Self::LineNumber
                | Self::TurnoversOnly
                | Self::Predefined
                | Self::ExtDimensionType
                | Self::CalculationType
        )
    }

    /// The class key of the bundled vocabularies.
    fn key(self) -> &'static str {
        match self.family() {
            Self::Object => "Object",
            Self::StandardAttribute => "StandardAttribute",
            Self::StandardTabularSection => "StandardTabularSection",
            Self::Attribute => "Attribute",
            Self::TabularSection => "TabularSection",
            Self::Dimension => "Dimension",
            Self::Resource => "Resource",
            Self::Column => "Column",
            Self::LineNumber => "LineNumber",
            Self::TurnoversOnly => "TurnoversOnly",
            Self::Predefined => "Predefined",
            Self::PredefinedItem => "PredefinedItem",
            Self::ExtDimensionType => "ExtDimensionType",
            Self::CalculationType => "CalculationType",
            Self::AddressingAttribute => "AddressingAttribute",
            Self::Field => "Field",
            Self::Table => "Table",
            Self::Cube => "Cube",
            Self::DimensionTable => "DimensionTable",
            Self::Function => "Function",
            Self::Form => "Form",
            Self::Template => "Template",
            Self::Command => "Command",
            Self::EnumValue => "EnumValue",
            Self::Operation => "Operation",
            Self::Parameter => "Parameter",
            Self::Method => "Method",
            Self::UrlTemplate => "UrlTemplate",
            Self::IntegrationServiceChannel => "IntegrationServiceChannel",
            Self::Recalculation => "Recalculation",
        }
    }
}

/// The names the report prints for XML elements.
pub trait Labels {
    fn kind<'a>(&self, tag: &'a str) -> &'a str;
    fn property<'a>(&self, owner: &str, tag: &'a str) -> &'a str;
    /// The property of a node of a metadata class. The class decides the
    /// wording; `owner` stays the object kind for the labels that belong to
    /// the object itself.
    fn property_of<'a>(&self, class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
        let _ = class;
        self.property(owner, tag)
    }

    fn standard_attribute<'a>(&self, object_kind: &str, tag: &'a str) -> &'a str {
        self.property(object_kind, tag)
    }

    /// The vocabulary language of the report.
    fn language(&self) -> crate::values::Language {
        crate::values::Language::Russian
    }

    /// The language of the metadata names (kinds, type groups, type names).
    /// The platform follows the configuration's own language there, not the
    /// report's.
    fn kind_language(&self) -> crate::values::Language {
        self.language()
    }
}

pub struct Russian;

/// The platform's English property names. The configuration's own kind names
/// stay in its language, as the platform keeps them.
pub struct English;

/// One printed name: the Russian wording always, the English wording when it
/// was measured. An absent English wording means the platform prints the
/// Russian text in its English report — the one substitution the report allows.
#[derive(Deserialize)]
struct Bilingual {
    ru: String,
    #[serde(default)]
    en: Option<String>,
}

/// A label entry: either the two wordings inline, or a reference to the single
/// stored record in `shared`. A reference keeps one copy of a wording the
/// standard attribute class and the name vocabulary spell the same way.
#[derive(Deserialize)]
#[serde(untagged)]
enum LabelEntry {
    Inline(Bilingual),
    Ref {
        #[serde(rename = "ref")]
        reference: String,
    },
}

/// An owner's or class's own property. The English wording is absent when the
/// platform's English report keeps the shared wording, which the `shared`
/// section then names; the Russian wording is always this owner's own.
#[derive(Deserialize)]
struct OwnerEntry {
    ru: String,
    #[serde(default)]
    en: Option<String>,
    /// An English-only measurement: the row has no counterpart in the
    /// per-owner source and so does not take part in the shared-tag index.
    #[serde(default)]
    en_only: bool,
}

/// A class's own wording: the Russian label the class prints and its English
/// wording.
#[derive(Deserialize)]
struct ClassOverride {
    class: String,
    ru: String,
    en: String,
}

/// The one bundled label vocabulary. The sections are the platform's scopes,
/// not language variants: each entry holds the Russian and the English wording
/// side by side.
///
/// - `kinds` — the printed kind of a metadata object;
/// - `owners` — the names of an owner kind's or a class's own properties;
/// - `standard_attributes` — the standard attribute class's properties, one
///   entry per tag (`StandardAttributes.<Tag>`), never one per attribute name;
/// - `shared` — the standard attributes' names and the collection tags;
/// - `standard` — the ordinary attribute properties;
/// - `class_overrides` — the per-class wording of a Russian label.
#[derive(Deserialize)]
struct Vocabulary {
    kinds: HashMap<String, Bilingual>,
    owners: HashMap<String, HashMap<String, OwnerEntry>>,
    standard_attributes: HashMap<String, LabelEntry>,
    shared: HashMap<String, Bilingual>,
    standard: HashMap<String, Bilingual>,
    class_overrides: Vec<ClassOverride>,
}

static VOCABULARY: LazyLock<Vocabulary> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/labels.json"))
        .expect("the bundled label vocabulary is valid JSON")
});

/// The class overrides, keyed by the class and the Russian label the class
/// prints (the platform's English report was measured against the Russian
/// wording).
static CLASS_OVERRIDES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    VOCABULARY
        .class_overrides
        .iter()
        .map(|entry| (format!("{}|{}", entry.class, entry.ru), entry.en.clone()))
        .collect()
});

fn class_override(class: &str, russian: &str) -> Option<&'static str> {
    CLASS_OVERRIDES
        .get(&format!("{class}|{russian}"))
        .map(String::as_str)
}

/// An owner's or class's own entry for a tag.
fn owner_entry(owner: &str, tag: &str) -> Option<&'static OwnerEntry> {
    VOCABULARY
        .owners
        .get(owner)
        .and_then(|table| table.get(tag))
}

/// The shared wording of a tag (the standard attributes' names and the
/// collection tags), when the owner has no wording of its own.
fn shared_entry(tag: &str) -> Option<&'static Bilingual> {
    VOCABULARY.shared.get(tag)
}

/// The standard attribute class's own entry for a property tag. The table is
/// keyed once per tag, not once per standard attribute name; a reference
/// resolves to the single stored record in `shared`.
fn standard_attribute_entry(tag: &str) -> Option<&'static Bilingual> {
    match VOCABULARY
        .standard_attributes
        .get(&format!("StandardAttributes.{tag}"))?
    {
        LabelEntry::Inline(entry) => Some(entry),
        LabelEntry::Ref { reference } => VOCABULARY.shared.get(reference),
    }
}

/// The tags every owner spells the same way, derived from the bundled
/// per-owner tables rather than stored as a second copy of the labels.
static UNIQUE: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut seen = HashMap::<&'static str, (&'static str, bool)>::new();
    let mut note = |tag: &'static str, label: &'static str| match seen.get(tag) {
        Some((other, _)) if *other != label => {
            if let Some(entry) = seen.get_mut(tag) {
                entry.1 = true;
            }
        }
        Some(_) => {}
        None => {
            seen.insert(tag, (label, false));
        }
    };
    for table in VOCABULARY.owners.values() {
        for (tag, entry) in table {
            if entry.en_only {
                continue;
            }
            note(tag.as_str(), entry.ru.as_str());
        }
    }
    for (key, entry) in &VOCABULARY.standard_attributes {
        let tag = key.strip_prefix("StandardAttributes.").unwrap_or(key);
        match entry {
            LabelEntry::Inline(entry) => note(tag, entry.ru.as_str()),
            LabelEntry::Ref { reference } => {
                if let Some(entry) = VOCABULARY.shared.get(reference) {
                    note(tag, entry.ru.as_str());
                }
            }
        }
    }
    seen.into_iter()
        .filter(|(_, (_, conflicted))| !*conflicted)
        .map(|(tag, (label, _))| (tag, label))
        .collect()
});

/// The standard-attribute classes the platform treats as one attribute class:
/// they borrow the attribute vocabulary and print the concatenated standard
/// names.
fn borrows_attribute(owner: &str) -> bool {
    matches!(
        owner,
        "Attribute"
            | "TabularAttribute"
            | "TabularSection"
            | "AccountingFlag"
            | "ExtDimensionAccountingFlag"
    )
}

/// The Russian wording of a property: the owner's own table, then the shared
/// standard-attribute names, then the tag every owner spells the same way,
/// and the tag itself for a property no measured vocabulary names.
fn russian_property<'a>(owner: &str, tag: &'a str) -> &'a str {
    if owner.starts_with("StandardAttribute") {
        if let Some(entry) = standard_attribute_entry(tag) {
            return entry.ru.as_str();
        }
    } else if borrows_attribute(owner) {
        if let Some(entry) = VOCABULARY.standard.get(tag) {
            return entry.ru.as_str();
        }
        if let Some(entry) = standard_attribute_entry(tag) {
            return entry.ru.as_str();
        }
    } else if let Some(entry) = owner_entry(owner, tag) {
        return entry.ru.as_str();
    }
    if let Some(entry) = shared_entry(tag) {
        return entry.ru.as_str();
    }
    if let Some(label) = UNIQUE.get(tag) {
        return label;
    }
    tag
}

/// The English wording of a property. Every step reads the English field of
/// the same entry the Russian wording comes from; there is no fallback to the
/// Russian wording, because the entry always carries both.
fn english_property<'a>(owner: &str, tag: &'a str) -> &'a str {
    // A standard attribute's own properties keep the configuration language;
    // an ordinary attribute's properties are translated.
    if owner.starts_with("StandardAttribute") {
        return russian_property(owner, tag);
    }
    if borrows_attribute(owner) {
        if let Some(entry) = VOCABULARY.standard.get(tag)
            && let Some(name) = entry.en.as_deref()
        {
            return name;
        }
        if let Some(entry) = standard_attribute_entry(tag)
            && let Some(name) = entry.en.as_deref()
        {
            return name;
        }
    } else if let Some(entry) = owner_entry(owner, tag)
        && let Some(name) = entry.en.as_deref()
    {
        return name;
    }
    if let Some(entry) = shared_entry(tag)
        && let Some(name) = entry.en.as_deref()
    {
        return name;
    }
    russian_property(owner, tag)
}

/// The Russian wording of a property of a metadata class.
fn russian_property_of<'a>(class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
    // A standard attribute's own properties keep the concatenated identifiers
    // (`СвязиПараметровВыбора`, `БыстрыйВыбор`): the owner already names its
    // kind, and the attribute table holds them.
    if class.is_standard() {
        return russian_property(owner, tag);
    }
    // A chart of accounts' `ExtDimensionTypes` property heads a reference
    // list whose label is written in words (`Виды субконто`), while the
    // standard tabular section of the same tag keeps the one-word name
    // (`ВидыСубконто`) through the table above.
    if class == NodeClass::Object && owner == "ChartOfAccounts" && tag == "ExtDimensionTypes" {
        return "Виды субконто";
    }
    // The same for a chart of calculation types: the property is
    // `Базовые планы видов расчета`, the standard tabular section of the
    // same tag keeps `БазовыеВидыРасчета`.
    if class == NodeClass::Object
        && owner == "ChartOfCalculationTypes"
        && tag == "BaseCalculationTypes"
    {
        return "Базовые планы видов расчета";
    }
    // A register's addressing attribute is an ordinary attribute for the
    // platform, even though its XML tag is its own.
    if class == NodeClass::AddressingAttribute {
        return russian_property("Attribute", tag);
    }
    let class = class.family();
    if class != NodeClass::Object && class != NodeClass::Attribute {
        // A class with its own vocabulary names its properties itself
        // (`Table`, `Cube`, `Dimension`); the object-level names are the
        // fallback for the tags the class does not have.
        if let Some(entry) = owner_entry(class.key(), tag) {
            return entry.ru.as_str();
        }
    }
    russian_property(owner, tag)
}

/// The English wording of a property of a metadata class.
fn english_property_of<'a>(class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
    // A standard attribute's own properties keep the configuration language
    // (`СвязиПараметровВыбора`), whatever the report language.
    if class.is_standard() {
        return russian_property_of(class, owner, tag);
    }
    let russian = russian_property_of(class, owner, tag);
    if class == NodeClass::Object {
        // The object's own measured English wording wins over the shared
        // object vocabulary (`Periodicity` on a calculation register is
        // `Period`); the object vocabulary then names the tags no kind table
        // has (`Predefined` on a web socket client).
        let owner_english = owner_entry(owner, tag)
            .and_then(|entry| entry.en.as_deref())
            .or_else(|| {
                (owner.starts_with("StandardAttribute") || borrows_attribute(owner))
                    .then(|| standard_attribute_entry(tag).and_then(|entry| entry.en.as_deref()))
                    .flatten()
            });
        if let Some(name) = owner_english {
            return name;
        }
        if let Some(name) = class_override("Object", russian) {
            return name;
        }
        return english_property(owner, tag);
    }
    // The class's measured vocabulary wins for a class node: a dimension's
    // `Режим пароля` is `Conceal value`, not the attribute table's
    // `Password Mode`.
    if let Some(name) = class_override(class.key(), russian) {
        return name;
    }
    english_property(owner, tag)
}

impl Labels for Russian {
    fn kind<'a>(&self, tag: &'a str) -> &'a str {
        VOCABULARY
            .kinds
            .get(tag)
            .map(|entry| entry.ru.as_str())
            .unwrap_or(tag)
    }

    fn property<'a>(&self, owner: &str, tag: &'a str) -> &'a str {
        russian_property(owner, tag)
    }

    fn property_of<'a>(&self, class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
        russian_property_of(class, owner, tag)
    }
}

impl Labels for English {
    fn kind<'a>(&self, tag: &'a str) -> &'a str {
        // The English report names a metadata kind by its internal name
        // (`CommonForm`), which the bundled kind entry carries as its English
        // wording.
        VOCABULARY
            .kinds
            .get(tag)
            .map(|entry| entry.en.as_deref().unwrap_or(entry.ru.as_str()))
            .unwrap_or(tag)
    }

    fn property<'a>(&self, owner: &str, tag: &'a str) -> &'a str {
        english_property(owner, tag)
    }

    fn property_of<'a>(&self, class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
        english_property_of(class, owner, tag)
    }

    fn standard_attribute<'a>(&self, object_kind: &str, tag: &'a str) -> &'a str {
        russian_property(object_kind, tag)
    }

    fn language(&self) -> crate::values::Language {
        crate::values::Language::English
    }
}

/// A report's two vocabularies: the kind names follow the configuration's
/// language, the property names the report's language.
pub struct ReportVocabulary<'a> {
    pub kinds: &'a dyn Labels,
    pub properties: &'a dyn Labels,
    /// The language of the metadata names inside a value (`Languages`, the
    /// `Style.Основной` of a content entry, `Число` of a type). 8.5 follows
    /// the report, 8.3.27 the configuration.
    pub content_language: crate::values::Language,
}

impl Labels for ReportVocabulary<'_> {
    fn kind<'a>(&self, tag: &'a str) -> &'a str {
        self.kinds.kind(tag)
    }

    fn property<'a>(&self, owner: &str, tag: &'a str) -> &'a str {
        self.properties.property(owner, tag)
    }

    fn property_of<'a>(&self, class: NodeClass, owner: &str, tag: &'a str) -> &'a str {
        self.properties.property_of(class, owner, tag)
    }

    fn standard_attribute<'a>(&self, object_kind: &str, tag: &'a str) -> &'a str {
        self.properties.standard_attribute(object_kind, tag)
    }

    fn language(&self) -> crate::values::Language {
        self.properties.language()
    }

    fn kind_language(&self) -> crate::values::Language {
        self.content_language
    }
}

#[cfg(test)]
mod tests {
    use super::{English, Labels, NodeClass, Russian};

    #[test]
    fn every_reference_resolves_to_the_shared_record() {
        for (key, entry) in &super::VOCABULARY.standard_attributes {
            if let super::LabelEntry::Ref { reference } = entry {
                assert!(
                    super::VOCABULARY.shared.contains_key(reference),
                    "{key} references the missing shared entry {reference}"
                );
            }
        }
    }

    #[test]
    fn a_referenced_standard_attribute_keeps_its_name() {
        let owner = "StandardAttribute:Catalog";
        assert_eq!(
            Russian.property_of(NodeClass::StandardAttribute, owner, "Ref"),
            "Ссылка"
        );
        assert_eq!(
            English.property_of(NodeClass::StandardAttribute, owner, "Ref"),
            "Ссылка"
        );
    }

    #[test]
    fn a_command_tooltip_has_its_russian_label() {
        assert_eq!(Russian.property("Command", "ToolTip"), "Подсказка");
    }

    #[test]
    fn a_command_tooltip_is_english_in_the_english_report() {
        assert_eq!(English.property("Command", "ToolTip"), "Tooltip");
    }

    #[test]
    fn a_standard_attribute_keeps_its_concatenated_name_in_both_reports() {
        let owner = "StandardAttribute:Catalog";
        assert_eq!(
            Russian.property_of(NodeClass::StandardAttribute, owner, "DataHistory"),
            "ИсторияДанных"
        );
        assert_eq!(
            English.property_of(NodeClass::StandardAttribute, owner, "DataHistory"),
            "ИсторияДанных"
        );
    }

    #[test]
    fn an_ordinary_attribute_keeps_the_spaced_name() {
        assert_eq!(
            Russian.property_of(NodeClass::Attribute, "Catalog", "DataHistory"),
            "История данных"
        );
        assert_eq!(
            English.property_of(NodeClass::Attribute, "Catalog", "DataHistory"),
            "Track versions"
        );
    }

    #[test]
    fn an_addressing_attribute_borrows_the_attribute_vocabulary() {
        assert_eq!(
            Russian.property_of(
                NodeClass::AddressingAttribute,
                "Task",
                "ChoiceParameterLinks"
            ),
            "Связи параметров выбора"
        );
        assert_eq!(
            English.property_of(
                NodeClass::AddressingAttribute,
                "Task",
                "ChoiceParameterLinks"
            ),
            "Filter by reference"
        );
    }

    #[test]
    fn a_class_vocabulary_names_its_own_properties() {
        assert_eq!(
            English.property_of(NodeClass::Dimension, "AccumulationRegister", "Format"),
            "Format"
        );
        assert_eq!(
            English.property_of(NodeClass::Field, "ExternalDataSource", "FillValue"),
            "Default value"
        );
        assert_eq!(
            English.property_of(NodeClass::Table, "ExternalDataSource", "TableType"),
            "Table type"
        );
    }

    #[test]
    fn an_object_property_falls_back_to_the_object_vocabulary() {
        assert_eq!(
            English.property_of(NodeClass::Object, "WebSocketClient", "Predefined"),
            "Predefined"
        );
        assert_eq!(
            Russian.property_of(NodeClass::Object, "WebSocketClient", "Predefined"),
            "Предопределенный"
        );
    }

    #[test]
    fn the_object_kind_resolves_a_shared_russian_name() {
        assert_eq!(
            English.property_of(NodeClass::Object, "CalculationRegister", "Periodicity"),
            "Period"
        );
        assert_eq!(
            English.property_of(NodeClass::Object, "InformationRegister", "Periodicity"),
            "Periodicity"
        );
    }
}
