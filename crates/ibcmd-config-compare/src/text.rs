//! The platform's `/CompareCfg` text form. Every human-readable string comes
//! from [`Texts`]; only the structural markers and the layout are code.

use std::fmt::Write;

use crate::report::{Inline, ObjectNode, PropertyNode, Report, Status};
use crate::values::{self, Form, Language};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportType {
    Brief,
    Full,
}

/// The report's sentences and side names. Another language — or another pair
/// of configuration types — is another value.
#[derive(Clone, Copy)]
pub struct Texts {
    /// The vocabulary language of property names and enum presentations.
    pub language: Language,
    /// The platform release the report's compatibility wording follows,
    /// packed as the rows store it (`80327`, `80501`): a compatibility
    /// equal to it prints as `Не используется` / `None`.
    pub platform_compatibility: Option<u32>,
    pub configuration: &'static str,
    pub object_changed: &'static str,
    pub order_changed: &'static str,
    pub values_differ: &'static str,
    pub set_values_differ: &'static str,
    pub values_prefix: &'static str,
    pub changed: &'static str,
    pub value: &'static str,
    pub yes: &'static str,
    pub no: &'static str,
    /// `Объект присутствует только ` before the side's name in the legend.
    pub only_first_prefix: &'static str,
    pub only_second_prefix: &'static str,
    /// The side's name in a value block (`Первая конфигурация`).
    pub first_side: &'static str,
    pub second_side: &'static str,
    /// The side's name in the legend (`в первой конфигурации`).
    pub first_side_legend: &'static str,
    pub second_side_legend: &'static str,
    /// The body role names (`ObjectModule`, `Help`, ...).
    pub object_module: &'static str,
    pub manager_module: &'static str,
    pub record_set_module: &'static str,
    pub value_manager_module: &'static str,
    pub command_module: &'static str,
    pub ordinary_application_module: &'static str,
    pub managed_application_module: &'static str,
    pub external_connection_module: &'static str,
    pub session_module: &'static str,
    pub module: &'static str,
    /// A scheduled job's schedule body.
    pub schedule: &'static str,
    /// The configuration's logo body.
    pub logo: &'static str,
    /// The `Form` kind, used by `Brief` where a form's body is named after
    /// the form rather than its module role.
    pub form: &'static str,
    pub additional_indexes: &'static str,
    pub picture: &'static str,
    pub help_topic: &'static str,
    pub template: &'static str,
    pub style: &'static str,
    pub rights: &'static str,
    pub interface: &'static str,
    pub client_application_interface: &'static str,
    pub home_page_work_area: &'static str,
    pub home_page_template: &'static str,
    pub home_page_column: &'static str,
    pub interface_top: &'static str,
    pub interface_left: &'static str,
    pub standard_panel: &'static str,
    pub standalone_configuration_content: &'static str,
    /// The structured spreadsheet and graphical-schema property names.
    pub table: &'static str,
    pub row_formats: &'static str,
    pub row_format_default: &'static str,
    pub column: &'static str,
    pub width: &'static str,
    pub graphical_schema_field: &'static str,
    pub properties: &'static str,
    pub use_grid: &'static str,
    pub business_process_flowchart_points: &'static str,
    pub package: &'static str,
    pub ws_definition: &'static str,
    pub command_interface: &'static str,
    pub commands_visibility: &'static str,
    pub aggregates: &'static str,
    pub aggregate_elements: &'static str,
    pub elements_differ: &'static str,
    pub by_default: &'static str,
    pub command: &'static str,
}

impl Texts {
    /// The name of a body role the report prints.
    pub fn role_label(&self, role: &str) -> Option<&'static str> {
        Some(match role {
            "ObjectModule" => self.object_module,
            "ManagerModule" => self.manager_module,
            "RecordSetModule" => self.record_set_module,
            "ValueManagerModule" => self.value_manager_module,
            "CommandModule" => self.command_module,
            "OrdinaryApplicationModule" => self.ordinary_application_module,
            "ManagedApplicationModule" => self.managed_application_module,
            "ExternalConnectionModule" => self.external_connection_module,
            "SessionModule" => self.session_module,
            "Module" => self.module,
            "Schedule" => self.schedule,
            "Logo" => self.logo,
            "AdditionalIndexes" => self.additional_indexes,
            "Picture" => self.picture,
            "Help" => self.help_topic,
            "Template" => self.template,
            "Style" => self.style,
            "Rights" => self.rights,
            "Interface" => self.interface,
            "ClientApplicationInterface" => self.client_application_interface,
            "HomePageWorkArea" => self.home_page_work_area,
            "StandaloneConfigurationContent" => self.standalone_configuration_content,
            "FormLayout" => self.form,
            "Package" => self.package,
            "WSDefinition" => self.ws_definition,
            _ => return None,
        })
    }
}

pub static RUSSIAN_TEXTS: Texts = Texts {
    platform_compatibility: None,
    configuration: "Конфигурация",
    language: Language::Russian,
    object_changed: "Объект изменен",
    order_changed: "Порядок объекта изменен",
    values_differ: "Различаются значения",
    set_values_differ: "Различается набор значений",
    values_prefix: "Значения",
    changed: "Изменено",
    value: "Значение",
    yes: "Истина",
    no: "Ложь",
    only_first_prefix: "Объект присутствует только ",
    only_second_prefix: "Объект присутствует только ",
    first_side: "Первая конфигурация",
    second_side: "Вторая конфигурация",
    first_side_legend: "в первой конфигурации",
    second_side_legend: "во второй конфигурации",
    object_module: "Модуль объекта",
    manager_module: "Модуль менеджера",
    record_set_module: "Модуль набора записей",
    value_manager_module: "Модуль менеджера значения",
    command_module: "Модуль команды",
    ordinary_application_module: "Модуль обычного приложения",
    managed_application_module: "Модуль приложения",
    external_connection_module: "Модуль внешнего соединения",
    session_module: "Модуль сеанса",
    module: "Модуль",
    schedule: "Расписание",
    logo: "Логотип",
    form: "Форма",
    additional_indexes: "Дополнительные индексы",
    picture: "Картинка",
    help_topic: "Справочная информация",
    template: "Макет",
    style: "Стиль",
    rights: "Права",
    interface: "Интерфейс",
    client_application_interface: "Интерфейс клиентского приложения",
    home_page_work_area: "Рабочая область начальной страницы",
    home_page_template: "Шаблон начальной страницы",
    home_page_column: "Колонка",
    interface_top: "Верх",
    interface_left: "Лево",
    standard_panel: "Стандартная панель",
    standalone_configuration_content: "Состав автономной конфигурации",
    table: "Таблица",
    row_formats: "Форматы строк",
    row_format_default: "Формат строк (Основной)",
    column: "Колонка",
    width: "Ширина",
    graphical_schema_field: "Поле графической схемы",
    properties: "Свойства",
    use_grid: "Использовать сетку",
    business_process_flowchart_points: "Точки карты маршрута бизнес-процесса",
    package: "Пакет",
    ws_definition: "WS-ссылка",
    command_interface: "Командный интерфейс",
    commands_visibility: "Видимость команд",
    aggregates: "Агрегаты",
    aggregate_elements: "Агрегаты регистра накопления",
    elements_differ: "Элементы различаются",
    by_default: "По умолчанию",
    command: "Команда",
};

/// The platform's names when the main configuration is compared with a file.
pub static MAIN_VS_FILE_TEXTS: Texts = Texts {
    platform_compatibility: None,
    configuration: "Конфигурация",
    language: Language::Russian,
    object_changed: "Объект изменен",
    order_changed: "Порядок объекта изменен",
    values_differ: "Различаются значения",
    set_values_differ: "Различается набор значений",
    values_prefix: "Значения",
    changed: "Изменено",
    value: "Значение",
    yes: "Истина",
    no: "Ложь",
    only_first_prefix: "Объект присутствует только ",
    only_second_prefix: "Объект присутствует только ",
    first_side: "Основная конфигурация",
    second_side: "Файл",
    first_side_legend: "в основной конфигурации",
    second_side_legend: "в файле",
    object_module: "Модуль объекта",
    manager_module: "Модуль менеджера",
    record_set_module: "Модуль набора записей",
    value_manager_module: "Модуль менеджера значения",
    command_module: "Модуль команды",
    ordinary_application_module: "Модуль обычного приложения",
    managed_application_module: "Модуль приложения",
    external_connection_module: "Модуль внешнего соединения",
    session_module: "Модуль сеанса",
    module: "Модуль",
    schedule: "Расписание",
    logo: "Логотип",
    form: "Форма",
    additional_indexes: "Дополнительные индексы",
    picture: "Картинка",
    help_topic: "Справочная информация",
    template: "Макет",
    style: "Стиль",
    rights: "Права",
    interface: "Интерфейс",
    client_application_interface: "Интерфейс клиентского приложения",
    home_page_work_area: "Рабочая область начальной страницы",
    home_page_template: "Шаблон начальной страницы",
    home_page_column: "Колонка",
    interface_top: "Верх",
    interface_left: "Лево",
    standard_panel: "Стандартная панель",
    standalone_configuration_content: "Состав автономной конфигурации",
    table: "Таблица",
    row_formats: "Форматы строк",
    row_format_default: "Формат строк (Основной)",
    column: "Колонка",
    width: "Ширина",
    graphical_schema_field: "Поле графической схемы",
    properties: "Свойства",
    use_grid: "Использовать сетку",
    business_process_flowchart_points: "Точки карты маршрута бизнес-процесса",
    package: "Пакет",
    ws_definition: "WS-ссылка",
    command_interface: "Командный интерфейс",
    commands_visibility: "Видимость команд",
    aggregates: "Агрегаты",
    aggregate_elements: "Агрегаты регистра накопления",
    elements_differ: "Элементы различаются",
    by_default: "По умолчанию",
    command: "Команда",
};

/// The platform's English texts when two configurations are compared.
pub static ENGLISH_TEXTS: Texts = Texts {
    platform_compatibility: None,
    configuration: "Configuration",
    language: Language::English,
    object_changed: "Object changed",
    order_changed: "Object order changed",
    values_differ: "Values differ",
    set_values_differ: "Values set differs",
    values_prefix: "Values",
    changed: "Changed",
    value: "Value",
    yes: "True",
    no: "False",
    only_first_prefix: "Object available only ",
    only_second_prefix: "Object available only ",
    first_side: "First configuration",
    second_side: "Second configuration",
    first_side_legend: "in the first configuration",
    second_side_legend: "in the second configuration",
    object_module: "Object module",
    manager_module: "Manager module",
    record_set_module: "Record set module",
    value_manager_module: "Value manager module",
    command_module: "Command module",
    ordinary_application_module: "Ordinary application module",
    managed_application_module: "Application module",
    external_connection_module: "External connection module",
    session_module: "Session module",
    module: "Module",
    schedule: "Schedule",
    logo: "Logo",
    form: "Form",
    additional_indexes: "Additional indexes",
    picture: "Picture",
    help_topic: "Help topic",
    template: "Template",
    style: "Style",
    rights: "Rights",
    interface: "Interface",
    client_application_interface: "Client application interface",
    home_page_work_area: "Home page work area",
    home_page_template: "Home page template",
    home_page_column: "Column",
    interface_top: "Top",
    interface_left: "Left",
    standard_panel: "Standard panel",
    standalone_configuration_content: "Standalone configuration content",
    table: "Table",
    row_formats: "Row formats",
    row_format_default: "Row format (Default)",
    column: "Column",
    width: "Width",
    graphical_schema_field: "Graphical schema field",
    properties: "Properties",
    use_grid: "Use grid",
    business_process_flowchart_points: "Business process flowchart points",
    package: "Package",
    ws_definition: "WS reference",
    command_interface: "Command interface",
    commands_visibility: "Command visibility",
    aggregates: "Aggregates",
    aggregate_elements: "Accumulation register aggregates",
    elements_differ: "Elements differ",
    by_default: "By default",
    command: "Command",
};

/// The platform's English names when the main configuration is compared with
/// a file.
pub static ENGLISH_MAIN_VS_FILE_TEXTS: Texts = Texts {
    platform_compatibility: None,
    configuration: "Configuration",
    language: Language::English,
    object_changed: "Object changed",
    order_changed: "Object order changed",
    values_differ: "Values differ",
    set_values_differ: "Values set differs",
    values_prefix: "Values",
    changed: "Changed",
    value: "Value",
    yes: "True",
    no: "False",
    only_first_prefix: "Object available only ",
    only_second_prefix: "Object available only ",
    first_side: "Main configuration",
    second_side: "File",
    first_side_legend: "in the main configuration",
    second_side_legend: "in the file",
    object_module: "Object module",
    manager_module: "Manager module",
    record_set_module: "Record set module",
    value_manager_module: "Value manager module",
    command_module: "Command module",
    ordinary_application_module: "Ordinary application module",
    managed_application_module: "Application module",
    external_connection_module: "External connection module",
    session_module: "Session module",
    module: "Module",
    schedule: "Schedule",
    logo: "Logo",
    form: "Form",
    additional_indexes: "Additional indexes",
    picture: "Picture",
    help_topic: "Help topic",
    template: "Template",
    style: "Style",
    rights: "Rights",
    interface: "Interface",
    client_application_interface: "Client application interface",
    home_page_work_area: "Home page work area",
    home_page_template: "Home page template",
    home_page_column: "Column",
    interface_top: "Top",
    interface_left: "Left",
    standard_panel: "Standard panel",
    standalone_configuration_content: "Standalone configuration content",
    table: "Table",
    row_formats: "Row formats",
    row_format_default: "Row format (Default)",
    column: "Column",
    width: "Width",
    graphical_schema_field: "Graphical schema field",
    properties: "Properties",
    use_grid: "Use grid",
    business_process_flowchart_points: "Business process flowchart points",
    package: "Package",
    ws_definition: "WS reference",
    command_interface: "Command interface",
    commands_visibility: "Command visibility",
    aggregates: "Aggregates",
    aggregate_elements: "Accumulation register aggregates",
    elements_differ: "Elements differ",
    by_default: "By default",
    command: "Command",
};

fn legend(texts: &Texts) -> String {
    format!(
        "\n\t{}- {}\n\t{}- {}{}\n\t{}- {}{}\n\t{}- {}\n",
        Status::Changed.marker(),
        texts.object_changed,
        Status::FirstOnly.marker(),
        texts.only_first_prefix,
        texts.first_side_legend,
        Status::SecondOnly.marker(),
        texts.only_second_prefix,
        texts.second_side_legend,
        Status::OrderChanged.marker(),
        texts.order_changed,
    )
}

fn value_line(
    value: Option<&str>,
    owner: &str,
    property: &str,
    localized: bool,
    texts: &Texts,
) -> String {
    // A standard attribute's own properties use the attribute value forms.
    let standard_attribute = owner.starts_with("StandardAttribute");
    let standard_bare = standard_attribute;
    // A `Headers` value list with no item prints a blank line, not a
    // presentation: measured on the WebSocketClient pair.
    if property == "Headers" && !standard_attribute && value.unwrap_or("").is_empty() {
        return String::new();
    }
    // A property that exists on one side only is rendered by the same form
    // rule as an empty value: a string is `""`, a reference is
    // `Пустое значение`, a list is blank.
    if localized && value.unwrap_or("").is_empty() {
        let blank =
            standard_bare && (property == "Format" || matches!(property, "EditFormat" | "ToolTip"));
        return if blank {
            String::new()
        } else {
            format!("{}: ", texts.value)
        };
    }
    let found = values::render_for_platform(
        value.unwrap_or(""),
        owner,
        property,
        texts.language,
        texts.platform_compatibility,
    );
    match found.form {
        Form::Bare => {
            if !standard_attribute
                && matches!(property, "Mask" | "MinValue" | "MaxValue" | "FillValue")
                && !found.text.is_empty()
            {
                format!("{}: {}", texts.value, found.text)
            } else {
                found.text
            }
        }
        Form::Localized => {
            if standard_bare {
                found.text
            } else if !found.text.is_empty() {
                format!("{}: {}", texts.value, found.text)
            } else {
                found.text
            }
        }
        Form::LocalizedPrefixed => {
            if standard_bare {
                found.text
            } else {
                format!("{}: {}", texts.value, found.text)
            }
        }
        Form::Prefixed => {
            if standard_bare {
                found.text
            } else {
                format!("{}: {}", texts.value, found.text)
            }
        }
        Form::ShortcutSet => format!("{}:{}", texts.values_prefix, found.text),
        Form::SetValues => {
            if found.text.is_empty() {
                format!("{}:", texts.values_prefix)
            } else {
                format!("{}: {}", texts.values_prefix, found.text)
            }
        }
        Form::Quoted => {
            if standard_bare {
                format!("\"{}\"", found.text)
            } else {
                format!("{}: \"{}\"", texts.value, found.text)
            }
        }
        Form::Empty => format!("{}: ", texts.value),
        Form::Nothing => String::new(),
        Form::Boolean(flag) => {
            let word = if flag { texts.yes } else { texts.no };
            if standard_bare {
                word.to_owned()
            } else {
                format!("{}: {word}", texts.value)
            }
        }
    }
}

fn has_changes(node: &PropertyNode) -> bool {
    node.change.is_some() || node.children.iter().any(has_changes)
}

fn render_property(
    out: &mut String,
    node: &PropertyNode,
    depth: usize,
    texts: &Texts,
    report_type: ReportType,
) {
    // The platform's `Full` report does not print the external data source's
    // unfilled-parent value; its `Brief` report names it as a changed
    // property. A raw event and its presentation are one line in `Brief`.
    if let Some(change) = &node.change {
        let hidden = (matches!(report_type, ReportType::Full)
            && crate::report::SKIPPED_EXTERNAL_TAGS.contains(&change.xml_name.as_str()))
            || (matches!(report_type, ReportType::Brief) && change.xml_name == "EventPresentation");
        if hidden {
            return;
        }
    }
    // An unnamed group is a container: its children print in its place (the
    // rights body's top groups sit directly under the role).
    if node.name.is_empty() && !node.children.is_empty() {
        for child in &node.children {
            render_property(out, child, depth, texts, report_type);
        }
        return;
    }
    let tabs = "\t".repeat(depth);
    if let Some(inline) = &node.inline {
        match inline {
            Inline::Values => {
                let _ = writeln!(out, "{tabs}{} {}", node.name, texts.values_differ);
            }
            Inline::ValuesNested => {
                let _ = writeln!(out, "{tabs}- {}", node.name);
                let _ = writeln!(out, "{tabs}\t{}", texts.values_differ);
            }
            Inline::Presence(status) => {
                let (prefix, legend) = match status {
                    Status::FirstOnly => (texts.only_first_prefix, texts.first_side_legend),
                    Status::SecondOnly => (texts.only_second_prefix, texts.second_side_legend),
                    _ => (texts.only_first_prefix, texts.first_side_legend),
                };
                let _ = writeln!(out, "{tabs}- {} {prefix}{legend}", node.name);
            }
            Inline::Marker(status) => {
                let _ = writeln!(out, "{tabs}{}{}", status.marker(), node.name);
            }
            Inline::Raw(text) => {
                let _ = writeln!(out, "{tabs}{text}");
            }
        }
        return;
    }
    if let Some(body) = &node.body_text {
        if body.silent {
            return;
        }
        if body.verbatim {
            let _ = writeln!(out, "{tabs}- {}", node.name);
            for line in &body.lines {
                let _ = writeln!(out, "{line}");
            }
            return;
        }
        if let Some(marker) = body.marker {
            let _ = writeln!(out, "{tabs}- {}{}", marker.marker(), node.name);
        } else if matches!(report_type, ReportType::Brief) || body.always_brief {
            let _ = writeln!(out, "{tabs}- {} - {}", node.name, texts.changed);
        } else {
            let _ = writeln!(out, "{tabs}- {} - {}", node.name, texts.values_differ);
            for line in &body.lines {
                let _ = writeln!(out, "{tabs}\t{line}");
            }
        }
        return;
    }
    let Some(change) = &node.change else {
        if matches!(report_type, ReportType::Brief) && has_changes(node) {
            let _ = writeln!(out, "{tabs}- {} - {}", node.name, texts.changed);
            return;
        }
        let _ = writeln!(out, "{tabs}- {}", node.name);
        for child in &node.children {
            render_property(out, child, depth + 1, texts, report_type);
        }
        return;
    };
    if matches!(change.xml_name.as_str(), "Form" | "FormType") {
        let _ = writeln!(out, "{tabs}- {} - {}", node.name, texts.changed);
        return;
    }
    if change.group_only {
        if matches!(report_type, ReportType::Brief) {
            let _ = writeln!(out, "{tabs}- {} - {}", node.name, texts.changed);
            return;
        }
        let _ = writeln!(out, "{tabs}- {}{}", change.status.marker(), node.name);
        for variant in &node.variants {
            // The template-type group lists the presentations bare; every
            // other group (`Тип`, `Характеристики`) keeps the list dash.
            let dash = if change.xml_name == "TemplateType" {
                ""
            } else {
                "- "
            };
            let _ = writeln!(
                out,
                "{tabs}\t{dash}{}{}",
                variant.status.marker(),
                variant.name
            );
        }
        for child in &node.children {
            render_property(out, child, depth + 1, texts, report_type);
        }
        return;
    }
    match change.status {
        Status::OrderChanged => {
            let _ = writeln!(
                out,
                "{tabs}{}{}",
                Status::OrderChanged.marker(),
                texts.order_changed
            );
        }
        _ => match report_type {
            ReportType::Brief => {
                let _ = writeln!(out, "{tabs}- {} - {}", node.name, texts.changed);
            }
            ReportType::Full => {
                let is_set = !change.owner.starts_with("StandardAttribute")
                    && matches!(
                        change.xml_name.as_str(),
                        "Shortcut"
                            | "Group"
                            | "ChoiceParameters"
                            | "ChoiceParameterLinks"
                            | "LinkByType"
                    )
                    || (matches!(change.owner.as_str(), "Constant" | "CommonAttribute")
                        && change.xml_name == "ChoiceParameters");
                let differs = if is_set {
                    texts.set_values_differ
                } else {
                    texts.values_differ
                };
                let _ = writeln!(out, "{tabs}- {} - {}", node.name, differs);
                let first = change.first.as_deref();
                let second = change.second.as_deref();
                let _ = writeln!(out, "{tabs}\t{}", texts.first_side);
                let first_text = value_line(
                    first,
                    &change.owner,
                    &change.xml_name,
                    change.localized,
                    texts,
                );
                let _ = writeln!(
                    out,
                    "{tabs}\t\t{}",
                    first_text.replace('\n', &format!("\n{tabs}\t\t"))
                );
                let _ = writeln!(out, "{tabs}\t{}", texts.second_side);
                let second_text = value_line(
                    second,
                    &change.owner,
                    &change.xml_name,
                    change.localized,
                    texts,
                );
                let _ = writeln!(
                    out,
                    "{tabs}\t\t{}",
                    second_text.replace('\n', &format!("\n{tabs}\t\t"))
                );
            }
        },
    }
}

fn render_object(
    out: &mut String,
    node: &ObjectNode,
    depth: usize,
    prefix: &str,
    texts: &Texts,
    report_type: ReportType,
) {
    let display = format!("{prefix}{}.{}", node.kind, node.name);
    let tabs = "\t".repeat(depth);
    let _ = writeln!(out, "{tabs}- {}{display}", node.status.marker());
    for property in &node.properties {
        render_property(out, property, depth + 1, texts, report_type);
    }
    let child_prefix = format!("{display}.");
    for child in &node.children {
        render_object(out, child, depth + 1, &child_prefix, texts, report_type);
    }
}

pub fn render_text(report: &Report, report_type: ReportType, texts: &Texts) -> String {
    let mut out = String::new();
    out.push_str(&legend(texts));
    if report.objects.is_empty() {
        return out;
    }
    out.push('\n');
    // The root's kind and name are configuration data, not report text: an
    // English report still names a Russian configuration `Конфигурация`.
    let (root_kind, root_name) = report
        .root
        .as_ref()
        .map(|(kind, name)| (kind.as_str(), name.as_str()))
        .unwrap_or((texts.configuration, texts.configuration));
    // The configuration header is marked changed only when something in the
    // configuration changed; a reorder alone leaves it unmarked.
    let root_changed = report.objects.iter().any(|object| {
        matches!(
            object.status,
            Status::Changed | Status::FirstOnly | Status::SecondOnly
        )
    });
    let root_marker = if root_changed {
        Status::Changed.marker()
    } else {
        ""
    };
    // An object list that leaves the configuration out prints the listed
    // objects at the top level, with no configuration header above them.
    if report.root_header {
        let _ = writeln!(out, "\t- {}{}.{}", root_marker, root_kind, root_name);
    }
    // The platform nests every object under the configuration header, except
    // when the run names an object list: then the listed objects are top
    // level. The report type does not change this.
    let object_depth = if report.nested { 2 } else { 1 };
    for object in &report.objects {
        // The configuration root is the header above: its own properties are
        // printed right under it, never as a second `Конфигурация.Конфигурация`.
        if report.root_header && object.kind == root_kind && object.name == root_name {
            for property in &object.properties {
                render_property(&mut out, property, 2, texts, report_type);
            }
            for child in &object.children {
                render_object(&mut out, child, 2, "", texts, report_type);
            }
            continue;
        }
        render_object(&mut out, object, object_depth, "", texts, report_type);
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::report::{ObjectNode, Property, PropertyNode, Report, Status};

    use super::*;

    fn comment(status: Status) -> Report {
        Report {
            objects: vec![ObjectNode {
                kind: "ОбщийМакет".to_owned(),
                name: "Pictures".to_owned(),
                status: Status::Changed,
                full: "CommonTemplate.Pictures".to_owned(),
                properties: vec![PropertyNode {
                    name: "Комментарий".to_owned(),
                    change: Some(Property {
                        name: "Комментарий".to_owned(),
                        owner: "Catalog".to_owned(),
                        xml_name: "Comment".to_owned(),
                        status,
                        group_only: false,
                        localized: false,
                        first: Some(String::new()),
                        second: Some("changed".to_owned()),
                    }),
                    variants: Vec::new(),
                    children: Vec::new(),
                    inline: None,
                    body_text: None,
                }],
                children: Vec::new(),
            }],
            root: None,
            unreadable: Vec::new(),
            bodies: Vec::new(),
            nested: true,
            root_header: true,
        }
    }

    #[test]
    fn full_matches_the_platform_form() {
        let expected = "\n\
\t***- Объект изменен\n\
\t-->- Объект присутствует только в первой конфигурации\n\
\t<--- Объект присутствует только во второй конфигурации\n\
\t^- Порядок объекта изменен\n\
\n\
\t- ***Конфигурация.Конфигурация\n\
\t\t- ***ОбщийМакет.Pictures\n\
\t\t\t- Комментарий - Различаются значения\n\
\t\t\t\tПервая конфигурация\n\
\t\t\t\t\tЗначение: \"\"\n\
\t\t\t\tВторая конфигурация\n\
\t\t\t\t\tЗначение: \"changed\"\n";
        assert_eq!(
            render_text(&comment(Status::Changed), ReportType::Full, &RUSSIAN_TEXTS),
            expected
        );
    }

    #[test]
    fn brief_matches_the_platform_form() {
        let expected = "\n\
\t***- Объект изменен\n\
\t-->- Объект присутствует только в первой конфигурации\n\
\t<--- Объект присутствует только во второй конфигурации\n\
\t^- Порядок объекта изменен\n\
\n\
\t- ***Конфигурация.Конфигурация\n\
\t\t- ***ОбщийМакет.Pictures\n\
\t\t\t- Комментарий - Изменено\n";
        assert_eq!(
            render_text(&comment(Status::Changed), ReportType::Brief, &RUSSIAN_TEXTS),
            expected
        );
    }

    #[test]
    fn a_selected_report_has_no_configuration_header() {
        let mut report = comment(Status::Changed);
        report.nested = false;
        report.root_header = false;
        let text = render_text(&report, ReportType::Full, &RUSSIAN_TEXTS);
        assert!(!text.contains("Конфигурация."));
        assert!(text.contains("\n\t- ***ОбщийМакет.Pictures\n"));
        assert!(text.contains("\n\t\t- Комментарий - Различаются значения\n"));
    }

    #[test]
    fn a_selected_report_keeps_the_header_when_the_configuration_is_listed() {
        let mut report = comment(Status::Changed);
        report.nested = false;
        report.root_header = true;
        let text = render_text(&report, ReportType::Full, &RUSSIAN_TEXTS);
        assert!(text.contains("\n\t- ***Конфигурация.Конфигурация\n"));
        assert!(text.contains("\n\t- ***ОбщийМакет.Pictures\n"));
    }

    #[test]
    fn empty_report_is_the_legend_only() {
        let text = render_text(&Report::default(), ReportType::Full, &RUSSIAN_TEXTS);
        assert_eq!(text, legend(&RUSSIAN_TEXTS));
    }

    #[test]
    fn value_forms_follow_the_platform() {
        // The property is absent on this side.
        assert_eq!(
            value_line(None, "Catalog", "Comment", false, &RUSSIAN_TEXTS),
            "Значение: \"\""
        );
        // The property is present with an empty plain string.
        assert_eq!(
            value_line(Some(""), "Catalog", "Comment", false, &RUSSIAN_TEXTS),
            "Значение: \"\""
        );
        // The property is present with an empty localizable string.
        assert_eq!(
            value_line(
                Some(""),
                "Catalog",
                "ObjectPresentation",
                false,
                &RUSSIAN_TEXTS
            ),
            "Значение: "
        );
        assert_eq!(
            value_line(Some("true"), "Catalog", "Comment", false, &RUSSIAN_TEXTS),
            "Значение: Истина"
        );
        assert_eq!(
            value_line(
                Some("true"),
                "Attribute",
                "FillFromFillingValue",
                false,
                &RUSSIAN_TEXTS
            ),
            "Значение: Истина"
        );
        assert_eq!(
            value_line(Some("20"), "Catalog", "Comment", false, &RUSSIAN_TEXTS),
            "Значение: 20"
        );
        assert_eq!(
            value_line(
                Some("CommonForm.A"),
                "Catalog",
                "ChoiceForm",
                false,
                &RUSSIAN_TEXTS
            ),
            "A"
        );
        assert_eq!(
            value_line(Some("changed"), "Catalog", "Comment", false, &RUSSIAN_TEXTS),
            "Значение: \"changed\""
        );
        assert_eq!(
            value_line(
                Some("<xr:DataPath>Catalog.X</xr:DataPath><xr:LinkItem>0</xr:LinkItem>"),
                "Catalog",
                "LinkByType",
                false,
                &RUSSIAN_TEXTS
            ),
            ""
        );
    }
}
