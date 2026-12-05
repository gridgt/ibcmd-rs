//! The platform's `/CompareCfg` text form. Every human-readable string comes
//! from [`Texts`]; only the structural markers and the layout are code.

use std::fmt::Write;

use crate::report::{ObjectNode, PropertyNode, Report, Status};
use crate::values::{self, Form};

#[derive(Debug, Clone, Copy)]
pub enum ReportType {
    Brief,
    Full,
}

/// The report's sentences and side names. Another language — or another pair
/// of configuration types — is another value.
pub struct Texts {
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
}

pub static RUSSIAN_TEXTS: Texts = Texts {
    configuration: "Конфигурация",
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
};

/// The platform's names when the main configuration is compared with a file.
pub static MAIN_VS_FILE_TEXTS: Texts = Texts {
    configuration: "Конфигурация",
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
    // A property that exists on one side only is rendered by the same form
    // rule as an empty value: a string is `""`, a reference is
    // `Пустое значение`, a list is blank.
    if localized && value.unwrap_or("").is_empty() {
        let blank = (property == "Format" && owner == "Attribute")
            || (owner == "Attribute" && matches!(property, "EditFormat" | "ToolTip"));
        return if blank {
            String::new()
        } else {
            format!("{}: ", texts.value)
        };
    }
    let found = values::render(value.unwrap_or(""), owner, property);
    match found.form {
        Form::Bare | Form::Localized => found.text,
        Form::LocalizedPrefixed => format!("{}: {}", texts.value, found.text),
        Form::Prefixed => format!("{}: {}", texts.value, found.text),
        Form::ShortcutSet => format!("{}:{}", texts.values_prefix, found.text),
        Form::SetValues => format!("{}: {}", texts.values_prefix, found.text),
        Form::Quoted => format!("{}: \"{}\"", texts.value, found.text),
        Form::Empty => format!("{}: ", texts.value),
        Form::Nothing => String::new(),
        Form::Boolean(flag) => {
            let word = if flag { texts.yes } else { texts.no };
            // A standard attribute's own properties are printed as their
            // presentation; an object's scalar property after `Значение:`.
            if owner == "Attribute" {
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
    let tabs = "\t".repeat(depth);
    if let Some(body) = &node.body_text {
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
            let _ = writeln!(out, "{tabs}\t- {}{}", variant.status.marker(), variant.name);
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
                let is_set = matches!(change.xml_name.as_str(), "Shortcut" | "Group")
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
    let _ = writeln!(
        out,
        "\t- {}{}.{}",
        Status::Changed.marker(),
        texts.configuration,
        texts.configuration
    );
    for object in &report.objects {
        // The configuration root is the header above: its own properties are
        // printed right under it, never as a second `Конфигурация.Конфигурация`.
        if object.kind == texts.configuration && object.name == texts.configuration {
            for property in &object.properties {
                render_property(&mut out, property, 2, texts, report_type);
            }
            for child in &object.children {
                render_object(&mut out, child, 2, "", texts, report_type);
            }
            continue;
        }
        render_object(&mut out, object, 2, "", texts, report_type);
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
                    body_text: None,
                }],
                children: Vec::new(),
            }],
            unreadable: Vec::new(),
            bodies: Vec::new(),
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
            "Истина"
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
