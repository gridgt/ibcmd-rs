//! The report tree: objects nested by ownership, properties nested by the
//! platform's groups (`Стандартные реквизиты → Родитель → ФормаВыбора`).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::LazyLock;

use ibcmd_apply_check::apply_check::{
    Change, ChangeOp, ConfigurationObjects, Element, ObjectDiff, ObjectOp, Seg, TreeDiff,
};
use serde::{Deserialize, Serialize};

use crate::labels::{Labels, NodeClass};
use crate::values::Language;
use crate::values::{event_presentation, is_localizable_tag};

/// The platform's Russian names and defaults of the mobile application
/// functionalities.
#[derive(Deserialize)]
struct MobileFunctionalities {
    defaults: Vec<String>,
    entries: Vec<(String, String)>,
}

static MOBILE_FUNCTIONALITIES: LazyLock<MobileFunctionalities> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/mobile-functionalities.json"))
        .expect("the bundled mobile functionality vocabulary is valid JSON")
});

/// The platform's order of the configuration root properties, measured on the
/// `/CompareCfg` report of a configuration with every property changed. The
/// rest keep the XML order, after these.
#[rustfmt::skip]
const CONFIGURATION_ORDER: &[&str] = &[
    "KeepMappingToExtendedConfigurationObjectsByIDs",
    "DefaultRunMode",
    "ScriptVariant",
    "DefaultRoles",
    "IncludeHelpInContents",
    "UseManagedFormInOrdinaryApplication",
    "UseOrdinaryFormInManagedApplication",
    "CommonSettingsStorage",
    "ReportsUserSettingsStorage",
    "ReportsVariantsStorage",
    "FormDataSettingsStorage",
    "DynamicListsUserSettingsStorage",
    "URLExternalDataStorage",
    "DefaultReportForm",
    "DefaultReportVariantForm",
    "DefaultReportSettingsForm",
    "DefaultDynamicListSettingsForm",
    "DefaultSearchForm",
    "DefaultDataHistoryChangeHistoryForm",
    "DefaultDataHistoryVersionDataForm",
    "DefaultDataHistoryVersionDifferencesForm",
    "DefaultCollaborationSystemUsersChoiceForm",
    "UsedMobileApplicationFunctionalities",
    "StandaloneConfigurationRestrictionRoles",
    "MobileApplicationURLs",
    "AllowedIncomingShareRequestTypes",
    "DefaultStyle",
    "DataLockControlMode",
    "BinaryDataStorageMode",
    "ObjectAutonumerationMode",
    "ModalityUseMode",
    "SynchronousPlatformExtensionAndAddInCallUseMode",
    "InterfaceCompatibilityMode",
    "DatabaseTablespacesUseMode",
    "CompatibilityMode",
    "DefaultConstantsForm",
];

/// The platform's order of top-level object kinds: the order the kinds are
/// written in `Configuration.xml` under `<ChildObjects>`, which is also the
/// order the comparison report follows. Unknown kinds keep the diff order
/// after the listed ones.
#[rustfmt::skip]
const ROOT_KIND_ORDER: &[&str] = &[
    "Language",
    "Subsystem",
    "StyleItem",
    "Style",
    "CommonPicture",
    "Interface",
    "SessionParameter",
    "Role",
    "CommonTemplate",
    "FilterCriterion",
    "CommonModule",
    "CommonAttribute",
    "ExchangePlan",
    "XDTOPackage",
    "WebService",
    "HTTPService",
    "WSReference",
    "WebSocketClient",
    "EventSubscription",
    "ScheduledJob",
    "SettingsStorage",
    "FunctionalOption",
    "FunctionalOptionsParameter",
    "DefinedType",
    "Bot",
    "CommonCommand",
    "CommandGroup",
    "Constant",
    "CommonForm",
    "Catalog",
    "Document",
    "DocumentNumerator",
    "Sequence",
    "DocumentJournal",
    "Enum",
    "Report",
    "DataProcessor",
    "InformationRegister",
    "AccumulationRegister",
    "ChartOfCharacteristicTypes",
    "ChartOfAccounts",
    "AccountingRegister",
    "ChartOfCalculationTypes",
    "CalculationRegister",
    "BusinessProcess",
    "Task",
    "ExternalDataSource",
    "IntegrationService",
];

/// The configuration properties that hold a list of metadata references:
/// `/CompareCfg` prints them as a property group, an object-kind group and
/// `<--Kind.Name` entries.
const CONFIGURATION_REFERENCES: &[&str] = &[
    "DefaultRoles",
    "CommonSettingsStorage",
    "ReportsUserSettingsStorage",
    "ReportsVariantsStorage",
    "FormDataSettingsStorage",
    "DynamicListsUserSettingsStorage",
    "URLExternalDataStorage",
    "DefaultReportForm",
    "DefaultReportVariantForm",
    "DefaultReportSettingsForm",
    "DefaultDynamicListSettingsForm",
    "DefaultSearchForm",
    "DefaultDataHistoryChangeHistoryForm",
    "DefaultDataHistoryVersionDataForm",
    "DefaultDataHistoryVersionDifferencesForm",
    "DefaultCollaborationSystemUsersChoiceForm",
    "DefaultConstantsForm",
    "StandaloneConfigurationRestrictionRoles",
    "DefaultStyle",
    "DefaultLanguage",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Equal,
    Changed,
    FirstOnly,
    SecondOnly,
    OrderChanged,
}

impl Status {
    pub fn marker(self) -> &'static str {
        match self {
            Status::Equal => "",
            Status::Changed => "***",
            Status::FirstOnly => "-->",
            Status::SecondOnly => "<--",
            Status::OrderChanged => "^",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Property {
    pub name: String,
    /// The class that owns the property (`Catalog`, `StandardAttribute`,
    /// `Attribute`, `Dimension`, ...), the key of the value vocabulary.
    pub owner: String,
    /// The XML element the value belongs to, for the value vocabulary.
    pub xml_name: String,
    pub status: Status,
    /// The platform marks the group itself (`- ***Характеристики`) instead of
    /// printing a leaf and its values.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub group_only: bool,
    /// The value came from a localized string; an empty side has a special
    /// form (`Значение:` or a blank line).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub localized: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second: Option<String>,
}

/// One member of a structured property (`Тип`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Variant {
    pub status: Status,
    pub name: String,
}

/// A line of a structured property that is not a value pair: the platform
/// prints the change next to the name, without the property's value block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Inline {
    /// `Имя Различаются значения`.
    Values,
    /// `- Имя` and `Различаются значения` one level below.
    ValuesNested,
    /// `- Имя Объект присутствует только ...`.
    Presence(Status),
    /// A line printed as stored, with neither the property dash nor a
    /// marker: the `< Ложь` / `> Истина` pair under a command's visibility.
    Raw(String),
    /// `-->Имя`: a marker line without the property dash, as a body group
    /// (`***Шаблон начальной страницы`) prints its members.
    Marker(Status),
}

/// A group or a property: groups carry children, the leaf carries the change.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyNode {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Property>,
    /// Members of a structured property, printed one level below it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<Variant>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<PropertyNode>,
    /// A structured change printed inline with the name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline: Option<Inline>,
    /// Rendered body lines, present only for a body property.
    #[serde(skip)]
    pub body_text: Option<crate::body_text::BodyTextInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectNode {
    pub kind: String,
    pub name: String,
    pub status: Status,
    /// The canonical full name the diff paired (`Catalog.X`); the text
    /// writer and the body attachment need it, the JSON does not.
    #[serde(skip)]
    pub full: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<PropertyNode>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ObjectNode>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Report {
    pub objects: Vec<ObjectNode>,
    /// The configuration root's `(kind, name)`; its language is the
    /// configuration's, not the report's.
    #[serde(skip)]
    pub root: Option<(String, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<(String, String)>,
    /// Body differences, present only when the source was loaded with
    /// bodies. The text writer ignores them until the platform's body
    /// rendering is implemented; JSON exposes the list.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bodies: Vec<crate::bodies::BodyNode>,
    /// Whether the objects are nested under the configuration header. The
    /// platform nests them unless the run names an object list.
    #[serde(skip)]
    pub nested: bool,
    /// Whether the configuration header line is printed. The platform prints
    /// it unless the run names an object list that leaves the configuration
    /// out.
    #[serde(skip)]
    pub root_header: bool,
}

/// The object's name split into `(kind tag, name)` pairs.
fn pairs(name: &str) -> Vec<(&str, &str)> {
    name.split('.')
        .collect::<Vec<_>>()
        .chunks(2)
        .filter_map(|chunk| match chunk {
            [kind, object] => Some((*kind, *object)),
            _ => None,
        })
        .collect()
}

fn status_of(op: ObjectOp) -> Status {
    match op {
        ObjectOp::Added => Status::SecondOnly,
        ObjectOp::Removed => Status::FirstOnly,
        ObjectOp::Changed => Status::Changed,
    }
}

fn property_status(op: &ChangeOp) -> Status {
    match op {
        ChangeOp::Added => Status::SecondOnly,
        ChangeOp::Removed => Status::FirstOnly,
        ChangeOp::Modified { .. } => Status::Changed,
        ChangeOp::Reordered => Status::OrderChanged,
    }
}

fn group(nodes: &mut Vec<PropertyNode>, name: &str) -> usize {
    match nodes.iter().position(|node| node.name == name) {
        Some(index) => index,
        None => {
            nodes.push(PropertyNode {
                name: name.to_owned(),
                change: None,
                variants: Vec::new(),
                children: Vec::new(),
                inline: None,
                body_text: None,
            });
            nodes.len() - 1
        }
    }
}

fn insert_property(nodes: &mut Vec<PropertyNode>, groups: &[String], leaf: Property) {
    let Some((first, rest)) = groups.split_first() else {
        // A localized value arrives as one change per `item`/`content` leaf;
        // they all name the same property. Keep the first node: the platform
        // prints one `Синоним` line with every pair.
        if leaf.localized
            && nodes.iter().any(|node| {
                node.name == leaf.name
                    && node
                        .change
                        .as_ref()
                        .is_some_and(|change| change.localized && change.xml_name == leaf.xml_name)
            })
        {
            return;
        }
        nodes.push(PropertyNode {
            name: leaf.name.clone(),
            change: Some(leaf),
            variants: Vec::new(),
            children: Vec::new(),
            inline: None,
            body_text: None,
        });
        return;
    };
    let index = group(nodes, first);
    insert_property(&mut nodes[index].children, rest, leaf);
}

/// The elements of a value list the platform folds into the property that owns
/// them: `ПараметрыВыбора`, `СвязьПоТипу`, `Формат` carry no `item` line.
fn is_list_element(tag: &str) -> bool {
    matches!(
        tag,
        "item" | "value" | "Value" | "Item" | "LinkItem" | "Link" | "Ref" | "content"
    )
}

/// The presentation of a `ValueList` property's first item: its
/// `xsi:type` local name, with the platform's word for `KeyAndValue`.
fn value_list_type(element: Option<&Element>, tag: &str) -> Option<String> {
    let list = element?.path(&["Properties", tag])?;
    // The model's own decoder writes prefixed names (`xr:Item`, `xr:Value`)
    // and `xsi:type` attributes; a parsed XML tree writes the local names.
    fn local_name(element: &Element) -> &str {
        element.name.rsplit(':').next().unwrap_or(&element.name)
    }
    let item = list
        .children
        .iter()
        .find(|child| local_name(child) == "Item")?;
    let value = item
        .children
        .iter()
        .find(|child| local_name(child) == "Value")?;
    let type_name = value
        .attr("type")
        .or_else(|| value.attr("xsi:type"))?
        .trim();
    let local = type_name.rsplit(':').next().unwrap_or(type_name);
    Some(match local {
        "KeyAndValue" => "КлючИЗначение".to_owned(),
        other => other.to_owned(),
    })
}

fn first_type(element: Option<&Element>) -> Option<&str> {
    element
        .and_then(|element| element.path(&["Properties", "Type"]))
        .and_then(|element| element.child("Type"))
        .map(|element| element.text.trim())
}

/// The platform's `Значение:` line for a common attribute's fill value. The
/// value is invalid (`Ошибочное значение`) when nil or when the attribute's
/// type cannot hold an empty value; an empty string keeps its `""` literal.
fn value_prefix(language: Language) -> &'static str {
    match language {
        Language::Russian => "Значение",
        Language::English => "Value",
    }
}

fn invalid_value(language: Language) -> &'static str {
    match language {
        Language::Russian => "Ошибочное значение",
        Language::English => "Erroneous value",
    }
}

fn fill_value_display(
    element: Option<&Element>,
    type_name: Option<&str>,
    language: Language,
) -> String {
    let Some(element) = element.and_then(|element| element.path(&["Properties", "FillValue"]))
    else {
        return format!("{}: {}", value_prefix(language), invalid_value(language));
    };
    if element.is_nil() {
        return format!("{}: {}", value_prefix(language), invalid_value(language));
    }
    let text = element.text.trim();
    if text.is_empty() {
        return if type_name == Some("xs:string") {
            format!("{}: \"\"", value_prefix(language))
        } else {
            format!("{}: {}", value_prefix(language), invalid_value(language))
        };
    }
    let presentation = crate::values::render(text, "CommonAttribute", "FillValue", language);
    format!("{}: {}", value_prefix(language), presentation.text)
}

fn element_at_path<'a>(
    element: Option<&'a Element>,
    path: &[ibcmd_apply_check::apply_check::Seg],
) -> Option<&'a Element> {
    let mut node = element?;
    for segment in path {
        if segment.name.starts_with('@') {
            continue;
        }
        node = node.children.iter().find(|child| {
            child.name == segment.name
                && (!matches!(
                    segment.name.as_str(),
                    "StandardAttribute" | "StandardTabularSection"
                ) || child.attr("name") == segment.label.as_deref())
        })?;
    }
    Some(node)
}

fn element_value(
    element: Option<&Element>,
    path: &[ibcmd_apply_check::apply_check::Seg],
) -> Option<String> {
    let node = element_at_path(element, path)?;
    if let Some(reference) = node.child("Ref") {
        return Some(reference.text.trim().to_owned());
    }
    if node.children.is_empty() {
        return Some(node.text.trim().to_owned());
    }
    None
}

fn localized_value(
    element: Option<&Element>,
    path: &[ibcmd_apply_check::apply_check::Seg],
) -> Option<String> {
    let mut node = element?;
    for segment in path {
        if segment.name == "item" || segment.name == "content" {
            break;
        }
        node = node.children.iter().find(|child| {
            child.name == segment.name
                && (!matches!(
                    segment.name.as_str(),
                    "StandardAttribute" | "StandardTabularSection"
                ) || child.attr("name") == segment.label.as_deref())
        })?;
    }
    let mut pairs = node
        .localized()
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .collect::<Vec<_>>();
    if pairs.is_empty() {
        return None;
    }
    // The platform prints every pair of a localized value on one line, in
    // language order and without a separator (`"en" - "Matrix""ru" - ...`).
    pairs.sort_by(|left, right| left.0.cmp(&right.0));
    Some(
        pairs
            .into_iter()
            .map(|(lang, text)| format!("\"{lang}\" - \"{text}\""))
            .collect::<Vec<_>>()
            .join(""),
    )
}

/// The platform prints a type description as one structured property:
/// `- ***Тип`, then the members that were added or removed (`-->Строка`,
/// `<--Число(10, 0)`). The leaves of the XML type element are not properties.
fn type_node(
    changes: &[Change],
    object_kind: &str,
    before: Option<&Element>,
    after: Option<&Element>,
    labels: &dyn Labels,
) -> Option<PropertyNode> {
    if object_kind == "StyleItem" {
        return None;
    }
    let structured = if changes
        .iter()
        .any(|change| change.path.iter().any(|segment| segment.name == "Source"))
    {
        "Source"
    } else if changes.iter().any(|change| {
        change
            .path
            .iter()
            .any(|segment| segment.name == "CommandParameterType")
    }) {
        "CommandParameterType"
    } else if changes
        .iter()
        .any(|change| change.path.iter().any(|segment| segment.name == "Type"))
    {
        "Type"
    } else {
        return None;
    };
    // The platform prints the first (main) side's type short (`Число`,
    // `Дата`) and the second (file) side's type with qualifiers
    // (`Число(10, 0)`, `Дата(Дата)`) — on every kind, not just a constant.
    let old = before
        .and_then(|element| element.path(&["Properties", structured]))
        .map(|element| type_variants(element, false, false, labels.kind_language()))
        .unwrap_or_default();
    let new = after
        .and_then(|element| element.path(&["Properties", structured]))
        .map(|element| type_variants(element, true, true, labels.kind_language()))
        .unwrap_or_default();
    let mut variants = Vec::new();
    for name in &old {
        if !new.contains(name) {
            variants.push(Variant {
                status: Status::FirstOnly,
                name: name.clone(),
            });
        }
    }
    for name in &new {
        if !old.contains(name) {
            variants.push(Variant {
                status: Status::SecondOnly,
                name: name.clone(),
            });
        }
    }
    let name = node_label(object_kind, structured, labels);
    Some(PropertyNode {
        name: name.clone(),
        change: Some(Property {
            name,
            owner: object_kind.to_owned(),
            xml_name: structured.to_owned(),
            status: Status::Changed,
            group_only: true,
            localized: false,
            first: None,
            second: None,
        }),
        variants,
        children: Vec::new(),
        inline: None,
        body_text: None,
    })
}

/// A template's `TemplateType` is a group of type presentations: the platform
/// prints `- ***Тип макетов различается` and one `-->`/`<--` leaf per side,
/// not a `TemplateType` property with a stored value.
fn template_type_node(
    changes: &[Change],
    object_kind: &str,
    before: Option<&Element>,
    after: Option<&Element>,
    language: Language,
) -> Option<PropertyNode> {
    if !matches!(object_kind, "Template" | "CommonTemplate") {
        return None;
    }
    if !changes.iter().any(|change| {
        change
            .path
            .last()
            .is_some_and(|segment| segment.name == "TemplateType")
    }) {
        return None;
    }
    let value = |element: Option<&Element>| {
        element
            .and_then(|element| element.path(&["Properties", "TemplateType"]))
            .map(|element| element.text.trim().to_owned())
            .filter(|text| !text.is_empty())
    };
    let old = value(before);
    let new = value(after);
    let mut variants = Vec::new();
    if let Some(old) = old.as_deref()
        && Some(old) != new.as_deref()
    {
        variants.push(Variant {
            status: Status::FirstOnly,
            name: template_type_presentation(old, language),
        });
    }
    if let Some(new) = new.as_deref()
        && Some(new) != old.as_deref()
    {
        variants.push(Variant {
            status: Status::SecondOnly,
            name: template_type_presentation(new, language),
        });
    }
    if variants.is_empty() {
        return None;
    }
    let name = match language {
        Language::Russian => "Тип макетов различается".to_owned(),
        Language::English => "Template types differ".to_owned(),
    };
    Some(PropertyNode {
        name: name.clone(),
        change: Some(Property {
            name,
            owner: object_kind.to_owned(),
            xml_name: "TemplateType".to_owned(),
            status: Status::Changed,
            group_only: true,
            localized: false,
            first: None,
            second: None,
        }),
        variants,
        children: Vec::new(),
        inline: None,
        body_text: None,
    })
}

fn template_type_presentation(token: &str, language: Language) -> String {
    let (ru, en) = match token {
        "SpreadsheetDocument" => ("Табличный документ", "Spreadsheet document"),
        "TextDocument" => ("Текстовый документ", "Text document"),
        "BinaryData" => ("Двоичные данные", "Binary data"),
        "ActiveDocument" => ("Активный документ", "Active document"),
        "HTMLDocument" => ("HTML документ", "HTML document"),
        "GeographicalSchema" => ("Географическая схема", "Geographical schema"),
        "GraphicalSchema" => ("Графическая схема", "Graphical schema"),
        "DataCompositionSchema" => ("Схема компоновки данных", "Data composition schema"),
        "DataCompositionAppearanceTemplate" => (
            "Макет оформления компоновки данных",
            "Data composition appearance template",
        ),
        "AddIn" => ("Внешняя компонента", "Add-in"),
        _ => return token.to_owned(),
    };
    match language {
        Language::Russian => ru.to_owned(),
        Language::English => en.to_owned(),
    }
}

fn type_variants(
    element: &Element,
    show_qualifiers: bool,
    show_date: bool,
    language: Language,
) -> Vec<String> {
    let qualifiers = element.child("NumberQualifiers");
    let date_qualifiers = element.child("DateQualifiers");
    let sole_type = element.children_named("Type").count() <= 1;
    let _ = sole_type;

    let mut out = Vec::new();
    for child in element.children_named("Type") {
        let name = type_name(
            &child.text,
            qualifiers,
            date_qualifiers,
            show_qualifiers,
            show_date,
            language,
        );
        if !out.contains(&name) {
            out.push(name);
        }
    }
    if out.is_empty() && !element.text.trim().is_empty() {
        out.push(type_name(
            element.text.trim(),
            qualifiers,
            date_qualifiers,
            show_qualifiers,
            show_date,
            language,
        ));
    }
    out
}

fn type_name(
    raw: &str,
    qualifiers: Option<&Element>,
    date_qualifiers: Option<&Element>,
    show_qualifiers: bool,
    show_date: bool,
    language: Language,
) -> String {
    let raw = raw.trim();
    if let Some(reference) = raw.strip_prefix("cfg:") {
        if let Some((kind, name)) = reference.split_once('.')
            && let Some(prefix) = reference_kind(kind)
        {
            return format!("{prefix}.{name}");
        }
        return reference.to_owned();
    }
    match raw {
        "xs:string" => "Строка".to_owned(),
        "xs:decimal" => {
            let digits = qualifiers.and_then(|value| value.child_text("Digits"));
            let fraction = qualifiers.and_then(|value| value.child_text("FractionDigits"));
            if !show_qualifiers {
                return "Число".to_owned();
            }
            match (digits, fraction) {
                (Some(digits), Some(fraction)) => format!("Число({digits}, {fraction})"),
                (Some(digits), None) => format!("Число({digits})"),
                _ => "Число".to_owned(),
            }
        }
        "xs:boolean" => "Булево".to_owned(),
        "xs:dateTime" => {
            if !show_qualifiers || !show_date {
                return "Дата".to_owned();
            }
            match date_qualifiers.and_then(|value| value.child_text("DateFractions")) {
                Some("Date") => {
                    if language == Language::English {
                        "Дата(Date)".to_owned()
                    } else {
                        "Дата(Дата)".to_owned()
                    }
                }
                Some("DateTime") => {
                    if language == Language::English {
                        "Дата(DateTime)".to_owned()
                    } else {
                        "Дата(ДатаВремя)".to_owned()
                    }
                }
                Some(fraction) => format!("Дата({fraction})"),
                None => "Дата".to_owned(),
            }
        }
        "xs:anyType" => "Произвольный".to_owned(),
        "v8:ValueStorage" => "Хранилище значения".to_owned(),
        "v8:Null" => "Неопределено".to_owned(),
        "v8:TypeSet" => "Набор типов".to_owned(),
        other => other.to_owned(),
    }
}

fn reference_kind(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "CatalogRef" => "СправочникСсылка",
        "CatalogObject" => "СправочникОбъект",
        "CatalogSelection" => "СправочникВыборка",
        "CatalogList" => "СправочникСписок",
        "ConstantManager" => "КонстантаМенеджер",
        "DocumentRef" => "ДокументСсылка",
        "DocumentObject" => "ДокументОбъект",
        "DocumentSelection" => "ДокументВыборка",
        "DocumentList" => "ДокументСписок",
        "EnumRef" => "ПеречислениеСсылка",
        "ChartOfAccountsRef" => "ПланСчетовСсылка",
        "ChartOfCalculationTypesRef" => "ПланВидовРасчетаСсылка",
        "ChartOfCharacteristicTypesRef" => "ПланВидовХарактеристикСсылка",
        "ExchangePlanRef" => "ПланОбменаСсылка",
        "BusinessProcessRef" => "БизнесПроцессСсылка",
        "TaskRef" => "ЗадачаСсылка",
        "DataProcessorRef" => "ОбработкаСсылка",
        "ReportRef" => "ОтчетСсылка",
        _ => return None,
    })
}

/// A structured list property (`Состав`, `Пакеты XDTO`) is a group of
/// groups, not a leaf per XML `Item`/`Object`.
fn list_node(
    changes: &[Change],
    object_kind: &str,
    before: Option<&Element>,
    after: Option<&Element>,
    labels: &dyn Labels,
) -> Option<PropertyNode> {
    let tag = if matches!(
        object_kind,
        "CommonAttribute" | "FunctionalOption" | "Subsystem" | "FilterCriterion" | "ExchangePlan"
    ) {
        "Content"
    } else if object_kind == "WebService" {
        "XDTOPackages"
    } else {
        return None;
    };
    if !changes
        .iter()
        .any(|change| change.path.iter().any(|segment| segment.name == tag))
    {
        return None;
    }
    let old = before.and_then(|element| element.path(&["Properties", tag]));
    let new = after.and_then(|element| element.path(&["Properties", tag]));
    let node = if tag == "Content" {
        content_node(object_kind, old, new, labels)
    } else {
        packages_node(object_kind, old, new, labels)
    };
    Some(node)
}

fn set_list_value(
    element: Option<&Element>,
    path: &[ibcmd_apply_check::apply_check::Seg],
    tag: &str,
    object_kind: &str,
    labels: &dyn Labels,
) -> String {
    let mut path = path;
    while matches!(
        path.last().map(|segment| segment.name.as_str()),
        Some("item" | "Link" | "LinkItem")
    ) {
        path = &path[..path.len() - 1];
    }
    let Some(node) = element_at_path(element, path) else {
        return String::new();
    };
    match tag {
        "ChoiceParameters" => node
            .children
            .iter()
            .filter(|child| child.name == "item")
            .filter_map(|child| {
                let name = child.attr("name")?;
                let node = child.child("value");
                let value = node.map(|value| value.text.trim()).unwrap_or_default();
                let presentation = if node
                    .is_some_and(|value| value.attr("type") == Some("xr:DesignTimeRef"))
                    || value.is_empty()
                {
                    ""
                } else {
                    match value {
                        "false" => match labels.kind_language() {
                            Language::Russian => "Ложь",
                            Language::English => "False",
                        },
                        "true" => match labels.kind_language() {
                            Language::Russian => "Истина",
                            Language::English => "True",
                        },
                        other => other.rsplit('.').next().unwrap_or(other),
                    }
                };
                Some(format!("{name}({presentation})"))
            })
            .collect::<Vec<_>>()
            .join(", "),
        "ChoiceParameterLinks" => node
            .children
            .iter()
            .filter(|child| child.name == "Link")
            .filter_map(|link| {
                let name = link.child("Name")?.text.trim();
                let data = link
                    .child("DataPath")
                    .map(|data| data.text.trim())
                    .unwrap_or_default();
                let field = set_field(data);
                let field = labels.standard_attribute(object_kind, &field);
                Some(format!("{name}({field})"))
            })
            .collect::<Vec<_>>()
            .join(", "),
        "LinkByType" => node
            .children
            .iter()
            .filter(|child| child.name == "DataPath")
            .map(|data| {
                let field = set_field(data.text.trim());
                labels.standard_attribute(object_kind, &field).to_owned()
            })
            .collect::<Vec<_>>()
            .join(", "),
        _ => String::new(),
    }
}

fn set_field(data: &str) -> String {
    // A data path names the object type, the object, then a kind/name pair per
    // step: `Catalog.<uuid>.TabularSection.TabularSection_1.Attribute.Attribute_1`.
    // The platform prints the step names only (`TabularSection_1.Attribute_1`).
    let parts = data.split('.').collect::<Vec<_>>();
    let tail = if parts.len() > 2 {
        &parts[2..]
    } else {
        &parts[..]
    };
    let names = tail
        .iter()
        .copied()
        .filter(|part| {
            !matches!(
                *part,
                "Attribute" | "TabularSection" | "StandardAttribute" | "Dimension" | "Resource"
            )
        })
        .collect::<Vec<_>>();
    if names.is_empty() {
        return data.to_owned();
    }
    names.join(".")
}

fn use_purposes(element: Option<&Element>, object_kind: &str, language: Language) -> String {
    let Some(element) = element.and_then(|element| element.path(&["Properties", "UsePurposes"]))
    else {
        return String::new();
    };
    let names = element
        .children
        .iter()
        .filter(|child| child.name == "Value")
        .map(|child| match child.text.trim() {
            "PlatformApplication" => match language {
                Language::Russian => "Приложение для платформы",
                Language::English => "PC application",
            },
            "MobilePlatformApplication" => match language {
                Language::Russian => "Приложение для мобильной платформы",
                Language::English => "Mobile platform application",
            },
            other => other,
        })
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>();
    let _ = object_kind;
    names.join(", ")
}

/// The printed name of a property of an object of `object_kind`: the class
/// of the node decides the vocabulary, the object kind is the fallback.
fn node_label(object_kind: &str, tag: &str, labels: &dyn Labels) -> String {
    let class = NodeClass::from_tag(object_kind).unwrap_or(NodeClass::Object);
    labels.property_of(class, object_kind, tag).to_owned()
}

fn group_property(object_kind: &str, name: &str, status: Status) -> Property {
    Property {
        name: name.to_owned(),
        owner: object_kind.to_owned(),
        xml_name: String::new(),
        status,
        group_only: true,
        localized: false,
        first: None,
        second: None,
    }
}

fn list_leaf(object_kind: &str, name: String, status: Status) -> PropertyNode {
    PropertyNode {
        name: name.clone(),
        change: Some(group_property(object_kind, &name, status)),
        variants: Vec::new(),
        children: Vec::new(),
        inline: None,
        body_text: None,
    }
}

fn content_entries(element: Option<&Element>) -> Vec<(String, String)> {
    let Some(element) = element else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for child in &element.children {
        let text = match child.name.as_str() {
            "Object" => child.text.trim(),
            "Item" => {
                let metadata = child.child_text("Metadata").unwrap_or_default().trim();
                if metadata.is_empty() {
                    child.text.trim()
                } else {
                    metadata
                }
            }
            _ => continue,
        };
        let Some((kind, name)) = text.split_once('.') else {
            continue;
        };
        if !kind.is_empty() && !name.is_empty() {
            out.push((kind.to_owned(), name.to_owned()));
        }
    }
    out
}

pub fn content_group(kind: &str, language: Language) -> (&'static str, &'static str) {
    // A configuration with an English language names the group in English;
    // measured on the search-form, chart and 851 pairs.
    if matches!(language, Language::English) {
        match kind {
            "CommonForm" => return ("CommonForms", "CommonForm"),
            "Style" => return ("Styles", "Style"),
            "Language" => return ("Languages", "Language"),
            "Role" => return ("Roles", "Role"),
            "Constant" => return ("Constants", "Constant"),
            "SettingsStorage" => return ("SettingsStorages", "SettingsStorage"),
            _ => {}
        }
    }
    match kind {
        "Catalog" => ("Справочники", "Справочник"),
        "Document" => ("Документы", "Документ"),
        "ExternalDataSource" => ("ВнешниеИсточникиДанных", "ВнешнийИсточникДанных"),
        "ExchangePlan" => ("ПланыОбмена", "ПланОбмена"),
        "ChartOfCharacteristicTypes" => ("ПланыВидовХарактеристик", "ПланВидовХарактеристик"),
        "ChartOfAccounts" => ("ПланыСчетов", "ПланСчетов"),
        "ChartOfCalculationTypes" => ("ПланыВидовРасчета", "ПланВидовРасчета"),
        "BusinessProcess" => ("БизнесПроцессы", "БизнесПроцесс"),
        "Task" => ("Задачи", "Задача"),
        "Role" => ("Роли", "Роль"),
        "SettingsStorage" => ("ХранилищаНастроек", "ХранилищеНастроек"),
        "Constant" => ("Константы", "Константа"),
        "CommonForm" => ("ОбщиеФормы", "ОбщаяФорма"),
        "Style" => ("Стили", "Стиль"),
        "Language" => ("Языки", "Язык"),
        "CommonTemplate" => ("ОбщиеМакеты", "ОбщийМакет"),
        "InformationRegister" => ("РегистрыСведений", "РегистрСведений"),
        "AccumulationRegister" => ("РегистрыНакопления", "РегистрНакопления"),
        "AccountingRegister" => ("РегистрыБухгалтерии", "РегистрБухгалтерии"),
        "CalculationRegister" => ("РегистрыРасчета", "РегистрРасчета"),
        "DocumentJournal" => ("ЖурналыДокументов", "ЖурналДокументов"),
        "Sequence" => ("Последовательности", "Последовательность"),
        "Enum" => ("Перечисления", "Перечисление"),
        "FilterCriterion" => ("КритерииОтбора", "КритерийОтбора"),
        "DocumentNumerator" => ("НумераторыДокументов", "НумераторДокументов"),
        "SessionParameter" => ("ПараметрыСеанса", "ПараметрСеанса"),
        "Report" => ("Отчеты", "Отчет"),
        "DataProcessor" => ("Обработки", "Обработка"),
        _ => ("Прочие", "Объект"),
    }
}

fn content_node(
    object_kind: &str,
    old: Option<&Element>,
    new: Option<&Element>,
    labels: &dyn Labels,
) -> PropertyNode {
    let mut groups = BTreeMap::<&'static str, (Vec<String>, Vec<String>)>::new();
    for (kind, name) in content_entries(old) {
        let (group, prefix) = content_group(&kind, labels.kind_language());
        groups
            .entry(group)
            .or_default()
            .0
            .push(format!("{prefix}.{name}"));
    }
    for (kind, name) in content_entries(new) {
        let (group, prefix) = content_group(&kind, labels.kind_language());
        groups
            .entry(group)
            .or_default()
            .1
            .push(format!("{prefix}.{name}"));
    }
    let mut children = Vec::new();
    for (group, (before, after)) in groups {
        let mut leaves = Vec::new();
        // The platform lists the members of one kind sorted by their full
        // reference name (`Справочник2` before `Справочник_`), not in the
        // order the packed form happens to keep them.
        let mut first_only = before
            .iter()
            .filter(|name| !after.contains(name))
            .cloned()
            .collect::<Vec<_>>();
        first_only.sort();
        let mut second_only = after
            .iter()
            .filter(|name| !before.contains(name))
            .cloned()
            .collect::<Vec<_>>();
        second_only.sort();
        for name in first_only {
            leaves.push(list_leaf(object_kind, name, Status::FirstOnly));
        }
        for name in second_only {
            leaves.push(list_leaf(object_kind, name, Status::SecondOnly));
        }
        if !leaves.is_empty() {
            children.push(PropertyNode {
                name: group.to_owned(),
                change: Some(group_property(object_kind, group, Status::Changed)),
                variants: Vec::new(),
                children: leaves,
                inline: None,
                body_text: None,
            });
        }
    }
    let name = labels.property(object_kind, "Content").to_owned();
    PropertyNode {
        name: name.clone(),
        change: Some(group_property(object_kind, &name, Status::Changed)),
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    }
}

/// The entries of a configuration reference-list property: either
/// `<xr:Item>Kind.Name</xr:Item>` or the direct text `Kind.Name`.
fn reference_entries(element: Option<&Element>) -> Vec<(String, String)> {
    let Some(element) = element else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for child in &element.children {
        if child.name != "Item" {
            continue;
        }
        if let Some((kind, name)) = child.text.trim().split_once('.')
            && !kind.is_empty()
            && !name.is_empty()
        {
            out.push((kind.to_owned(), name.to_owned()));
        }
    }
    if out.is_empty()
        && let Some((kind, name)) = element.text.trim().split_once('.')
        && !kind.is_empty()
        && !name.is_empty()
    {
        out.push((kind.to_owned(), name.to_owned()));
    }
    out
}

/// A configuration reference-list property as the platform prints it: the
/// property group, the object-kind group, then the added/removed references.
fn reference_node(
    object_kind: &str,
    tag: &str,
    before: Option<&Element>,
    after: Option<&Element>,
    labels: &dyn Labels,
    identity_only: bool,
) -> PropertyNode {
    let old = before.and_then(|element| element.path(&["Properties", tag]));
    let new = after.and_then(|element| element.path(&["Properties", tag]));
    let mut groups = BTreeMap::<&'static str, (Vec<String>, Vec<String>)>::new();
    for (kind, name) in reference_entries(old) {
        let (group, prefix) = content_group(&kind, labels.kind_language());
        groups
            .entry(group)
            .or_default()
            .0
            .push(format!("{prefix}.{name}"));
    }
    for (kind, name) in reference_entries(new) {
        let (group, prefix) = content_group(&kind, labels.kind_language());
        groups
            .entry(group)
            .or_default()
            .1
            .push(format!("{prefix}.{name}"));
    }
    let mut children = Vec::new();
    for (group, (before, after)) in groups {
        let mut leaves = Vec::new();
        for name in &before {
            if identity_only || !after.contains(name) {
                leaves.push(list_leaf(object_kind, name.clone(), Status::FirstOnly));
            }
        }
        for name in after.iter().rev() {
            if identity_only || !before.contains(name) {
                leaves.push(list_leaf(object_kind, name.clone(), Status::SecondOnly));
            }
        }
        if !leaves.is_empty() {
            children.push(PropertyNode {
                name: group.to_owned(),
                change: Some(group_property(object_kind, group, Status::Changed)),
                variants: Vec::new(),
                children: leaves,
                inline: None,
                body_text: None,
            });
        }
    }
    let name = node_label(object_kind, tag, labels);
    PropertyNode {
        name: name.clone(),
        change: Some(group_property(object_kind, &name, Status::Changed)),
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    }
}

/// A configuration's content-list property (`Additional full-text search
/// dictionaries`): the property group, one object-kind group, then the
/// added or removed references.
fn configuration_content_node(
    tag: &str,
    old: Option<&Element>,
    new: Option<&Element>,
    labels: &dyn Labels,
) -> PropertyNode {
    let mut groups = BTreeMap::<&'static str, (Vec<String>, Vec<String>)>::new();
    for (kind, name) in content_entries(old) {
        let (group, prefix) = content_group(&kind, labels.kind_language());
        groups
            .entry(group)
            .or_default()
            .0
            .push(format!("{prefix}.{name}"));
    }
    for (kind, name) in content_entries(new) {
        let (group, prefix) = content_group(&kind, labels.kind_language());
        groups
            .entry(group)
            .or_default()
            .1
            .push(format!("{prefix}.{name}"));
    }
    let mut children = Vec::new();
    for (group, (before, after)) in groups {
        let mut leaves = Vec::new();
        for name in &before {
            if !after.contains(name) {
                leaves.push(list_leaf("Configuration", name.clone(), Status::FirstOnly));
            }
        }
        for name in &after {
            if !before.contains(name) {
                leaves.push(list_leaf("Configuration", name.clone(), Status::SecondOnly));
            }
        }
        if !leaves.is_empty() {
            children.push(PropertyNode {
                name: group.to_owned(),
                change: Some(group_property("Configuration", group, Status::Changed)),
                variants: Vec::new(),
                children: leaves,
                inline: None,
                body_text: None,
            });
        }
    }
    let name = labels.property("Configuration", tag).to_owned();
    PropertyNode {
        name: name.clone(),
        change: Some(group_property("Configuration", &name, Status::Changed)),
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    }
}

/// Under `ByObjectIds` a reference to an object the other configuration does
/// not pair — same name, different uuid — is a property change even when the
/// printed reference is the same. The text diff cannot see it; the reference
/// resolves to a different identity.
pub fn add_mapping_reference_changes(
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    diff: &mut TreeDiff,
) {
    let uuids = |objects: &ConfigurationObjects| {
        objects
            .objects
            .values()
            .map(|object| (object.name.clone(), object.uuid.clone()))
            .collect::<BTreeMap<_, _>>()
    };
    let old_by_name = uuids(old);
    let new_by_name = uuids(new);
    let Some(root) = diff
        .objects
        .iter_mut()
        .find(|object| object.kind == "Configuration")
    else {
        return;
    };
    let (Some(before), Some(after)) = (root.before_element.as_ref(), root.after_element.as_ref())
    else {
        return;
    };
    for tag in CONFIGURATION_REFERENCES {
        let old_element = before.path(&["Properties", tag]);
        let new_element = after.path(&["Properties", tag]);
        let (Some(old_element), Some(new_element)) = (old_element, new_element) else {
            continue;
        };
        let differs = reference_entries(Some(old_element))
            .iter()
            .any(|(kind, name)| {
                let full = format!("{kind}.{name}");
                matches!(
                    (old_by_name.get(full.as_str()), new_by_name.get(full.as_str())),
                    (Some(old_uuid), Some(new_uuid)) if old_uuid != new_uuid
                )
            });
        if !differs
            || root
                .changes
                .iter()
                .any(|change| change.path.iter().any(|segment| segment.name == *tag))
        {
            continue;
        }
        root.changes.push(Change {
            path: vec![
                Seg {
                    name: "Properties".to_owned(),
                    label: None,
                },
                Seg {
                    name: (*tag).to_owned(),
                    label: None,
                },
            ],
            op: ChangeOp::Modified {
                old: old_element.text.trim().to_owned(),
                new: new_element.text.trim().to_owned(),
            },
        });
    }
}

fn functionality_map(element: Option<&Element>) -> BTreeMap<String, bool> {
    let mut map = BTreeMap::new();
    if let Some(element) = element
        .and_then(|element| element.path(&["Properties", "UsedMobileApplicationFunctionalities"]))
    {
        for child in &element.children {
            if child.name != "functionality" {
                continue;
            }
            let name = child.child_text("functionality").unwrap_or_default().trim();
            if name.is_empty() {
                continue;
            }
            let used = child
                .child_text("use")
                .is_some_and(|use_| use_.trim() == "true");
            map.insert(name.to_owned(), used);
        }
    }
    for (name, _) in &MOBILE_FUNCTIONALITIES.entries {
        let default = MOBILE_FUNCTIONALITIES.defaults.contains(name);
        map.entry(name.clone()).or_insert(default);
    }
    map
}

fn functionalities_text(map: &BTreeMap<String, bool>, commas: bool, language: Language) -> String {
    let english = matches!(language, Language::English);
    let mut lines = vec![if english {
        "Functionality:".to_owned()
    } else {
        "Функциональность:".to_owned()
    }];
    for (token, label) in &MOBILE_FUNCTIONALITIES.entries {
        let used = map.get(token).copied().unwrap_or(false);
        let label = if english {
            token.as_str()
        } else {
            label.as_str()
        };
        let value = match (english, used) {
            (true, true) => "True",
            (true, false) => "False",
            (false, true) => "Истина",
            (false, false) => "Ложь",
        };
        lines.push(format!("{label} = {value}"));
    }
    if commas {
        let last = lines.len() - 1;
        for (index, line) in lines.iter_mut().enumerate() {
            if index != last {
                line.push(',');
            }
        }
    }
    lines.join("\n")
}

fn mobile_urls_text(element: Option<&Element>, language: Language) -> String {
    let Some(element) =
        element.and_then(|element| element.path(&["Properties", "MobileApplicationURLs"]))
    else {
        return String::new();
    };
    let mut out = Vec::new();
    for value in &element.children {
        if value.name != "Value" {
            continue;
        }
        out.push(format!(
            "\"{}\"; Android: {}; iOS: {}; Windows: {}",
            value.child_text("baseUrl").unwrap_or_default().trim(),
            logical_text(value.child_text("useAndroid"), language),
            logical_text(value.child_text("useIOS"), language),
            logical_text(value.child_text("useWindows"), language),
        ));
    }
    out.join("\n")
}

/// A logical value the platform prints as a word (`Истина`/`Ложь`,
/// `True`/`False`).
fn logical_text(value: Option<&str>, language: Language) -> &'static str {
    let used = value.is_some_and(|value| value.trim() == "true");
    match (language, used) {
        (Language::English, true) => "True",
        (Language::English, false) => "False",
        (Language::Russian, true) => "Истина",
        (Language::Russian, false) => "Ложь",
    }
}

fn allowed_share_text(element: Option<&Element>, language: Language) -> String {
    let Some(element) = element
        .and_then(|element| element.path(&["Properties", "AllowedIncomingShareRequestTypes"]))
    else {
        return String::new();
    };
    let english = matches!(language, Language::English);
    let mut out = Vec::new();
    for value in &element.children {
        if value.name != "Value" {
            continue;
        }
        let processing = match value.child_text("processingVariant").unwrap_or("").trim() {
            "0" => {
                if english {
                    "View"
                } else {
                    "Просмотр"
                }
            }
            "-1" => {
                if english {
                    "Edit"
                } else {
                    "Редактирование"
                }
            }
            other => other,
        };
        out.push(format!(
            "\"{}\"; \"{}\"; \"{}\"; {}; {}",
            value.child_text("mime").unwrap_or_default().trim(),
            value.child_text("uti").unwrap_or_default().trim(),
            value.child_text("ext").unwrap_or_default().trim(),
            processing,
            logical_text(value.child_text("isCustom"), language),
        ));
    }
    out.join("\n")
}

fn config_text_node(
    object_kind: &str,
    tag: &str,
    first: String,
    second: String,
    labels: &dyn Labels,
) -> Option<PropertyNode> {
    if first == second {
        return None;
    }
    let name = node_label(object_kind, tag, labels);
    Some(PropertyNode {
        name: name.clone(),
        change: Some(Property {
            name,
            owner: object_kind.to_owned(),
            xml_name: "FillValueDisplay".to_owned(),
            status: Status::Changed,
            group_only: false,
            localized: false,
            first: Some(first),
            second: Some(second),
        }),
        variants: Vec::new(),
        children: Vec::new(),
        inline: None,
        body_text: None,
    })
}

fn packages_node(
    object_kind: &str,
    old: Option<&Element>,
    new: Option<&Element>,
    labels: &dyn Labels,
) -> PropertyNode {
    let values = |element: Option<&Element>| {
        element
            .map(|element| {
                element
                    .children
                    .iter()
                    .map(|child| {
                        child
                            .child_text("Value")
                            .unwrap_or(&child.text)
                            .trim()
                            .to_owned()
                    })
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    let before = values(old);
    let after = values(new);
    let mut children = Vec::new();
    for value in &before {
        if !after.contains(value) {
            children.push(list_leaf(object_kind, value.clone(), Status::FirstOnly));
        }
    }
    for value in &after {
        if !before.contains(value) {
            children.push(list_leaf(object_kind, value.clone(), Status::SecondOnly));
        }
    }
    let name = labels.property(object_kind, "XDTOPackages").to_owned();
    PropertyNode {
        name: name.clone(),
        change: Some(group_property(object_kind, &name, Status::Changed)),
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    }
}

/// A property the older record layouts do not store: the platform reads an
/// absent or empty element as this evidenced default and prints no change.
enum EvidencedDefault {
    Empty,
    Text(&'static str),
}

fn evidenced_default(kind: &str, name: &str) -> Option<EvidencedDefault> {
    use ibcmd_schema::comparison_defaults::{PropertyDefault, comparison_default};
    Some(match comparison_default(kind, name)? {
        PropertyDefault::Empty => EvidencedDefault::Empty,
        PropertyDefault::Text(text) => EvidencedDefault::Text(text),
    })
}

fn normalized_property(element: Option<&Element>, name: &str, default: &str) -> Option<String> {
    let Some(property) = element
        .and_then(|element| element.child("Properties"))
        .and_then(|properties| properties.child(name))
    else {
        return Some(default.to_owned());
    };
    if !property.children.is_empty() {
        return Some(format!("<{} children>", property.children.len()));
    }
    let text = property.text.trim();
    Some(if text.is_empty() {
        default.to_owned()
    } else {
        text.to_owned()
    })
}

fn is_evidenced_default(
    change: &Change,
    kind: &str,
    before: Option<&Element>,
    after: Option<&Element>,
) -> bool {
    // `xsi:nil` against a typed empty value is a change of the value's form,
    // not an equal default text.
    if change
        .path
        .last()
        .is_some_and(|segment| segment.name.starts_with('@'))
    {
        return false;
    }
    let mut segments = change.path.iter();
    let mut name = None;
    while let Some(segment) = segments.next() {
        if segment.name == "Properties" {
            name = segments.next().map(|segment| segment.name.as_str());
            break;
        }
    }
    let Some(name) = name else {
        return false;
    };
    let Some(default) = evidenced_default(kind, name) else {
        return false;
    };
    let default = match default {
        EvidencedDefault::Empty => "",
        EvidencedDefault::Text(text) => text,
    };
    normalized_property(before, name, default) == normalized_property(after, name, default)
}

fn register_record_items(element: Option<&Element>) -> BTreeSet<String> {
    let Some(list) = element
        .and_then(|element| element.child("Properties"))
        .and_then(|properties| properties.child("RegisterRecords"))
    else {
        return BTreeSet::new();
    };
    list.children
        .iter()
        .filter(|child| child.name == "Item")
        .map(|child| child.text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .collect()
}

fn register_records_group(kind: &str) -> (&'static str, usize) {
    // The group titles are Russian in both report languages: the platform
    // does not translate them, so they stay beside the schema's rank.
    let title = match kind {
        "AccountingRegister" => "РегистрыБухгалтерии",
        "AccumulationRegister" => "РегистрыНакопления",
        "CalculationRegister" => "РегистрыРасчета",
        "InformationRegister" => "РегистрыСведений",
        _ => "Регистры",
    };
    let rank = ibcmd_schema::register_records::register_record_rank(kind)
        .unwrap_or(ibcmd_schema::register_records::REGISTER_RECORD_KINDS.len());
    (title, rank)
}

fn register_record_leaf(
    kind: &str,
    name: &str,
    status: Status,
    labels: &dyn Labels,
) -> PropertyNode {
    let label = format!("{}.{}", labels.kind(kind), name);
    PropertyNode {
        name: label.clone(),
        change: Some(Property {
            name: label,
            owner: "Document".to_owned(),
            xml_name: "RegisterRecords".to_owned(),
            status,
            group_only: true,
            localized: false,
            first: None,
            second: None,
        }),
        variants: Vec::new(),
        children: Vec::new(),
        inline: None,
        body_text: None,
    }
}

fn add_register_item(
    groups: &mut BTreeMap<usize, (&'static str, Vec<PropertyNode>)>,
    item: &str,
    status: Status,
    labels: &dyn Labels,
) {
    let Some((kind, name)) = item.split_once('.') else {
        return;
    };
    let (label, rank) = register_records_group(kind);
    groups
        .entry(rank)
        .or_insert_with(|| (label, Vec::new()))
        .1
        .push(register_record_leaf(kind, name, status, labels));
}

/// The platform groups a document's records (`Движения`) by register kind and
/// prints each added or removed register as an object header.
fn register_records_node(
    object_kind: &str,
    before: Option<&Element>,
    after: Option<&Element>,
    labels: &dyn Labels,
) -> Option<PropertyNode> {
    // A one-sided object prints its header and added children only: the
    // platform does not print its properties.
    let (before, after) = (before?, after?);
    let old = register_record_items(Some(before));
    let new = register_record_items(Some(after));
    if old == new {
        return None;
    }
    let mut groups = BTreeMap::<usize, (&'static str, Vec<PropertyNode>)>::new();
    for item in old.difference(&new) {
        add_register_item(&mut groups, item, Status::FirstOnly, labels);
    }
    for item in new.difference(&old) {
        add_register_item(&mut groups, item, Status::SecondOnly, labels);
    }
    if groups.is_empty() {
        return None;
    }
    let children = groups
        .into_values()
        .map(|(label, children)| PropertyNode {
            name: label.to_owned(),
            change: Some(group_property("Document", label, Status::Changed)),
            variants: Vec::new(),
            children,
            inline: None,
            body_text: None,
        })
        .collect();
    Some(PropertyNode {
        name: labels.property(object_kind, "RegisterRecords").to_owned(),
        change: Some(group_property(
            object_kind,
            "RegisterRecords",
            Status::Changed,
        )),
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    })
}

fn choice_form_node(
    changes: &[Change],
    object_kind: &str,
    before: Option<&Element>,
    after: Option<&Element>,
    labels: &dyn Labels,
) -> Option<PropertyNode> {
    if !changes.iter().any(|change| {
        change
            .path
            .iter()
            .any(|segment| segment.name == "ChoiceForm")
            && !change
                .path
                .iter()
                .any(|segment| segment.name == "StandardAttributes")
    }) {
        return None;
    }
    let value = |element: Option<&Element>| {
        let node = element?.path(&["Properties", "ChoiceForm"])?;
        let text = node
            .child("Ref")
            .map(|reference| reference.text.trim())
            .unwrap_or_else(|| node.text.trim());
        if text.is_empty() {
            return None;
        }
        Some(match text.split_once('.') {
            Some(("CommonForm", name)) => {
                format!(
                    "{}.{name}",
                    content_group("CommonForm", labels.kind_language()).1
                )
            }
            _ => text.to_owned(),
        })
    };
    let old = value(before);
    let new = value(after);
    let mut variants = Vec::new();
    if old != new {
        if let Some(name) = old {
            variants.push(Variant {
                status: Status::FirstOnly,
                name,
            });
        }
        if let Some(name) = new {
            variants.push(Variant {
                status: Status::SecondOnly,
                name,
            });
        }
    }
    if variants.is_empty() {
        return None;
    }
    let group = PropertyNode {
        name: content_group("CommonForm", labels.kind_language())
            .0
            .to_owned(),
        change: Some(group_property(object_kind, "CommonForms", Status::Changed)),
        variants,
        children: Vec::new(),
        inline: None,
        body_text: None,
    };
    Some(PropertyNode {
        name: match labels.language() {
            Language::Russian => "Форма выбора".to_owned(),
            Language::English => "Choice form".to_owned(),
        },
        change: Some(group_property(object_kind, "ChoiceForm", Status::Changed)),
        variants: Vec::new(),
        children: vec![group],
        inline: None,
        body_text: None,
    })
}

/// External data source object kinds whose reference lists the platform prints
/// as grouped nodes instead of `Значение:` leaves.
const EXTERNAL_DATA_SOURCE_KINDS: &[&str] = &[
    "ExternalDataSource",
    "ExternalDataSourceTable",
    "ExternalDataSourceCube",
    "ExternalDataSourceCubeDimensionTable",
    "ExternalDataSourceFunction",
    "Table",
    "Cube",
    "DimensionTable",
    "Field",
    "Function",
];

const FORM_REFERENCE_TAGS: &[&str] = &[
    "DefaultObjectForm",
    "DefaultRecordForm",
    "DefaultListForm",
    "DefaultChoiceForm",
    "DefaultRecordAddForm",
    "DefaultFolderForm",
    "DefaultFolderChoiceForm",
    "DefaultForm",
    "DefaultSaveForm",
    "DefaultLoadForm",
    "DefaultSettingsForm",
    "DefaultVariantForm",
    "DefaultReportForm",
    "DefaultReportSettingsForm",
    "DefaultReportVariantForm",
    "DefaultSearchForm",
    "DefaultDynamicListSettingsForm",
    "DefaultConstantForm",
    "DefaultConstantsForm",
    "DefaultDataHistoryChangeHistoryForm",
    "DefaultDataHistoryVersionDataForm",
    "DefaultDataHistoryVersionDifferencesForm",
    "DefaultCollaborationSystemUsersChoiceForm",
    "AuxiliaryForm",
    "AuxiliaryObjectForm",
    "AuxiliaryListForm",
    "AuxiliaryChoiceForm",
    "AuxiliaryRecordForm",
    "AuxiliaryFolderForm",
    "AuxiliaryFolderChoiceForm",
    "AuxiliarySaveForm",
    "AuxiliaryLoadForm",
    "AuxiliarySettingsForm",
];

const FIELD_REFERENCE_TAGS: &[&str] = &["ParentField", "PresentationField", "DataVersionField"];

const FIELD_LIST_TAGS: &[&str] = &["KeyFields", "DataLockFields", "InputByString"];

const OBJECT_REFERENCE_TAGS: &[&str] = &[
    "BasedOn",
    "ExtDimensionTypes",
    "BinaryDataStorageLocationUseField",
    "Owners",
    "Numerator",
    "Location",
    "RegisterRecordsMap",
    "DocumentMap",
    "References",
    "DataSeparationUse",
    "DataSeparationValue",
    "ConditionalSeparation",
    "Documents",
    "RegisteredDocuments",
    "MainDataCompositionSchema",
    "SettingsStorage",
    "VariantsStorage",
    "AccountingFlag",
    "ExtDimensionAccountingFlag",
    "CharacteristicExtValues",
    "ChartOfAccounts",
    "ChartOfCalculationTypes",
    "BaseCalculationTypes",
    "ScheduleDate",
    "ScheduleValue",
    "ScheduleLink",
    "Task",
    "AddressingDimension",
    "MainAddressingAttribute",
    "Addressing",
    "CurrentPerformer",
];

/// A reference-list tag that only one kind means that way: the same tag is an
/// enumeration elsewhere (`Use` is `ForItem`/`ForFolder` on attributes).
fn kind_reference_tags(object_kind: &str) -> &'static [&'static str] {
    match object_kind {
        "FunctionalOptionsParameter" => &["Use"],
        _ => &[],
    }
}

/// A property the platform's `Full` report hides but its `Brief` report names
/// as changed (`UnfilledParentValue` of an external data source table).
pub(crate) const SKIPPED_EXTERNAL_TAGS: &[&str] = &["UnfilledParentValue"];

fn mentions_tag(changes: &[Change], tag: &str) -> bool {
    changes
        .iter()
        .any(|change| change.path.iter().any(|segment| segment.name == tag))
}

fn property_text(element: Option<&Element>, tag: &str) -> String {
    let Some(node) = element.and_then(|element| element.path(&["Properties", tag])) else {
        return String::new();
    };
    node.child("Ref")
        .map(|reference| reference.text.trim().to_owned())
        .unwrap_or_else(|| node.text.trim().to_owned())
}

fn property_children(element: Option<&Element>, tag: &str) -> Vec<String> {
    let Some(node) = element.and_then(|element| element.path(&["Properties", tag])) else {
        return Vec::new();
    };
    node.children
        .iter()
        .map(|child| child.text.trim().to_owned())
        .filter(|text| !text.is_empty())
        .collect()
}

fn side_variants(before: Vec<String>, after: Vec<String>) -> Vec<Variant> {
    let mut first = before
        .iter()
        .filter(|name| !after.contains(name))
        .cloned()
        .collect::<Vec<_>>();
    first.sort();
    let mut second = after
        .iter()
        .filter(|name| !before.contains(name))
        .cloned()
        .collect::<Vec<_>>();
    second.sort();
    first
        .into_iter()
        .map(|name| Variant {
            status: Status::FirstOnly,
            name,
        })
        .chain(second.into_iter().map(|name| Variant {
            status: Status::SecondOnly,
            name,
        }))
        .collect()
}

/// A property whose value is a reference list: the property node, the groups
/// the platform makes of the referenced kinds, and one leaf per reference.
/// One object-reference tag rendered as the platform's group of groups.
fn single_reference_node(
    changes: &[Change],
    object_kind: &str,
    before: Option<&Element>,
    after: Option<&Element>,
    labels: &dyn Labels,
    tag: &str,
) -> Option<PropertyNode> {
    if !mentions_tag(changes, tag) {
        return None;
    }
    let mut groups = BTreeMap::<String, (Vec<String>, Vec<String>)>::new();
    for (element, second) in [(before, false), (after, true)] {
        let mut texts = property_children(element, tag);
        if texts.is_empty() {
            let single = property_text(element, tag);
            if !single.is_empty() {
                texts = single.split('|').map(str::to_owned).collect();
            }
        }
        for text in texts {
            let Some((kind, _)) = text.split_once('.') else {
                continue;
            };
            let (group, _) = content_group(kind, labels.kind_language());
            let entry = groups.entry(group.to_owned()).or_default();
            let leaf = reference_path(&text, labels);
            if second {
                entry.1.push(leaf);
            } else {
                entry.0.push(leaf);
            }
        }
    }
    grouped_references(
        object_kind,
        tag,
        node_label(object_kind, tag, labels),
        groups,
        labels,
    )
}

fn grouped_references(
    owner: &str,
    tag: &str,
    name: String,
    groups: BTreeMap<String, (Vec<String>, Vec<String>)>,
    _labels: &dyn Labels,
) -> Option<PropertyNode> {
    let mut children = Vec::new();
    for (group, (before, after)) in groups {
        let variants = side_variants(before, after);
        if variants.is_empty() {
            continue;
        }
        children.push(PropertyNode {
            name: group,
            change: Some(group_property(owner, tag, Status::Changed)),
            variants,
            children: Vec::new(),
            inline: None,
            body_text: None,
        });
    }
    if children.is_empty() {
        return None;
    }
    Some(PropertyNode {
        name,
        change: Some(group_property(owner, tag, Status::Changed)),
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    })
}

/// The reference path with the platform's kind labels:
/// `ExternalDataSource.X.Table.T.Field.F` ->
/// `ВнешнийИсточникДанных.X.Таблица.T.Поле.F`.
fn reference_path(text: &str, labels: &dyn Labels) -> String {
    text.split('.')
        .collect::<Vec<_>>()
        .chunks(2)
        .filter(|pair| pair.len() == 2)
        .map(|pair| format!("{}.{}", labels.kind(pair[0]), pair[1]))
        .collect::<Vec<_>>()
        .join(".")
}

fn find_named_child<'a>(element: &'a Element, kind: &str, name: &str) -> Option<&'a Element> {
    let children = element.child("ChildObjects")?;
    for child in &children.children {
        if child.name == kind
            && child
                .path(&["Properties", "Name"])
                .is_some_and(|node| node.text.trim() == name)
        {
            return Some(child);
        }
        if let Some(found) = find_named_child(child, kind, name) {
            return Some(found);
        }
    }
    None
}

/// The platform prints a referenced field by its synonym (`Поле update DBCfg`),
/// not by the pasteable name (`Field_1`).
fn field_presentation(
    element: Option<&Element>,
    name: &str,
    labels: &dyn Labels,
) -> Option<String> {
    let field = find_named_child(element?, "Field", name)?;
    let synonym = field.path(&["Properties", "Synonym"])?;
    let pairs = synonym.localized();
    let preferred = match labels.language() {
        Language::Russian => "ru",
        Language::English => "en",
    };
    pairs
        .iter()
        .find(|(lang, _)| lang == preferred)
        .or_else(|| pairs.first())
        .map(|(_, text)| text.clone())
        .filter(|text| !text.is_empty())
}

fn reference_nodes(
    changes: &[Change],
    object_kind: &str,
    before: Option<&Element>,
    after: Option<&Element>,
    labels: &dyn Labels,
) -> Vec<PropertyNode> {
    let mut nodes = Vec::new();
    // A form reference (`DefaultListForm`) is grouped by the form's kind.
    for tag in FORM_REFERENCE_TAGS {
        if !mentions_tag(changes, tag) {
            continue;
        }
        let mut groups = BTreeMap::<String, (Vec<String>, Vec<String>)>::new();
        for (element, second) in [(before, false), (after, true)] {
            let text = property_text(element, tag);
            let Some((kind, name)) = text.split_once('.') else {
                continue;
            };
            let (group, _) = content_group(kind, labels.kind_language());
            let entry = groups.entry(group.to_owned()).or_default();
            let leaf = reference_path(&text, labels);
            let _ = name;
            if second {
                entry.1.push(leaf);
            } else {
                entry.0.push(leaf);
            }
        }
        if let Some(node) = grouped_references(
            object_kind,
            tag,
            node_label(object_kind, tag, labels),
            groups,
            labels,
        ) {
            nodes.push(node);
        }
    }
    // A field reference (`ParentField`) is grouped by its owner's kind and
    // printed with the full labelled path.
    for tag in FIELD_REFERENCE_TAGS {
        if !mentions_tag(changes, tag) {
            continue;
        }
        let mut groups = BTreeMap::<String, (Vec<String>, Vec<String>)>::new();
        for (element, second) in [(before, false), (after, true)] {
            let text = property_text(element, tag);
            let Some(root) = text.split('.').next() else {
                continue;
            };
            if text.is_empty() {
                continue;
            }
            let (group, _) = content_group(root, labels.kind_language());
            let entry = groups.entry(group.to_owned()).or_default();
            let leaf = reference_path(&text, labels);
            if second {
                entry.1.push(leaf);
            } else {
                entry.0.push(leaf);
            }
        }
        if let Some(node) = grouped_references(
            object_kind,
            tag,
            node_label(object_kind, tag, labels),
            groups,
            labels,
        ) {
            nodes.push(node);
        }
    }
    // A reference list that only one kind carries (`Use` of a functional
    // options parameter) is a reference list for that kind alone.
    for tag in kind_reference_tags(object_kind) {
        nodes.extend(single_reference_node(
            changes,
            object_kind,
            before,
            after,
            labels,
            tag,
        ));
    }
    // A field list (`KeyFields`) prints one `Поле <name>` leaf per field.
    for tag in FIELD_LIST_TAGS {
        if !mentions_tag(changes, tag) {
            continue;
        }
        let mut before_leaves = Vec::new();
        let mut after_leaves = Vec::new();
        for (element, leaves) in [(before, &mut before_leaves), (after, &mut after_leaves)] {
            for text in property_children(element, tag) {
                let name = text.rsplit('.').next().unwrap_or(&text);
                let leaf = if text.contains(".StandardAttribute.") {
                    let specific = labels.standard_attribute(object_kind, name);
                    if specific == name {
                        labels.standard_attribute("Attribute", name).to_owned()
                    } else {
                        specific.to_owned()
                    }
                } else {
                    field_presentation(element, name, labels)
                        .unwrap_or_else(|| format!("{} {name}", labels.kind("Field")))
                };
                leaves.push(leaf);
            }
        }
        // A field list keeps the stored order: the platform prints the
        // fields in the order the configuration lists them
        // (`Наименование` before `Код`), not sorted.
        let mut variants = Vec::new();
        for name in before_leaves
            .iter()
            .filter(|name| !after_leaves.contains(name))
        {
            variants.push(Variant {
                status: Status::FirstOnly,
                name: name.clone(),
            });
        }
        for name in after_leaves
            .iter()
            .filter(|name| !before_leaves.contains(name))
        {
            variants.push(Variant {
                status: Status::SecondOnly,
                name: name.clone(),
            });
        }
        if variants.is_empty() {
            continue;
        }
        nodes.push(PropertyNode {
            name: node_label(object_kind, tag, labels),
            change: Some(group_property(object_kind, tag, Status::Changed)),
            variants,
            children: Vec::new(),
            inline: None,
            body_text: None,
        });
    }
    // An object list (`BasedOn`) is grouped by the referenced object's kind.
    for tag in OBJECT_REFERENCE_TAGS {
        if !mentions_tag(changes, tag) {
            continue;
        }
        let mut groups = BTreeMap::<String, (Vec<String>, Vec<String>)>::new();
        for (element, second) in [(before, false), (after, true)] {
            let mut texts = property_children(element, tag);
            if texts.is_empty() {
                let single = property_text(element, tag);
                if !single.is_empty() {
                    texts = single.split('|').map(str::to_owned).collect();
                }
            }
            for text in texts {
                let Some((kind, name)) = text.split_once('.') else {
                    continue;
                };
                let (group, _) = content_group(kind, labels.kind_language());
                let entry = groups.entry(group.to_owned()).or_default();
                let leaf = reference_path(&text, labels);
                let _ = name;
                if second {
                    entry.1.push(leaf);
                } else {
                    entry.0.push(leaf);
                }
            }
        }
        if let Some(node) = grouped_references(
            object_kind,
            tag,
            node_label(object_kind, tag, labels),
            groups,
            labels,
        ) {
            nodes.push(node);
        }
    }
    nodes
}

fn properties_of(
    changes: &[Change],
    object_kind: &str,
    before: Option<&Element>,
    after: Option<&Element>,
    labels: &dyn Labels,
) -> Vec<PropertyNode> {
    let all_changes = changes;
    // `InternalInfo` names the generated identities of the configuration's
    // own objects, not configuration data: the platform never prints it.
    let changes = &changes
        .iter()
        .filter(|change| {
            change
                .path
                .first()
                .is_none_or(|segment| segment.name != "InternalInfo")
                && !(object_kind != "StyleItem"
                    && change
                        .path
                        .iter()
                        .any(|segment| segment.name == "ChoiceForm")
                    && !change
                        .path
                        .iter()
                        .any(|segment| segment.name == "StandardAttributes"))
                && !change.path.iter().any(|segment| {
                    let name = segment.name.as_str();
                    FORM_REFERENCE_TAGS.contains(&name)
                        || FIELD_REFERENCE_TAGS.contains(&name)
                        || FIELD_LIST_TAGS.contains(&name)
                        || OBJECT_REFERENCE_TAGS.contains(&name)
                        || kind_reference_tags(object_kind).contains(&name)
                })
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut nodes = Vec::new();
    let template_type = template_type_node(changes, object_kind, before, after, labels.language());
    let has_template_type = template_type.is_some();
    if let Some(node) = template_type {
        nodes.push(node);
    }
    let structured = type_node(changes, object_kind, before, after, labels);
    let has_type_group = structured.is_some();
    if let Some(node) = structured {
        nodes.push(node);
    }
    let lists = list_node(changes, object_kind, before, after, labels);
    let has_list_group = lists.is_some();
    if let Some(node) = lists {
        nodes.push(node);
    }
    if let Some(node) = choice_form_node(all_changes, object_kind, before, after, labels) {
        nodes.push(node);
    }
    nodes.extend(reference_nodes(
        all_changes,
        object_kind,
        before,
        after,
        labels,
    ));
    // A CommonAttribute's fill value follows its type: the platform prints it
    // even when the XML keeps it empty on both sides. A direct `FillValue`
    // change is already a property of its own.
    let fill_value_changed = changes.iter().any(|change| {
        change
            .path
            .iter()
            .any(|segment| segment.name == "FillValue")
            // An XML attribute (`@type`, `@nil`) is not a value change: the
            // platform prints the rendered fill value, which `fill_value_display`
            // derives from the type and nil-ness below.
            && !change
                .path
                .last()
                .is_some_and(|segment| segment.name.starts_with('@'))
    });
    if has_type_group && matches!(object_kind, "CommonAttribute" | "Field") && !fill_value_changed {
        let old = fill_value_display(before, first_type(before), labels.language());
        let new = fill_value_display(after, first_type(after), labels.language());
        if old != new {
            let name = labels.property(object_kind, "FillValue").to_owned();
            nodes.push(PropertyNode {
                name: name.clone(),
                change: Some(Property {
                    name,
                    owner: object_kind.to_owned(),
                    xml_name: "FillValueDisplay".to_owned(),
                    status: Status::Changed,
                    group_only: false,
                    localized: false,
                    first: Some(old),
                    second: Some(new),
                }),
                variants: Vec::new(),
                children: Vec::new(),
                inline: None,
                body_text: None,
            });
        }
    }
    // A configuration reference list is one grouped property, not one leaf
    // per reference item.
    let mut handled_references = Vec::new();
    if object_kind == "Configuration" {
        for tag in CONFIGURATION_REFERENCES {
            let mentions = changes
                .iter()
                .filter(|change| change.path.iter().any(|segment| segment.name == *tag))
                .collect::<Vec<_>>();
            if !mentions.is_empty() {
                // An `old == new` change is the mapping rule's identity-only
                // reference change: the name is the same, the target object is
                // not paired, so both sides print as their own reference.
                let identity_only = mentions.iter().any(|change| {
                    matches!(
                        &change.op,
                        ChangeOp::Modified { old, new } if old == new
                    )
                });
                nodes.push(reference_node(
                    object_kind,
                    tag,
                    before,
                    after,
                    labels,
                    identity_only,
                ));
                handled_references.push(*tag);
            }
        }
        let old = functionality_map(before);
        let new = functionality_map(after);
        if old != new {
            nodes.push(
                config_text_node(
                    object_kind,
                    "UsedMobileApplicationFunctionalities",
                    functionalities_text(&old, false, labels.language()),
                    functionalities_text(&new, true, labels.language()),
                    labels,
                )
                .expect("the functionality maps differ"),
            );
            handled_references.push("UsedMobileApplicationFunctionalities");
        }
        for tag in ["MobileApplicationURLs", "AllowedIncomingShareRequestTypes"] {
            let old = if tag == "MobileApplicationURLs" {
                mobile_urls_text(before, labels.language())
            } else {
                allowed_share_text(before, labels.language())
            };
            let new = if tag == "MobileApplicationURLs" {
                mobile_urls_text(after, labels.language())
            } else {
                allowed_share_text(after, labels.language())
            };
            if let Some(node) = config_text_node(object_kind, tag, old, new, labels) {
                nodes.push(node);
                handled_references.push(tag);
            }
        }
        if changes.iter().any(|change| {
            change
                .path
                .iter()
                .any(|segment| segment.name == "AdditionalFullTextSearchDictionaries")
        }) {
            let old = before.and_then(|element| {
                element.path(&["Properties", "AdditionalFullTextSearchDictionaries"])
            });
            let new = after.and_then(|element| {
                element.path(&["Properties", "AdditionalFullTextSearchDictionaries"])
            });
            nodes.push(configuration_content_node(
                "AdditionalFullTextSearchDictionaries",
                old,
                new,
                labels,
            ));
            handled_references.push("AdditionalFullTextSearchDictionaries");
        }
    }
    if let Some(node) = register_records_node(object_kind, before, after, labels) {
        nodes.push(node);
        handled_references.push("RegisterRecords");
    }
    let mut saw_unfilled = false;
    for change in changes {
        // A typed value changed its form (`xsi:nil` -> `xsi:type`): the
        // platform prints one property change, not one per XML attribute.
        if change
            .path
            .last()
            .is_some_and(|segment| segment.name.starts_with('@'))
            && change
                .path
                .iter()
                .any(|segment| segment.name == "UnfilledParentValue")
        {
            if saw_unfilled {
                continue;
            }
            saw_unfilled = true;
            let name = node_label(object_kind, "UnfilledParentValue", labels);
            nodes.push(PropertyNode {
                name: name.clone(),
                change: Some(Property {
                    name,
                    owner: object_kind.to_owned(),
                    xml_name: "UnfilledParentValue".to_owned(),
                    status: Status::Changed,
                    group_only: false,
                    localized: false,
                    first: None,
                    second: None,
                }),
                variants: Vec::new(),
                children: Vec::new(),
                inline: None,
                body_text: None,
            });
            continue;
        }
        // A common form's `FormType` is printed as the form's own body
        // (`Форма - Изменено`), not as a second property line.
        if matches!(object_kind, "CommonForm" | "Form")
            && change
                .path
                .last()
                .is_some_and(|segment| segment.name == "FormType")
        {
            continue;
        }
        // A nested metadata object is reported as an object of its own, not
        // as a property of its parent.
        if change
            .path
            .iter()
            .any(|segment| segment.name == "ChildObjects")
        {
            continue;
        }
        if change
            .path
            .iter()
            .any(|segment| handled_references.contains(&segment.name.as_str()))
        {
            continue;
        }
        // The platform's configuration model has no separate extension
        // compatibility/extension call fields: they are folded into the
        // platform-wide ones and never appear in `/CompareCfg`. The root
        // content and a single constant form are child objects/asymmetric
        // aliases there too.
        if object_kind == "Configuration"
            && change.path.iter().any(|segment| {
                matches!(
                    segment.name.as_str(),
                    "ConfigurationExtensionCompatibilityMode"
                        | "SynchronousExtensionAndAddInCallUseMode"
                        | "Content"
                        | "RequiredMobileApplicationPermissions"
                        | "DefaultConstantForm"
                )
            })
        {
            continue;
        }
        if has_list_group
            && change
                .path
                .iter()
                .any(|segment| segment.name == "Content" || segment.name == "XDTOPackages")
        {
            continue;
        }
        // A type description is one structured property (`- ***Тип`), not a
        // leaf per `v8:Type` and qualifier.
        if has_type_group
            && change
                .path
                .iter()
                .any(|segment| segment.name == "Type" || segment.name == "CommandParameterType")
        {
            continue;
        }
        // A template's type is a group of type presentations, not a value.
        if has_template_type
            && change
                .path
                .last()
                .is_some_and(|segment| segment.name == "TemplateType")
        {
            continue;
        }
        // An XML attribute (`@type`, `@nil`) is not a printed property: the
        // platform shows the element's value instead.
        if change
            .path
            .last()
            .is_some_and(|segment| segment.name.starts_with('@'))
        {
            continue;
        }
        // The accounting register's `PeriodAdjustment` appears in the packed
        // form once `PeriodAdjustmentLength` allows it, while the platform
        // prints only the empty `Стандартные реквизиты` group (added below for
        // that same length change), not the attribute itself.
        if object_kind == "AccountingRegister"
            && matches!(change.op, ChangeOp::Added | ChangeOp::Removed)
            && change.path.last().is_some_and(|segment| {
                segment.name == "StandardAttribute"
                    && segment.label.as_deref() == Some("PeriodAdjustment")
            })
        {
            continue;
        }
        // A property is named by the class that owns it: the object itself, or
        // the standard attribute, attribute, dimension, resource or tabular
        // section it lives in.
        let mut owner = match object_kind {
            "Attribute" | "Dimension" | "StandardAttribute" => "Attribute",
            other => other,
        }
        .to_owned();
        // A nested object's diff carries the class as its kind
        // (`Dimension`, `Attribute`, `Table`); an inline path names it by the
        // segment the change steps through.
        let mut class = NodeClass::from_tag(object_kind).unwrap_or(NodeClass::Object);
        let mut path = Vec::<(String, String)>::new();
        let mut inside_standard_tabular_section = false;
        for segment in &change.path {
            if segment.name.starts_with('@') {
                continue;
            }
            match segment.name.as_str() {
                "Properties" | "ChildObjects" | "Characteristics" => {}
                "StandardTabularSections" => {
                    let label = labels
                        .property(&owner, "StandardTabularSections")
                        .to_owned();
                    path.push(("StandardTabularSections".to_owned(), label));
                }
                "StandardTabularSection" => {
                    let name = segment.label.clone().unwrap_or_default();
                    let label = labels.standard_attribute(&owner, &name).to_owned();
                    path.push((name, label));
                    owner = format!("StandardAttribute:{object_kind}");
                    class = NodeClass::StandardAttribute;
                    inside_standard_tabular_section = true;
                }
                "StandardAttributes" => {
                    if !inside_standard_tabular_section {
                        let label = labels.property(&owner, "StandardAttributes").to_owned();
                        path.push(("StandardAttributes".to_owned(), label));
                    }
                    owner = format!("StandardAttribute:{object_kind}");
                    class = NodeClass::StandardAttribute;
                }
                "StandardAttribute" => {
                    let name = segment.label.clone().unwrap_or_default();
                    let specific = labels.standard_attribute(object_kind, &name);
                    let label = if specific != name {
                        specific
                    } else if inside_standard_tabular_section {
                        let section = labels.standard_attribute("StandardTabularSection", &name);
                        if section != name {
                            section
                        } else {
                            labels.standard_attribute("Attribute", &name)
                        }
                    } else {
                        labels.standard_attribute("Attribute", &name)
                    }
                    .to_owned();
                    if name == "Ref" {
                        owner = format!("StandardAttribute:{object_kind}:Ref");
                    } else if owner.starts_with("StandardAttribute:") {
                        owner = format!("{owner}:{name}");
                    }
                    class = NodeClass::StandardAttribute;
                    path.push((name, label));
                }
                name => {
                    // The property belongs to the class the path is already
                    // in; a tag that names a class too (`Predefined`, `Table`)
                    // is a property here and only changes the class for the
                    // node's children, not for its own label.
                    let label = labels.property_of(class, &owner, name).to_owned();
                    if let Some(next) = NodeClass::from_tag(name) {
                        class = next;
                    }
                    path.push((name.to_owned(), label));
                }
            }
        }
        while path.len() > 1 && is_list_element(&path.last().expect("non-empty").0) {
            path.pop();
        }
        let Some((tag, name)) = path.pop() else {
            continue;
        };
        let groups = path.into_iter().map(|(_, label)| label).collect::<Vec<_>>();
        let status = if matches!(tag.as_str(), "Characteristic" | "Characteristics") {
            Status::Changed
        } else {
            property_status(&change.op)
        };
        let localized = (is_localizable_tag(&tag)
            && change
                .path
                .iter()
                .any(|segment| segment.name == "item" || segment.name == "content"))
            || localized_value(after, &change.path).is_some()
            || localized_value(before, &change.path).is_some();
        let (first, second) = if !owner.starts_with("StandardAttribute")
            && matches!(
                tag.as_str(),
                "ChoiceParameters" | "ChoiceParameterLinks" | "LinkByType"
            ) {
            (
                Some(set_list_value(
                    before,
                    &change.path,
                    &tag,
                    object_kind,
                    labels,
                )),
                Some(set_list_value(
                    after,
                    &change.path,
                    &tag,
                    object_kind,
                    labels,
                )),
            )
        } else if tag == "Headers" {
            // A `Headers` value list prints the type of its first item
            // (`КлючИЗначение` for `v8:KeyAndValue`), an empty side as a
            // blank line.
            (
                Some(value_list_type(before, &tag).unwrap_or_default()),
                Some(value_list_type(after, &tag).unwrap_or_default()),
            )
        } else if tag == "UsePurposes" {
            (
                Some(use_purposes(before, object_kind, labels.language())),
                Some(use_purposes(after, object_kind, labels.language())),
            )
        } else if localized {
            (
                Some(localized_value(before, &change.path).unwrap_or_default()),
                Some(localized_value(after, &change.path).unwrap_or_default()),
            )
        } else {
            match &change.op {
                ChangeOp::Modified { old, new } => (Some(old.clone()), Some(new.clone())),
                ChangeOp::Added => (None, element_value(after, &change.path)),
                ChangeOp::Removed => (element_value(before, &change.path), None),
                ChangeOp::Reordered => (None, None),
            }
        };
        // A standard attribute that appears or disappears is a marker leaf
        // under `Стандартные реквизиты` (`- -->ВидДвижения`): the platform
        // prints no value pair for it.
        let standard_attributes = labels.property(object_kind, "StandardAttributes");
        let attribute_element = change.path.iter().any(|segment| {
            segment.name == "StandardAttribute" && segment.label.as_deref() == Some(tag.as_str())
        });
        if attribute_element
            && !matches!(change.op, ChangeOp::Modified { .. })
            && groups.iter().any(|group| group == standard_attributes)
            && first.as_deref().unwrap_or_default().is_empty()
            && second.as_deref().unwrap_or_default().is_empty()
        {
            insert_property(
                &mut nodes,
                &groups,
                Property {
                    name: name.clone(),
                    owner: owner.clone(),
                    xml_name: tag.clone(),
                    status,
                    group_only: true,
                    localized: false,
                    first: None,
                    second: None,
                },
            );
            continue;
        }
        let value_tag = tag.clone();
        let event_first = first.clone();
        let event_second = second.clone();
        let event_name = name.clone();
        let event_owner = owner.clone();
        let is_event = tag == "Event";
        insert_property(
            &mut nodes,
            &groups,
            Property {
                name,
                owner,
                xml_name: value_tag,
                status,
                group_only: matches!(tag.as_str(), "Characteristic" | "Characteristics"),
                localized,
                first,
                second,
            },
        );
        // The platform prints the raw machine event and its Russian
        // presentation as two lines with the same property name.
        if is_event
            && let (Some(old), Some(new)) = (event_first.as_deref(), event_second.as_deref())
            && let (Some(old), Some(new)) = (event_presentation(old), event_presentation(new))
        {
            insert_property(
                &mut nodes,
                &groups,
                Property {
                    name: event_name,
                    owner: event_owner,
                    xml_name: "EventPresentation".to_owned(),
                    status,
                    group_only: false,
                    localized: false,
                    first: Some(old.to_owned()),
                    second: Some(new.to_owned()),
                },
            );
        }
    }
    // A group and a direct change of the same property (a localized block
    // that the diff also reaches through its items) would print twice; the
    // platform prints the property once.
    let direct = nodes
        .iter()
        .filter(|node| node.change.is_some())
        .map(|node| node.name.clone())
        .collect::<HashSet<_>>();
    nodes.retain(|node| node.change.is_some() || !direct.contains(&node.name));
    if object_kind == "Configuration" {
        let tags = configuration_tags(after.or(before));
        nodes.sort_by_key(|node| configuration_position(node, &tags, labels));
    }
    nodes
}

/// The root property tags in the order the configuration's element lists
/// them, with the bodies the report prints as root properties inserted where
/// the platform prints them.
fn configuration_tags(element: Option<&Element>) -> Vec<String> {
    let mut tags = element
        .and_then(|element| element.child("Properties"))
        .map(|properties| {
            properties
                .children
                .iter()
                .map(|child| child.name.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    // The root bodies sit where the platform prints them among the
    // properties: the modules and the help after their property anchors, the
    // home page and the client interface after the incoming-share types, and
    // the standalone content before its restriction roles.
    insert_tag_after(
        &mut tags,
        "UpdateCatalogAddress",
        "ManagedApplicationModule",
    );
    insert_tag_after(&mut tags, "ManagedApplicationModule", "SessionModule");
    insert_tag_after(&mut tags, "SessionModule", "ExternalConnectionModule");
    insert_tag_after(&mut tags, "IncludeHelpInContents", "Help");
    insert_tag_before(
        &mut tags,
        "StandaloneConfigurationRestrictionRoles",
        "StandaloneConfigurationContent",
    );
    insert_tag_after(
        &mut tags,
        "AllowedIncomingShareRequestTypes",
        "HomePageWorkArea",
    );
    insert_tag_after(&mut tags, "HomePageWorkArea", "ClientApplicationInterface");
    tags
}

fn insert_tag_after(tags: &mut Vec<String>, anchor: &str, tag: &str) {
    if tags.iter().any(|existing| existing == tag) {
        return;
    }
    if let Some(position) = tags.iter().position(|existing| existing == anchor) {
        tags.insert(position + 1, tag.to_owned());
    } else {
        tags.push(tag.to_owned());
    }
}

fn insert_tag_before(tags: &mut Vec<String>, anchor: &str, tag: &str) {
    if tags.iter().any(|existing| existing == tag) {
        return;
    }
    if let Some(position) = tags.iter().position(|existing| existing == anchor) {
        tags.insert(position, tag.to_owned());
    } else {
        tags.push(tag.to_owned());
    }
}

/// The position of a root property in the configuration element's own order.
/// A group has no `xml_name` and is found by its printed name; the measured
/// order is the fallback for a property the element does not list.
fn configuration_position(node: &PropertyNode, tags: &[String], labels: &dyn Labels) -> usize {
    let xml_name = node
        .change
        .as_ref()
        .map(|change| change.xml_name.as_str())
        .unwrap_or("");
    if let Some(position) = tags
        .iter()
        .position(|tag| tag == xml_name || labels.property("Configuration", tag) == node.name)
    {
        return position;
    }
    tags.len()
        + CONFIGURATION_ORDER
            .iter()
            .position(|tag| labels.property("Configuration", tag) == node.name)
            .unwrap_or(CONFIGURATION_ORDER.len())
}

/// Puts the root properties back into the configuration element's order after
/// the body properties were attached: a body's place is defined by the tag
/// the report prints it under, not by when it was attached.
pub fn sort_configuration_properties(report: &mut Report, diff: &TreeDiff, labels: &dyn Labels) {
    let Some((root_kind, root_name)) = report.root.as_ref() else {
        return;
    };
    let configuration = diff
        .objects
        .iter()
        .find(|object| object.kind == "Configuration");
    let tags = configuration_tags(configuration.and_then(|object| {
        object
            .after_element
            .as_ref()
            .or(object.before_element.as_ref())
    }));
    let Some(node) = report
        .objects
        .iter_mut()
        .find(|node| node.kind == *root_kind && node.name == *root_name)
    else {
        return;
    };
    node.properties
        .sort_by_key(|property| configuration_position(property, &tags, labels));
}

/// Puts one object under its owner: the longest object name that is a strict
/// prefix of this one.
fn insert_object(
    roots: &mut Vec<ObjectNode>,
    node: ObjectNode,
    full: &str,
    index: &BTreeMap<String, Vec<usize>>,
) {
    let depth = pairs(full).len();
    for cut in (1..depth).rev() {
        let prefix = pairs(full)[..cut]
            .iter()
            .map(|(kind, name)| format!("{kind}.{name}"))
            .collect::<Vec<_>>()
            .join(".");
        if let Some(path) = index.get(&prefix) {
            let mut list = &mut *roots;
            for (level, position) in path.iter().enumerate() {
                let last = level + 1 == path.len();
                let target = &mut list[*position];
                if last {
                    target.children.push(node);
                    return;
                }
                list = &mut target.children;
            }
        }
    }
    roots.push(node);
}

fn find_path(
    roots: &[ObjectNode],
    wanted: &[(&str, &str)],
    labels: &dyn Labels,
) -> Option<Vec<usize>> {
    fn walk(
        nodes: &[ObjectNode],
        wanted: &[(&str, &str)],
        depth: usize,
        path: &mut Vec<usize>,
        labels: &dyn Labels,
    ) -> bool {
        for (position, node) in nodes.iter().enumerate() {
            path.push(position);
            let (kind, name) = wanted[depth];
            if node.name == name && node.kind == labels.kind(kind) {
                if depth + 1 == wanted.len() {
                    return true;
                }
                if walk(&node.children, wanted, depth + 1, path, labels) {
                    return true;
                }
            }
            path.pop();
        }
        false
    }
    let mut path = Vec::new();
    walk(roots, wanted, 0, &mut path, labels).then_some(path)
}

/// Attaches one rendered body property to the object whose canonical full
/// name is `full`. The object is already in the report (the caller adds a
/// body-only object to the diff first).
pub fn attach_body_property(
    report: &mut Report,
    full: &str,
    property: PropertyNode,
    first: bool,
) -> bool {
    fn find<'a>(nodes: &'a mut Vec<ObjectNode>, full: &str) -> Option<&'a mut ObjectNode> {
        for node in nodes {
            if node.full == full {
                return Some(node);
            }
            if let Some(found) = find(&mut node.children, full) {
                return Some(found);
            }
        }
        None
    }
    if let Some(node) = find(&mut report.objects, full) {
        if first {
            node.properties.insert(0, property);
        } else {
            node.properties.push(property);
        }
        true
    } else {
        false
    }
}

/// The configuration's own name from its root XML (`Configuration/Properties/Name`).
fn configuration_name(diff: &TreeDiff) -> Option<String> {
    let object = diff
        .objects
        .iter()
        .find(|object| object.kind == "Configuration")?;
    let element = object
        .before_element
        .as_ref()
        .or(object.after_element.as_ref())?;
    let name = element.path(&["Properties", "Name"])?;
    let name = name.text.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

pub fn build_report(diff: &TreeDiff, labels: &dyn Labels) -> Report {
    build_report_with_sides(diff, labels, true, &BTreeSet::new())
}

/// [`build_report`] for the report's side pairing: `main-file` prints the
/// values that only resolve against the main configuration.
pub fn build_report_with_sides(
    diff: &TreeDiff,
    labels: &dyn Labels,
    sides_main_file: bool,
    body_names: &BTreeSet<String>,
) -> Report {
    // The platform's report does not compare `UnfilledParentValue` in either
    // side pairing; the option stays for the callers that ask for `main-file`.
    let _ = sides_main_file;
    // An object whose only differences are evidenced defaults prints nothing,
    // and its ancestors do not become headers for a dropped leaf either.
    let mut dropped = HashSet::new();
    let mut kept_prefixes = HashSet::new();
    let mut by_depth = diff.objects.iter().collect::<Vec<_>>();
    by_depth.sort_by_key(|object| std::cmp::Reverse(object.name.matches('.').count()));
    for object in by_depth {
        let all_default = object.op == ObjectOp::Changed
            && !object.changes.is_empty()
            && object.changes.iter().all(|change| {
                is_evidenced_default(
                    change,
                    &object.kind,
                    object.before_element.as_ref(),
                    object.after_element.as_ref(),
                )
            });
        let droppable = object.placeholder
            || all_default
            || (object.expanded && object.op == ObjectOp::Changed && object.changes.is_empty());
        if droppable && !kept_prefixes.contains(&object.name) {
            dropped.insert(object.name.clone());
            continue;
        }
        let segments = object.name.split('.').collect::<Vec<_>>();
        let mut prefix = String::new();
        for index in 0..(segments.len() / 2).saturating_sub(1) {
            if index > 0 {
                prefix.push('.');
            }
            prefix.push_str(segments[index * 2]);
            prefix.push('.');
            prefix.push_str(segments[index * 2 + 1]);
            kept_prefixes.insert(prefix.clone());
        }
    }
    // The objects whose header carries nested object children: a service is
    // dropped only when no child of its own is printed under it.
    let mut parents_with_children = HashSet::new();
    for object in &diff.objects {
        let segments = object.name.split('.').collect::<Vec<_>>();
        let mut end = segments.len().saturating_sub(2);
        while end >= 2 {
            parents_with_children.insert(segments[..end].join("."));
            end -= 2;
        }
    }
    let mut entries = diff.objects.iter().collect::<Vec<&ObjectDiff>>();
    entries.sort_by_key(|object| pairs(&object.name).len());
    let mut roots = Vec::<ObjectNode>::new();
    let mut index = BTreeMap::<String, Vec<usize>>::new();
    for object in entries {
        if dropped.contains(&object.name) {
            continue;
        }
        let pairs = pairs(&object.name);
        let (kind, name, full) = if let Some((kind, name)) = pairs.last().copied() {
            (kind, name.to_owned(), object.name.clone())
        } else if object.kind == "Configuration" {
            // The root descriptor has no `Kind.Name` in its file name; the
            // platform prints `Конфигурация.<configuration name>`.
            let root =
                configuration_name(diff).unwrap_or_else(|| labels.kind("Configuration").to_owned());
            let full = format!("Configuration.{root}");
            ("Configuration", root, full)
        } else {
            continue;
        };
        let changes = object
            .changes
            .iter()
            .filter(|change| {
                !is_evidenced_default(
                    change,
                    &object.kind,
                    object.before_element.as_ref(),
                    object.after_element.as_ref(),
                )
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut properties = properties_of(
            &changes,
            &object.kind,
            object.before_element.as_ref(),
            object.after_element.as_ref(),
            labels,
        );
        let order_only = object.order_changed && object.changes.is_empty();
        if object.order_changed {
            properties.push(PropertyNode {
                name: String::new(),
                change: Some(Property {
                    name: String::new(),
                    owner: object.kind.clone(),
                    xml_name: String::new(),
                    status: Status::OrderChanged,
                    group_only: false,
                    localized: false,
                    first: None,
                    second: None,
                }),
                variants: Vec::new(),
                children: Vec::new(),
                inline: None,
                body_text: None,
            });
        }
        // A configuration root with no printed property is absent from the
        // platform's report: the root header appears only with a body.
        if object.kind == "Configuration" && properties.is_empty() {
            continue;
        }
        // The platform prints an object only when it has a printed change:
        // dropping the invisible children of a service can empty it. An
        // object the body pass added has no changes at all and keeps its
        // header until the body property is attached.
        if matches!(object.kind.as_str(), "WebService" | "HTTPService")
            && object.op == ObjectOp::Changed
            && properties.is_empty()
            && !object.order_changed
            && !parents_with_children.contains(&object.name)
            // A body the platform prints keeps the header (the service's
            // module changed even when its first added child is invisible).
            && !body_names.contains(&object.name)
        {
            continue;
        }
        let node = ObjectNode {
            kind: labels.kind(kind).to_owned(),
            name: name.to_owned(),
            status: if order_only {
                Status::Equal
            } else {
                status_of(object.op)
            },
            full: full.clone(),
            properties,
            children: Vec::new(),
        };
        insert_object(&mut roots, node, &full, &index);
        let wanted = [("Configuration", labels.kind("Configuration"))];
        let wanted = if pairs.is_empty() {
            &wanted[..]
        } else {
            &pairs[..]
        };
        if let Some(path) = find_path(&roots, wanted, labels) {
            index.insert(object.name.clone(), path);
        }
    }
    roots.sort_by_key(|node| {
        if node.kind == labels.kind("Configuration") {
            return 0;
        }
        1 + ROOT_KIND_ORDER
            .iter()
            .position(|kind| labels.kind(kind) == node.kind)
            .unwrap_or(usize::MAX - 1)
    });
    let root_kind = labels.kind("Configuration").to_owned();
    let root_name = configuration_name(diff).unwrap_or_else(|| root_kind.clone());
    Report {
        objects: roots,
        root: Some((root_kind, root_name)),
        unreadable: diff.unreadable.clone(),
        bodies: Vec::new(),
        nested: true,
        root_header: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ibcmd_apply_check::apply_check::Seg;

    fn seg(name: &str) -> Seg {
        Seg {
            name: name.to_owned(),
            label: None,
        }
    }

    fn object(name: &str, changes: Vec<Change>) -> ObjectDiff {
        ObjectDiff {
            kind: "Catalog".to_owned(),
            name: name.to_owned(),
            id: name.to_owned(),
            file_name: name.to_owned(),
            op: ObjectOp::Changed,
            changes,
            before_element: None,
            after_element: None,
            order_changed: false,
            placeholder: false,
            expanded: false,
        }
    }

    #[test]
    fn a_standard_attribute_property_becomes_a_group_path() {
        let diff = TreeDiff {
            objects: vec![object(
                "Catalog.X",
                vec![Change {
                    path: vec![seg("StandardAttributes"), seg("Parent"), seg("ChoiceForm")],
                    op: ChangeOp::Modified {
                        old: "CommonForm.A".to_owned(),
                        new: "CommonForm.B".to_owned(),
                    },
                }],
            )],
            unreadable: Vec::new(),
        };
        let report = build_report(&diff, &crate::labels::Russian);
        let node = &report.objects[0];
        assert_eq!(node.kind, "Справочник");
        assert_eq!(node.properties[0].name, "Стандартные реквизиты");
        assert_eq!(node.properties[0].children[0].name, "Родитель");
        assert_eq!(
            node.properties[0].children[0].children[0].name,
            "ФормаВыбора"
        );
    }

    #[test]
    fn a_plain_property_stays_at_the_object_level() {
        let diff = TreeDiff {
            objects: vec![object(
                "Catalog.X",
                vec![Change {
                    path: vec![seg("Properties"), seg("Comment")],
                    op: ChangeOp::Modified {
                        old: String::new(),
                        new: "changed".to_owned(),
                    },
                }],
            )],
            unreadable: Vec::new(),
        };
        let report = build_report(&diff, &crate::labels::Russian);
        assert_eq!(report.objects[0].properties[0].name, "Комментарий");
    }

    fn names(nodes: &[PropertyNode]) -> Vec<String> {
        let mut out = Vec::new();
        for node in nodes {
            out.push(node.name.clone());
            out.extend(names(&node.children));
        }
        out
    }

    fn element(name: &str, text: &str, children: Vec<Element>) -> Element {
        Element {
            name: name.to_owned(),
            text: text.to_owned(),
            children,
            ..Default::default()
        }
    }

    fn nested(kind: &str, name: &str, path: Vec<Seg>, old: &str, new: &str) -> ObjectDiff {
        let tag = path.last().expect("a property path").name.clone();
        ObjectDiff {
            kind: kind.to_owned(),
            name: name.to_owned(),
            id: name.to_owned(),
            file_name: name.to_owned(),
            op: ObjectOp::Changed,
            changes: vec![Change {
                path,
                op: ChangeOp::Modified {
                    old: old.to_owned(),
                    new: new.to_owned(),
                },
            }],
            before_element: Some(element(
                kind,
                "",
                vec![element(
                    "Properties",
                    "",
                    vec![element(&tag, old, Vec::new())],
                )],
            )),
            after_element: Some(element(
                kind,
                "",
                vec![element(
                    "Properties",
                    "",
                    vec![element(&tag, new, Vec::new())],
                )],
            )),
            order_changed: false,
            placeholder: false,
            expanded: false,
        }
    }

    #[test]
    fn a_websocket_client_predefined_property_is_english() {
        let object = nested(
            "WebSocketClient",
            "WebSocketClient.X",
            vec![seg("Properties"), seg("Predefined")],
            "true",
            "false",
        );
        let diff = TreeDiff {
            objects: vec![object],
            unreadable: Vec::new(),
        };
        let report = build_report(&diff, &crate::labels::English);
        let flat = names(&report.objects[0].properties);
        assert_eq!(flat, vec!["Predefined"]);
    }

    #[test]
    fn a_dimension_property_is_named_by_its_class() {
        let diff = TreeDiff {
            objects: vec![nested(
                "Dimension",
                "AccumulationRegister.X.Dimension.Измерение1",
                vec![seg("Properties"), seg("Balance")],
                "false",
                "true",
            )],
            unreadable: Vec::new(),
        };
        let report = build_report(&diff, &crate::labels::English);
        assert_eq!(report.objects[0].name, "Измерение1");
        let flat = names(&report.objects[0].properties);
        assert_eq!(flat, vec!["Balance"]);
    }

    #[test]
    fn an_addressing_attribute_property_uses_the_attribute_names() {
        let diff = TreeDiff {
            objects: vec![nested(
                "AddressingAttribute",
                "Task.X.AddressingAttribute.РеквизитАдресации1",
                vec![seg("Properties"), seg("ChoiceParameterLinks")],
                "<xr:ChoiceParameterLinks/>",
                "<xr:ChoiceParameterLinks>Filter</xr:ChoiceParameterLinks>",
            )],
            unreadable: Vec::new(),
        };
        let report = build_report(&diff, &crate::labels::English);
        let flat = names(&report.objects[0].properties);
        assert_eq!(flat, vec!["Filter by reference"]);
    }
}
