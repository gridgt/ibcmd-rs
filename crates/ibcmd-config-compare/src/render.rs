//! The report's body sections: a stored body rendered as the platform's
//! `Full` tree (a form's module, a template's columns, a flowchart's points,
//! a role's rights, an interface's panels, the standalone content, the home
//! page), plus the `Brief` merge of a form's module into its layout line.
//!
//! The bodies themselves are parsed by the model (`body_views`); this module
//! only turns those values into `PropertyNode`s, so it needs no XML reader.

use std::collections::{BTreeMap, BTreeSet};

use ibcmd_apply_check::apply_check::ConfigurationObjects;
use ibcmd_apply_check::apply_check::body_views;

use crate::body_text;
use crate::configuration_name;
use crate::content_group;
use crate::order::by_uuid;
use crate::rights::{
    configuration_right_label, object_right_label, object_right_order, rights_folder, rights_text,
};
use crate::text::Texts;
use crate::values::Language;
use crate::{
    BodyNode, BodyTextInfo, Inline, Property, PropertyNode, Report, Status, attach_body_property,
};
use ibcmd_schema::configuration_rights::CONFIGURATION_RIGHT_ORDER;

fn body_property(body: &BodyNode, label: &str) -> Property {
    Property {
        name: label.to_owned(),
        owner: "Body".to_owned(),
        xml_name: body.role.clone(),
        status: Status::Changed,
        group_only: false,
        localized: false,
        first: None,
        second: None,
    }
}

fn is_module_role(role: &str) -> bool {
    role == "Module" || role.ends_with("Module")
}

/// A property node for a simple body (a module or additional indexes).
fn body_node(
    body: &BodyNode,
    info: BodyTextInfo,
    texts: &Texts,
    brief: bool,
) -> Option<PropertyNode> {
    let label = texts.role_label(&body.role)?;
    // `Brief` names a form's body after the form and a template's after the
    // template; `Full` names the module role itself.
    let label = if brief {
        brief_body_label(body, texts).unwrap_or(label)
    } else {
        label
    };
    Some(PropertyNode {
        name: label.to_owned(),
        change: Some(body_property(body, label)),
        variants: Vec::new(),
        children: Vec::new(),
        inline: None,
        body_text: Some(info),
    })
}

/// The `Brief` name of a body: the form/template object's own kind, not the
/// role the file lives in.
fn brief_body_label(body: &BodyNode, texts: &Texts) -> Option<&'static str> {
    let kind = body.object.rsplit('.').nth(1)?;
    match kind {
        "Form" | "CommonForm" => Some(texts.form),
        "Template" => Some(texts.template),
        _ => None,
    }
}

fn body_child(body: &BodyNode, name: &str, status: Status) -> Property {
    Property {
        name: name.to_owned(),
        owner: "Body".to_owned(),
        xml_name: body.role.clone(),
        status,
        group_only: false,
        localized: false,
        first: None,
        second: None,
    }
}

/// A help page present on one side only: the platform prints the language
/// with its `-->` / `<--` marker and no content.
fn help_marker(body: &BodyNode, language: &str, status: Status) -> PropertyNode {
    PropertyNode {
        name: language.to_owned(),
        change: Some(body_child(body, language, status)),
        variants: Vec::new(),
        children: Vec::new(),
        inline: None,
        body_text: Some(BodyTextInfo {
            lines: Vec::new(),
            always_brief: false,
            marker: Some(status),
            verbatim: false,
            silent: false,
        }),
    }
}

/// `- ***Справочная информация` with one child per language.
fn render_help(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
) -> Option<PropertyNode> {
    let old_by_uuid = by_uuid(old);
    let new_by_uuid = by_uuid(new);
    let before = old_by_uuid.get(body.uuid.as_str()).copied();
    let after = new_by_uuid.get(body.uuid.as_str()).copied();
    let mut languages = BTreeSet::new();
    for object in before.into_iter().chain(after) {
        for path in object.ext.keys() {
            if let Some(language) = path
                .strip_prefix("Help/")
                .and_then(|path| path.strip_suffix(".html"))
            {
                languages.insert(language.to_owned());
            }
        }
    }
    let mut children = Vec::new();
    for language in languages {
        let path = format!("Help/{language}.html");
        let old_bytes = before
            .and_then(|object| object.ext.get(&path))
            .map(Vec::as_slice);
        let new_bytes = after
            .and_then(|object| object.ext.get(&path))
            .map(Vec::as_slice);
        let child = match (old_bytes, new_bytes) {
            (Some(old), Some(new)) => {
                let diff = body_text::diff_lines(
                    body_text::help_lines(Some(old)),
                    body_text::help_lines(Some(new)),
                );
                if diff.hunks.is_empty() {
                    continue;
                }
                PropertyNode {
                    name: language.clone(),
                    change: Some(body_child(body, &language, Status::Changed)),
                    variants: Vec::new(),
                    children: Vec::new(),
                    inline: None,
                    body_text: Some(BodyTextInfo {
                        lines: body_text::render(&diff, texts),
                        always_brief: false,
                        marker: None,
                        verbatim: false,
                        silent: false,
                    }),
                }
            }
            (Some(_), None) => help_marker(body, &language, Status::FirstOnly),
            (None, Some(_)) => help_marker(body, &language, Status::SecondOnly),
            (None, None) => continue,
        };
        children.push(child);
    }
    if children.is_empty() {
        return None;
    }
    let label = texts.help_topic;
    Some(PropertyNode {
        name: label.to_owned(),
        change: Some(Property {
            name: label.to_owned(),
            owner: "Body".to_owned(),
            xml_name: "Help".to_owned(),
            status: Status::Changed,
            group_only: true,
            localized: false,
            first: None,
            second: None,
        }),
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    })
}

/// The text report a body change produces, or `None` when the role has no
/// renderer yet or the body normalizes to no lines (an absent body and an
/// empty body are the same thing, which the report does not show).
pub fn render_body(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
    labels: &dyn crate::Labels,
    brief: bool,
) -> Option<PropertyNode> {
    if body.role == "HomePageWorkArea" {
        return render_home_page_work_area(body, old, new, texts, brief);
    }
    if body.role == "Rights" && !brief {
        // A rights body only the file side carries prints no line at all: the
        // platform keeps the object header and drops the `Права` line
        // (measured on `Role_2431e801` of the all21 pair).
        let old_file = body_file(old, body, "Rights.xml");
        let new_file = body_file(new, body, "Rights.xml");
        if old_file.is_none() || new_file.is_none() {
            return Some(silent_body_node());
        }
        return Some(render_rights(body, old, new, texts).unwrap_or_else(silent_body_node));
    }
    if body.role == "ClientApplicationInterface"
        && !brief
        && let Some(node) = render_client_interface(body, old, new, texts)
    {
        return Some(node);
    }
    if body.role == "StandaloneConfigurationContent" {
        return render_standalone_content(body, old, new, texts, brief);
    }
    if body.role == "Content" {
        return render_exchange_plan_content(body, old, new, labels, texts);
    }
    if body.role == "CommandInterface" {
        return render_command_interface(body, old, new, texts);
    }
    if body.role == "Aggregates" {
        return render_aggregates(body, old, new, texts);
    }
    if matches!(
        body.role.as_str(),
        "AdditionalIndexes"
            | "Picture"
            | "Style"
            | "Rights"
            | "Interface"
            | "ClientApplicationInterface"
            | "FormLayout"
            | "Package"
            | "WSDefinition"
    ) {
        return body_node(
            body,
            BodyTextInfo {
                lines: Vec::new(),
                always_brief: true,
                marker: None,
                verbatim: false,
                silent: false,
            },
            texts,
            brief,
        );
    }
    if body.role == "Help" {
        return render_help(body, old, new, texts);
    }
    if body.role == "Template" {
        // A spreadsheet prints its changed columns. Any other template (a
        // binary `Template.bin`) is the platform's one-line `Макет` change.
        return render_template(body, old, new, texts).or_else(|| {
            body_node(
                body,
                BodyTextInfo {
                    lines: Vec::new(),
                    always_brief: true,
                    marker: None,
                    verbatim: false,
                    silent: false,
                },
                texts,
                brief,
            )
        });
    }
    if body.role == "Flowchart" {
        return render_flowchart(body, old, new, texts);
    }
    // The platform prints a scheduled job's changed schedule as a header
    // line only (`Расписание - Изменено`); the body text is not shown.
    if matches!(body.role.as_str(), "Schedule" | "Logo") {
        return body_node(
            body,
            BodyTextInfo {
                lines: Vec::new(),
                // The platform prints the header line only, in `Full` too.
                always_brief: true,
                marker: None,
                verbatim: false,
                silent: false,
            },
            texts,
            brief,
        );
    }
    if !is_module_role(&body.role) {
        return None;
    }
    let file = body.files.first()?;
    let old_by_uuid = by_uuid(old);
    let new_by_uuid = by_uuid(new);
    let old_bytes = old_by_uuid
        .get(body.uuid.as_str())
        .and_then(|object| object.ext.get(&file.path))
        .map(Vec::as_slice);
    let new_bytes = new_by_uuid
        .get(body.uuid.as_str())
        .and_then(|object| object.ext.get(&file.path))
        .map(Vec::as_slice);
    let diff = body_text::diff(old_bytes, new_bytes);
    if diff.hunks.is_empty() {
        return None;
    }
    body_node(
        body,
        BodyTextInfo {
            lines: body_text::render(&diff, texts),
            always_brief: false,
            marker: None,
            verbatim: false,
            silent: false,
        },
        texts,
        brief,
    )
}

/// The root's `HomePageWorkArea` body: `Brief` names the area once, `Full`
/// prints the template and the columns whose items differ.
fn render_home_page_work_area(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
    brief: bool,
) -> Option<PropertyNode> {
    if brief {
        return body_node(
            body,
            BodyTextInfo {
                lines: Vec::new(),
                always_brief: true,
                marker: None,
                verbatim: false,
                silent: false,
            },
            texts,
            brief,
        );
    }
    let old_body = body_file(old, body, "HomePageWorkArea.xml");
    let new_body = body_file(new, body, "HomePageWorkArea.xml");
    let mut children = Vec::new();
    let old_text = work_area_presentation(old_body.clone(), texts);
    let new_text = work_area_presentation(new_body.clone(), texts);
    if old_text != new_text {
        children.push(rights_group(
            texts.home_page_template,
            vec![
                side_leaf(&old_text, Status::FirstOnly),
                side_leaf(&new_text, Status::SecondOnly),
            ],
            &body.role,
        ));
    }
    let old_has_body = old_body.is_some();
    let new_has_body = new_body.is_some();
    let old_columns = if old_has_body {
        work_area_columns(old_body, texts)
    } else {
        // The platform prints no column items for a missing first-side body:
        // the default layout's columns are not a difference.
        Vec::new()
    };
    let new_columns = if old_has_body && new_has_body {
        work_area_columns(new_body, texts)
    } else {
        Vec::new()
    };
    for index in 0..old_columns.len().max(new_columns.len()) {
        let before = old_columns.get(index).cloned().unwrap_or_default();
        let after = new_columns.get(index).cloned().unwrap_or_default();
        let mut leaves = Vec::new();
        for name in &before {
            if !after.contains(name) {
                leaves.push(property_leaf(name, Status::FirstOnly));
            }
        }
        for name in &after {
            if !before.contains(name) {
                leaves.push(property_leaf(name, Status::SecondOnly));
            }
        }
        if !leaves.is_empty() {
            let name = format!("{} {}", texts.home_page_column, index + 1);
            children.push(rights_group(&name, leaves, &body.role));
        }
    }
    if children.is_empty() {
        return None;
    }
    Some(PropertyNode {
        name: String::new(),
        change: Some(Property {
            name: String::new(),
            owner: "Body".to_owned(),
            xml_name: body.role.clone(),
            status: Status::Changed,
            group_only: true,
            localized: false,
            first: None,
            second: None,
        }),
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    })
}

/// The home page's columns of item references, localised through the kind's
/// group name. The body is parsed in the model (`body_views`).
fn work_area_columns(bytes: Option<Vec<u8>>, texts: &Texts) -> Vec<Vec<String>> {
    let Some(bytes) = bytes else {
        return Vec::new();
    };
    body_views::work_area_columns(&bytes)
        .into_iter()
        .map(|column| {
            column
                .into_iter()
                .filter_map(|reference| {
                    let (kind, name) = reference.split_once('.')?;
                    let (_, prefix) = content_group(kind, texts.language);
                    Some(format!("{prefix}.{name}"))
                })
                .collect()
        })
        .collect()
}

/// The printed name of the home page's working-area template. An absent body
/// is the platform's default, two columns of equal width.
fn work_area_presentation(bytes: Option<Vec<u8>>, texts: &Texts) -> String {
    let template = bytes
        .as_deref()
        .and_then(|bytes| {
            let text = String::from_utf8_lossy(bytes);
            let (_, rest) = text.split_once("<WorkingAreaTemplate>")?;
            let (value, _) = rest.split_once("</WorkingAreaTemplate>")?;
            Some(value.trim().to_owned())
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "TwoColumnsEqualWidth".to_owned());
    match (texts.language, template.as_str()) {
        (Language::Russian, "OneColumn") => "Одна колонка".to_owned(),
        (Language::Russian, "TwoColumnsEqualWidth") => "Две колонки одинаковой ширины".to_owned(),
        (Language::Russian, "TwoColumnsVariableWidth") => "Две колонки разной ширины".to_owned(),
        (Language::English, "OneColumn") => "One column".to_owned(),
        (Language::English, "TwoColumnsEqualWidth") => "Two columns of equal width".to_owned(),
        (Language::English, "TwoColumnsVariableWidth") => {
            "Two columns of variable width".to_owned()
        }
        (_, other) => other.to_owned(),
    }
}

/// A `-->` / `<--` leaf of a body group.
fn side_leaf(name: &str, status: Status) -> PropertyNode {
    PropertyNode {
        name: name.to_owned(),
        change: None,
        variants: Vec::new(),
        children: Vec::new(),
        inline: Some(Inline::Marker(status)),
        body_text: None,
    }
}

/// A role's rights as the platform prints them in `Full`: the
/// `setForNewObjects` default, then, per object, every right whose effective
/// value differs. An unlisted right takes `setForNewObjects`.
fn render_rights(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
) -> Option<PropertyNode> {
    let words = rights_text(texts.language);
    let old_data = parse_rights(body_file(old, body, "Rights.xml"))?;
    let new_data = parse_rights(body_file(new, body, "Rights.xml"))?;
    let mut top = Vec::new();
    if old_data.set_for_new_objects != new_data.set_for_new_objects {
        top.push(rights_group(
            words.set_for_new_objects,
            vec![
                side_leaf(words.state(old_data.set_for_new_objects), Status::FirstOnly),
                side_leaf(
                    words.state(new_data.set_for_new_objects),
                    Status::SecondOnly,
                ),
            ],
            &body.role,
        ));
    }
    let names = old_data
        .objects
        .keys()
        .chain(new_data.objects.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    // The rights tree hangs under the configuration object; an object right
    // is printed as `Объекты` > configuration > kind folder > name > `Права`.
    let configuration = configuration_name(old)
        .or_else(|| configuration_name(new))
        .unwrap_or_else(|| "Configuration".to_owned());
    let mut objects = Vec::new();
    for name in names {
        let segments = name.split('.').collect::<Vec<_>>();
        if segments.len() < 2 || segments.len() % 2 != 0 {
            continue;
        }
        let kind = segments[0];
        // The configuration's own tree keeps its measured right order and
        // labels; a nested object's tree uses the object vocabulary, and a
        // right it does not name is appended in its XML spelling so nothing
        // silently disappears.
        let mut order = if kind == "Configuration" {
            CONFIGURATION_RIGHT_ORDER
                .iter()
                .map(|right| (*right).to_owned())
                .collect::<Vec<_>>()
        } else {
            object_right_order(kind)
                .map(<[String]>::to_vec)
                .unwrap_or_default()
        };
        if kind != "Configuration" {
            for data in [&old_data, &new_data] {
                if let Some(rights) = data.objects.get(&name) {
                    for right in rights.keys() {
                        if !order.contains(right) {
                            order.push(right.clone());
                        }
                    }
                }
            }
        }
        let mut right_nodes = Vec::new();
        for right in &order {
            let old_value = effective_right(&old_data, &name, right);
            let new_value = effective_right(&new_data, &name, right);
            if old_value == new_value {
                continue;
            }
            let label = if kind == "Configuration" {
                configuration_right_label(right, texts.language).unwrap_or(right)
            } else {
                object_right_label(right, texts.language).unwrap_or(right)
            };
            right_nodes.push(rights_group(
                label,
                vec![rights_group(
                    words.value,
                    vec![
                        side_leaf(words.state(old_value), Status::FirstOnly),
                        side_leaf(words.state(new_value), Status::SecondOnly),
                    ],
                    &body.role,
                )],
                &body.role,
            ));
        }
        if right_nodes.is_empty() {
            continue;
        }
        let mut node = rights_group(words.rights, right_nodes, &body.role);
        for pair in segments.chunks(2).rev() {
            node = rights_group(pair[1], vec![node], &body.role);
            if pair[0] != "Configuration" {
                let folder = rights_folder(pair[0], texts.language).unwrap_or(pair[0]);
                node = rights_group(folder, vec![node], &body.role);
            }
        }
        if segments[0] != "Configuration" {
            node = rights_group(&configuration, vec![node], &body.role);
        }
        objects.push(node);
    }
    if !objects.is_empty() {
        top.push(rights_group(words.objects, objects, &body.role));
    }
    if top.is_empty() {
        return None;
    }
    // The rights body's groups sit directly under the role: an unnamed
    // container prints its children in place.
    Some(PropertyNode {
        name: String::new(),
        change: None,
        variants: Vec::new(),
        children: top,
        inline: None,
        body_text: None,
    })
}

/// One role's `Rights.xml`, parsed by the model (`body_views::rights`).
fn parse_rights(bytes: Option<Vec<u8>>) -> Option<body_views::RightsView> {
    body_views::rights(&bytes?)
}

fn effective_right(data: &body_views::RightsView, object: &str, right: &str) -> bool {
    data.objects
        .get(object)
        .and_then(|rights| rights.get(right))
        .copied()
        .unwrap_or(data.set_for_new_objects)
}

fn body_file(objects: &ConfigurationObjects, body: &BodyNode, path: &str) -> Option<Vec<u8>> {
    by_uuid(objects)
        .get(body.uuid.as_str())
        .copied()
        .or_else(|| {
            objects
                .objects
                .values()
                .find(|object| object.name == body.object)
        })
        .and_then(|object| object.ext.get(path).cloned())
}

fn rights_group(name: &str, children: Vec<PropertyNode>, role: &str) -> PropertyNode {
    PropertyNode {
        name: name.to_owned(),
        change: Some(Property {
            name: name.to_owned(),
            owner: "Body".to_owned(),
            xml_name: role.to_owned(),
            status: Status::Changed,
            group_only: true,
            localized: false,
            first: None,
            second: None,
        }),
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    }
}

/// A body the platform keeps as a header without any line under it.
fn silent_body_node() -> PropertyNode {
    PropertyNode {
        name: String::new(),
        change: None,
        variants: Vec::new(),
        children: Vec::new(),
        inline: None,
        body_text: Some(BodyTextInfo {
            lines: Vec::new(),
            always_brief: true,
            marker: None,
            verbatim: false,
            silent: true,
        }),
    }
}

/// One reference leaf of a structured body: `- <--Справочник.X`.
fn marker_leaf(name: String, xml_name: &str, status: Status) -> PropertyNode {
    PropertyNode {
        name: name.clone(),
        change: Some(Property {
            name,
            owner: "Body".to_owned(),
            xml_name: xml_name.to_owned(),
            status,
            // A group-only leaf prints the status marker before its name
            // (`- <--Справочник.X`); the plain value branch ignores it.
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

/// The exchange plan's `Ext/Content.xml` as `***Состав` > kind group > leaf.
fn render_exchange_plan_content(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    labels: &dyn crate::Labels,
    _texts: &Texts,
) -> Option<PropertyNode> {
    let old_refs = body_file(old, body, "Content.xml")
        .map(|bytes| body_views::exchange_plan_content(&bytes))
        .unwrap_or_default();
    let new_refs = body_file(new, body, "Content.xml")
        .map(|bytes| body_views::exchange_plan_content(&bytes))
        .unwrap_or_default();
    if old_refs.is_empty() && new_refs.is_empty() {
        return None;
    }
    let mut groups = BTreeMap::<String, (Vec<String>, Vec<String>)>::new();
    for (references, second) in [(&old_refs, false), (&new_refs, true)] {
        for reference in references {
            let Some((kind, name)) = reference.split_once('.') else {
                continue;
            };
            let group = content_group(kind, labels.kind_language()).0.to_owned();
            let leaf = format!("{}.{name}", labels.kind(kind));
            let entry = groups.entry(group).or_default();
            if second {
                entry.1.push(leaf);
            } else {
                entry.0.push(leaf);
            }
        }
    }
    let mut children = Vec::new();
    for (group, (before, after)) in groups {
        let mut leaves = Vec::new();
        for name in before.iter().filter(|name| !after.contains(name)) {
            leaves.push(marker_leaf(name.clone(), "Content", Status::FirstOnly));
        }
        for name in after.iter().filter(|name| !before.contains(name)) {
            leaves.push(marker_leaf(name.clone(), "Content", Status::SecondOnly));
        }
        if !leaves.is_empty() {
            children.push(rights_group(&group, leaves, "Content"));
        }
    }
    if children.is_empty() {
        return None;
    }
    let name = labels.property("ExchangePlan", "Content").to_owned();
    Some(rights_group(&name, children, "Content"))
}

/// The synonym of a metadata object the body's command names, in the report's
/// language; the object's own name is the fallback.
fn object_synonym(
    objects: &ConfigurationObjects,
    canonical: &str,
    language: Language,
) -> Option<String> {
    let object = objects.objects.values().find(|o| o.name == canonical)?;
    let synonym = object.element.path(&["Properties", "Synonym"])?;
    let pairs = synonym.localized();
    let preferred = match language {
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

/// The presentation the platform prints after a command's owner. Only the
/// `Create` command was measured to carry one (`: создать`); `OpenList`
/// prints the owner alone.
fn command_presentation(language: Language, command: &str) -> Option<&'static str> {
    match (language, command) {
        (Language::Russian, "Create") => Some("создать"),
        (Language::English, "Create") => Some("create"),
        _ => None,
    }
}

/// A subsystem's `Ext/CommandInterface.xml`: `***Командный интерфейс` >
/// `***Видимость команд` > one leaf per command whose visibility changed.
fn render_command_interface(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
) -> Option<PropertyNode> {
    let old_bytes = body_file(old, body, "CommandInterface.xml");
    let new_bytes = body_file(new, body, "CommandInterface.xml");
    // A one-sided body compares against no commands at all, and its leaves
    // carry no visibility child: the platform names the whole change once.
    let both_sides = old_bytes.is_some() && new_bytes.is_some();
    let old_commands = old_bytes
        .as_deref()
        .map(body_views::command_interface_commands)
        .unwrap_or_default();
    let new_commands = new_bytes
        .as_deref()
        .map(body_views::command_interface_commands)
        .unwrap_or_default();
    let mut leaves = Vec::new();
    for command in &old_commands {
        if new_commands.iter().any(|other| other.name == command.name) {
            continue;
        }
        leaves.push(command_leaf(
            &command.name,
            Status::FirstOnly,
            None,
            old,
            new,
            texts,
        ));
    }
    for command in &new_commands {
        if old_commands.iter().any(|other| other.name == command.name) {
            continue;
        }
        let child = both_sides.then(|| {
            rights_group(
                texts.by_default,
                vec![
                    raw_line(format!("< {}", texts.no)),
                    raw_line(format!(
                        "> {}",
                        if command.common.unwrap_or(false) {
                            texts.yes
                        } else {
                            texts.no
                        }
                    )),
                ],
                "CommandInterface",
            )
        });
        leaves.push(command_leaf(
            &command.name,
            Status::SecondOnly,
            child,
            old,
            new,
            texts,
        ));
    }
    if leaves.is_empty() {
        return None;
    }
    let visibility = rights_group(texts.commands_visibility, leaves, "CommandInterface");
    Some(rights_group(
        texts.command_interface,
        vec![visibility],
        "CommandInterface",
    ))
}

fn raw_line(text: String) -> PropertyNode {
    PropertyNode {
        name: String::new(),
        change: None,
        variants: Vec::new(),
        children: Vec::new(),
        inline: Some(Inline::Raw(text)),
        body_text: None,
    }
}

fn command_leaf(
    name: &str,
    status: Status,
    child: Option<PropertyNode>,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
) -> PropertyNode {
    let segments = name.split('.').collect::<Vec<_>>();
    let owner = segments
        .get(..2)
        .map(|pair| pair.join("."))
        .unwrap_or_else(|| name.to_owned());
    let command = segments.last().copied().unwrap_or(name);
    let owner_name = owner.rsplit('.').next().unwrap_or(owner.as_str());
    let presentation = object_synonym(old, &owner, texts.language)
        .or_else(|| object_synonym(new, &owner, texts.language))
        .unwrap_or_else(|| owner_name.to_owned());
    let mut label = format!("{} - {presentation}", texts.command);
    if let Some(suffix) = command_presentation(texts.language, command) {
        label.push_str(&format!(": {suffix}"));
    }
    PropertyNode {
        name: label,
        change: Some(Property {
            name: String::new(),
            owner: "CommandInterface".to_owned(),
            xml_name: "Command".to_owned(),
            status,
            group_only: true,
            localized: false,
            first: None,
            second: None,
        }),
        variants: Vec::new(),
        children: child.into_iter().collect(),
        inline: None,
        body_text: None,
    }
}

/// The presentation of an aggregate's periodicity:
/// `(Авто)`, `(День)`, ...
fn periodicity_word(language: Language, value: &str) -> String {
    let word = match (language, value) {
        (Language::Russian, "Auto") => "Авто",
        (Language::Russian, "Day") => "День",
        (Language::Russian, "Month") => "Месяц",
        (Language::Russian, "Quarter") => "Квартал",
        (Language::Russian, "HalfYear") => "Полугодие",
        (Language::Russian, "Year") => "Год",
        (Language::Russian, "Nonperiodical") => "Непериодический",
        (Language::English, other) => return other.to_owned(),
        (Language::Russian, other) => return other.to_owned(),
    };
    word.to_owned()
}

/// An accumulation register's `Ext/Aggregates.xml`: the platform names the
/// collection on an unindented line and lists `(periodicity)` elements.
/// Every observed block sits under a top-level register, so the elements keep
/// the platform's absolute four-tab indent.
fn render_aggregates(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
) -> Option<PropertyNode> {
    let old_periodicities = body_file(old, body, "Aggregates.xml")
        .map(|bytes| body_views::aggregate_periodicities(&bytes))
        .unwrap_or_default();
    let new_periodicities = body_file(new, body, "Aggregates.xml")
        .map(|bytes| body_views::aggregate_periodicities(&bytes))
        .unwrap_or_default();
    let present = |values: &[String]| -> BTreeSet<String> {
        values
            .iter()
            .map(|value| format!("({})", periodicity_word(texts.language, value)))
            .collect()
    };
    let old_set = present(&old_periodicities);
    let new_set = present(&new_periodicities);
    if old_set == new_set {
        return None;
    }
    let mut lines = vec![format!(
        "{} - {}",
        texts.aggregate_elements, texts.elements_differ
    )];
    for name in new_set.difference(&old_set) {
        lines.push(format!(
            "\t\t\t\t- {name} - {}{}",
            texts.only_second_prefix, texts.second_side_legend
        ));
    }
    for name in old_set.difference(&new_set) {
        lines.push(format!(
            "\t\t\t\t- {name} - {}{}",
            texts.only_first_prefix, texts.first_side_legend
        ));
    }
    Some(PropertyNode {
        name: texts.aggregates.to_owned(),
        change: Some(Property {
            name: String::new(),
            owner: "Body".to_owned(),
            xml_name: "Aggregates".to_owned(),
            status: Status::Changed,
            group_only: true,
            localized: false,
            first: None,
            second: None,
        }),
        variants: Vec::new(),
        children: Vec::new(),
        inline: None,
        body_text: Some(BodyTextInfo {
            lines,
            always_brief: false,
            marker: None,
            verbatim: true,
            silent: false,
        }),
    })
}

/// The client application interface as `Full` prints it: the top and left
/// panels, each side's standard panels marked with its side.
fn render_client_interface(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
) -> Option<PropertyNode> {
    let old_panels = interface_panels(body_file(old, body, "ClientApplicationInterface.xml"));
    let new_panels = interface_panels(body_file(new, body, "ClientApplicationInterface.xml"));
    let mut children = Vec::new();
    for (label, old_ids, new_ids) in [
        (texts.interface_top, &old_panels.top, &new_panels.top),
        (texts.interface_left, &old_panels.left, &new_panels.left),
    ] {
        let (old_only, new_only) = panel_difference(old_ids, new_ids);
        if old_only == 0 && new_only == 0 {
            continue;
        }
        let mut leaves = Vec::new();
        for _ in 0..old_only {
            leaves.push(property_leaf(texts.standard_panel, Status::FirstOnly));
        }
        for _ in 0..new_only {
            leaves.push(property_leaf(texts.standard_panel, Status::SecondOnly));
        }
        children.push(rights_group(label, leaves, &body.role));
    }
    if children.is_empty() {
        return None;
    }
    Some(rights_group(
        texts.client_application_interface,
        children,
        &body.role,
    ))
}

/// The top and left panels of a client interface by their definition uuid.
/// An absent body is the platform's default interface.
fn interface_panels(bytes: Option<Vec<u8>>) -> body_views::InterfacePanels {
    body_views::interface_panels(bytes.as_deref())
}

/// How many panels each side has that the other does not, by definition.
fn panel_difference(first: &[String], second: &[String]) -> (usize, usize) {
    let mut remaining = second.to_vec();
    let mut first_only = 0;
    for id in first {
        if let Some(position) = remaining
            .iter()
            .position(|candidate| candidate.eq_ignore_ascii_case(id))
        {
            remaining.remove(position);
        } else {
            first_only += 1;
        }
    }
    (first_only, remaining.len())
}

/// The standalone configuration content: one line in `Brief`, the content
/// groups in `Full`.
fn render_standalone_content(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
    brief: bool,
) -> Option<PropertyNode> {
    if brief {
        return body_node(
            body,
            BodyTextInfo {
                lines: Vec::new(),
                always_brief: true,
                marker: None,
                verbatim: false,
                silent: false,
            },
            texts,
            brief,
        );
    }
    let old_groups = standalone_groups(
        body_file(old, body, "StandaloneConfigurationContent.bin"),
        texts,
    );
    let new_groups = standalone_groups(
        body_file(new, body, "StandaloneConfigurationContent.bin"),
        texts,
    );
    let names = old_groups
        .keys()
        .chain(new_groups.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut children = Vec::new();
    for group in names {
        let before = old_groups.get(&group).cloned().unwrap_or_default();
        let after = new_groups.get(&group).cloned().unwrap_or_default();
        let mut leaves = Vec::new();
        for name in &before {
            if !after.contains(name) {
                leaves.push(property_leaf(name, Status::FirstOnly));
            }
        }
        for name in &after {
            if !before.contains(name) {
                leaves.push(property_leaf(name, Status::SecondOnly));
            }
        }
        if !leaves.is_empty() {
            children.push(rights_group(&group, leaves, &body.role));
        }
    }
    if children.is_empty() {
        return None;
    }
    Some(rights_group(
        texts.standalone_configuration_content,
        children,
        &body.role,
    ))
}

/// The content entries of `StandaloneConfigurationContent.bin`, grouped by
/// the object kind's printed group.
fn standalone_groups(bytes: Option<Vec<u8>>, texts: &Texts) -> BTreeMap<String, Vec<String>> {
    let mut groups = BTreeMap::<String, Vec<String>>::new();
    let Some(bytes) = bytes else {
        return groups;
    };
    for reference in body_views::standalone_items(&bytes) {
        let Some((kind, name)) = reference.split_once('.') else {
            continue;
        };
        let (group, prefix) = content_group(kind, texts.language);
        groups
            .entry(group.to_owned())
            .or_default()
            .push(format!("{prefix}.{name}"));
    }
    for names in groups.values_mut() {
        names.sort();
    }
    groups
}

/// A `- -->` / `- <--` leaf under a body group.
fn property_leaf(name: &str, status: Status) -> PropertyNode {
    PropertyNode {
        name: name.to_owned(),
        change: Some(Property {
            name: name.to_owned(),
            owner: "Body".to_owned(),
            xml_name: String::new(),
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

/// The first element child with the local name `local`.
fn body_file_path(body: &BodyNode, preferred: &str) -> String {
    body.files
        .iter()
        .map(|file| file.path.as_str())
        .find(|path| *path == preferred)
        .or_else(|| body.files.first().map(|file| file.path.as_str()))
        .unwrap_or(preferred)
        .to_owned()
}

/// The widths of a spreadsheet template's columns, parsed by the model
/// (`body_views::template_widths`).
fn template_widths(bytes: Option<&[u8]>) -> Vec<i64> {
    bytes.map(body_views::template_widths).unwrap_or_default()
}

/// `- Таблица -> Форматы строк -> Формат строк (Основной) -> Колонка <n> ->
/// Ширина`, one column per width difference.
fn render_template(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
) -> Option<PropertyNode> {
    let path = body_file_path(body, "Template.xml");
    let old_by_uuid = by_uuid(old);
    let new_by_uuid = by_uuid(new);
    let old_bytes = old_by_uuid
        .get(body.uuid.as_str())
        .and_then(|object| object.ext.get(path.as_str()))
        .map(Vec::as_slice);
    let new_bytes = new_by_uuid
        .get(body.uuid.as_str())
        .and_then(|object| object.ext.get(path.as_str()))
        .map(Vec::as_slice);
    let left = template_widths(old_bytes);
    let right = template_widths(new_bytes);
    let count = left.len().max(right.len());
    let mut columns = Vec::new();
    for index in 0..count {
        let left_width = left.get(index).copied().unwrap_or(0);
        let right_width = right.get(index).copied().unwrap_or(0);
        if left_width == right_width {
            continue;
        }
        let name = format!("{} <{}> - <{}>", texts.column, index + 1, index + 1);
        columns.push(PropertyNode {
            name: name.clone(),
            change: Some(Property {
                name,
                owner: "Template".to_owned(),
                xml_name: "Column".to_owned(),
                status: Status::Changed,
                group_only: true,
                localized: false,
                first: None,
                second: None,
            }),
            variants: Vec::new(),
            children: vec![PropertyNode {
                name: texts.width.to_owned(),
                change: None,
                variants: Vec::new(),
                children: Vec::new(),
                inline: Some(Inline::ValuesNested),
                body_text: None,
            }],
            inline: None,
            body_text: None,
        });
    }
    if columns.is_empty() {
        return None;
    }
    Some(PropertyNode {
        name: texts.table.to_owned(),
        change: None,
        variants: Vec::new(),
        children: vec![PropertyNode {
            name: texts.row_formats.to_owned(),
            change: None,
            variants: Vec::new(),
            children: vec![PropertyNode {
                name: texts.row_format_default.to_owned(),
                change: Some(Property {
                    name: texts.row_format_default.to_owned(),
                    owner: "Template".to_owned(),
                    xml_name: "RowFormat".to_owned(),
                    status: Status::Changed,
                    group_only: true,
                    localized: false,
                    first: None,
                    second: None,
                }),
                variants: Vec::new(),
                children: columns,
                inline: None,
                body_text: None,
            }],
            inline: None,
            body_text: None,
        }],
        inline: None,
        body_text: None,
    })
}

fn parse_flowchart(bytes: Option<&[u8]>) -> body_views::Flowchart {
    body_views::flowchart(bytes)
}

fn point_node(name: &str, status: Status) -> PropertyNode {
    PropertyNode {
        name: name.to_owned(),
        change: None,
        variants: Vec::new(),
        children: Vec::new(),
        inline: Some(Inline::Presence(status)),
        body_text: None,
    }
}

/// `- Поле графической схемы`: grid properties and route-map points.
fn render_flowchart(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
) -> Option<PropertyNode> {
    let path = body_file_path(body, "Flowchart.xml");
    let old_by_uuid = by_uuid(old);
    let new_by_uuid = by_uuid(new);
    let old_bytes = old_by_uuid
        .get(body.uuid.as_str())
        .and_then(|object| object.ext.get(path.as_str()))
        .map(Vec::as_slice);
    let new_bytes = new_by_uuid
        .get(body.uuid.as_str())
        .and_then(|object| object.ext.get(path.as_str()))
        .map(Vec::as_slice);
    let left = parse_flowchart(old_bytes);
    let right = parse_flowchart(new_bytes);
    let mut children = Vec::new();
    if left.grid_enabled != right.grid_enabled {
        children.push(PropertyNode {
            name: texts.properties.to_owned(),
            change: None,
            variants: Vec::new(),
            children: vec![PropertyNode {
                name: texts.use_grid.to_owned(),
                change: None,
                variants: Vec::new(),
                children: Vec::new(),
                inline: Some(Inline::Values),
                body_text: None,
            }],
            inline: None,
            body_text: None,
        });
    }
    let left_names = left
        .points
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let right_names = right
        .points
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let mut points = Vec::new();
    for point in &right.points {
        if !left_names.contains(point.as_str()) {
            points.push(point_node(point, Status::SecondOnly));
        }
    }
    for point in &left.points {
        if !right_names.contains(point.as_str()) {
            points.push(point_node(point, Status::FirstOnly));
        }
    }
    if !points.is_empty() {
        children.push(PropertyNode {
            name: texts.business_process_flowchart_points.to_owned(),
            change: None,
            variants: Vec::new(),
            children: points,
            inline: None,
            body_text: None,
        });
    }
    if children.is_empty() {
        return None;
    }
    Some(PropertyNode {
        name: texts.graphical_schema_field.to_owned(),
        change: None,
        variants: Vec::new(),
        children,
        inline: None,
        body_text: None,
    })
}

/// Adds the rendered body properties to the report.
pub fn attach_body_text(report: &mut Report, bodies: &[(BodyNode, PropertyNode)]) {
    // The configuration's own assets are printed under the root header
    // `Конфигурация.<name>`, but the body diff keys them by the descriptor's
    // canonical kind `Configuration`. Resolve that one key to the root node.
    let mut configuration_full = report
        .objects
        .iter()
        .map(|node| node.full.clone())
        .find(|full| full.starts_with("Configuration."));
    for (body, property) in bodies {
        let full = if body.object == "Configuration" {
            match configuration_full.clone() {
                Some(full) => full,
                None => {
                    // A root descriptor with no printed property is absent
                    // from the report, yet the platform still prints the root
                    // header and its changed body under it. Keep a node for
                    // the body to hang under.
                    let (kind, name) = report.root.clone().unwrap_or_else(|| {
                        ("Configuration".to_owned(), "Configuration".to_owned())
                    });
                    let full = format!("Configuration.{name}");
                    report.objects.insert(
                        0,
                        crate::report::ObjectNode {
                            kind,
                            name,
                            status: Status::Equal,
                            full: full.clone(),
                            properties: Vec::new(),
                            children: Vec::new(),
                        },
                    );
                    configuration_full = Some(full.clone());
                    full
                }
            }
        } else {
            body.object.clone()
        };
        let attached = attach_body_property(report, &full, property.clone(), body.role == "Module");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BodyFileNode;
    use crate::text::RUSSIAN_TEXTS;

    fn schedule_body() -> BodyNode {
        BodyNode {
            object: "ScheduledJob.Job".to_owned(),
            uuid: "aaaaaaaa-0000-4000-8000-000000000001".to_owned(),
            role: "Schedule".to_owned(),
            status: Status::Changed,
            files: vec![BodyFileNode {
                path: "Schedule.xml".to_owned(),
                status: Status::Changed,
                first_len: Some(100),
                second_len: Some(120),
            }],
        }
    }

    #[test]
    fn a_schedule_body_prints_its_changed_header_only() {
        // The platform's `Full` report prints `Расписание - Изменено` and no
        // body text; measured on a pair whose schedules differ.
        let node = render_body(
            &schedule_body(),
            &ConfigurationObjects::default(),
            &ConfigurationObjects::default(),
            &RUSSIAN_TEXTS,
            &crate::Russian,
            false,
        )
        .expect("a schedule node");
        assert_eq!(node.name, "Расписание");
        let info = node.body_text.expect("body text info");
        assert!(info.always_brief);
        assert!(info.lines.is_empty());
    }
}
