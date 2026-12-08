//! The objects a descriptor diff does not carry but the platform prints:
//! body-only objects, the owners of changed children, and the `Brief`
//! merge of a form's module with its layout.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use ibcmd_apply_check::apply_check::{
    ChangeOp, ConfigurationObjects, Element, ObjectDiff, ObjectOp, TreeDiff,
};

use crate::BodyNode;
use crate::PropertyNode;

use super::order::by_uuid;

/// A body-only object is absent from the descriptor diff; add it so the
/// report prints its `***` header at the sorted position.
pub fn add_body_only_objects(
    diff: &mut TreeDiff,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    bodies: &[BodyNode],
) {
    let mut present = diff
        .objects
        .iter()
        .map(|object| object.name.clone())
        .collect::<BTreeSet<_>>();
    let old_by_uuid = by_uuid(old);
    let new_by_uuid = by_uuid(new);
    for body in bodies {
        if present.contains(&body.object) {
            continue;
        }
        let before = old_by_uuid.get(body.uuid.as_str()).copied();
        let after = new_by_uuid.get(body.uuid.as_str()).copied();
        let Some(object) = after.or(before) else {
            continue;
        };
        diff.objects.push(ObjectDiff {
            kind: object.kind.clone(),
            name: object.name.clone(),
            id: object.uuid.clone(),
            file_name: object.rel.clone(),
            op: ObjectOp::Changed,
            changes: Vec::new(),
            before_element: before.map(|object| object.element.clone()),
            after_element: after.map(|object| object.element.clone()),
            order_changed: false,
            placeholder: false,
            expanded: false,
        });
        present.insert(object.name.clone());
    }
}

/// The platform prints the owner header above a changed child even when the
/// owner's own descriptor is unchanged (`Обработка.X` > `.Форма.Y`). Add the
/// missing containers so `build_report` nests the objects as the platform does.
pub fn add_missing_ancestors(
    diff: &mut TreeDiff,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
) {
    let mut present = diff
        .objects
        .iter()
        .map(|object| object.name.clone())
        .collect::<BTreeSet<_>>();
    let old_by_name = old
        .objects
        .values()
        .map(|object| (object.name.as_str(), object))
        .collect::<BTreeMap<_, _>>();
    let new_by_name = new
        .objects
        .values()
        .map(|object| (object.name.as_str(), object))
        .collect::<BTreeMap<_, _>>();
    let mut additions = Vec::new();
    for object in &diff.objects {
        let segments = object.name.split('.').collect::<Vec<_>>();
        for take in (2..segments.len()).step_by(2) {
            let ancestor = segments[..take].join(".");
            if present.contains(&ancestor) {
                continue;
            }
            let Some(container) = new_by_name
                .get(ancestor.as_str())
                .copied()
                .or_else(|| old_by_name.get(ancestor.as_str()).copied())
            else {
                continue;
            };
            additions.push(ObjectDiff {
                kind: container.kind.clone(),
                name: container.name.clone(),
                id: container.uuid.clone(),
                file_name: container.rel.clone(),
                op: ObjectOp::Changed,
                changes: Vec::new(),
                before_element: Some(container.element.clone()),
                after_element: Some(container.element.clone()),
                order_changed: false,
                placeholder: true,
                expanded: false,
            });
            present.insert(ancestor);
        }
    }
    diff.objects.extend(additions);
    // Ancestors are shallower than the objects that need them; a stable
    // depth sort keeps every sibling in the order the configuration has.
    diff.objects
        .sort_by_key(|object| object.name.matches('.').count());
}

/// Drops a form's module body in `Brief` when the same form also has a
/// layout body: the platform prints both as one `Форма` line.
pub fn merge_brief_form_bodies(
    bodies: Vec<(BodyNode, PropertyNode)>,
) -> Vec<(BodyNode, PropertyNode)> {
    let layouts = bodies
        .iter()
        .filter(|(body, _)| body.role == "FormLayout")
        .map(|(body, _)| (body.object.clone(), body.uuid.clone()))
        .collect::<HashSet<_>>();
    bodies
        .into_iter()
        .filter(|(body, _)| {
            body.role != "Module" || !layouts.contains(&(body.object.clone(), body.uuid.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Status;
    use ibcmd_apply_check::apply_check::{
        ConfigurationObjects, Element, ObjectDiff, ObjectOp, TreeDiff, TreeObject,
    };

    fn object(name: &str, uuid: &str) -> TreeObject {
        let mut object = TreeObject::named(name.to_owned(), name.to_owned(), Element::default());
        object.uuid = uuid.to_owned();
        object.kind = name.split('.').next().unwrap_or_default().to_owned();
        object
    }

    fn source(objects: &[TreeObject]) -> ConfigurationObjects {
        let mut source = ConfigurationObjects::default();
        for object in objects {
            source.order.push(object.uuid.clone());
            source.objects.insert(object.rel.clone(), object.clone());
        }
        source
    }

    fn empty_diff() -> TreeDiff {
        TreeDiff {
            objects: Vec::new(),
            unreadable: Vec::new(),
        }
    }

    fn property(name: &str) -> PropertyNode {
        PropertyNode {
            name: name.to_owned(),
            change: None,
            variants: Vec::new(),
            children: Vec::new(),
            inline: None,
            body_text: None,
        }
    }

    fn body(object: &str, uuid: &str, role: &str) -> BodyNode {
        BodyNode {
            object: object.to_owned(),
            uuid: uuid.to_owned(),
            role: role.to_owned(),
            status: Status::Changed,
            files: Vec::new(),
        }
    }

    #[test]
    fn a_body_only_object_gets_a_report_header() {
        let item = object("Catalog.Missing", "cccccccc-0000-4000-8000-000000000001");
        let new = source(std::slice::from_ref(&item));
        let old = ConfigurationObjects::default();
        let mut changed = empty_diff();
        add_body_only_objects(
            &mut changed,
            &old,
            &new,
            &[body("Catalog.Missing", &item.uuid, "ObjectModule")],
        );
        assert_eq!(changed.objects.len(), 1);
        assert_eq!(changed.objects[0].name, "Catalog.Missing");
    }

    #[test]
    fn a_changed_child_gets_its_owner_header() {
        let owner = object("Catalog.X", "dddddddd-0000-4000-8000-000000000001");
        let child = object(
            "Catalog.X.Attribute.Y",
            "eeeeeeee-0000-4000-8000-000000000001",
        );
        let new = source(&[owner, child.clone()]);
        let mut changed = TreeDiff {
            objects: vec![ObjectDiff {
                kind: "Attribute".to_owned(),
                name: child.name.clone(),
                id: child.uuid.clone(),
                file_name: child.rel.clone(),
                op: ObjectOp::Changed,
                changes: Vec::new(),
                before_element: Some(child.element.clone()),
                after_element: Some(child.element.clone()),
                order_changed: false,
                placeholder: false,
                expanded: false,
            }],
            unreadable: Vec::new(),
        };
        add_missing_ancestors(&mut changed, &new, &new);
        assert!(
            changed
                .objects
                .iter()
                .any(|object| object.name == "Catalog.X" && object.placeholder)
        );
    }

    #[test]
    fn brief_merges_a_form_s_module_into_its_layout_line() {
        let merged = merge_brief_form_bodies(vec![
            (
                body(
                    "Catalog.X.Form.F",
                    "ffffffff-0000-4000-8000-000000000001",
                    "Module",
                ),
                property("Модуль"),
            ),
            (
                body(
                    "Catalog.X.Form.F",
                    "ffffffff-0000-4000-8000-000000000001",
                    "FormLayout",
                ),
                property("Форма"),
            ),
        ]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].0.role, "FormLayout");
    }

    #[test]
    fn a_form_without_a_layout_keeps_its_module() {
        let kept = merge_brief_form_bodies(vec![(
            body(
                "Catalog.X.Form.F",
                "ffffffff-0000-4000-8000-000000000002",
                "Module",
            ),
            property("Модуль"),
        )]);
        assert_eq!(kept.len(), 1);
    }
}

/// The platform's `-Objects` list, as data: full names and the
/// `includeChildObjects` flag. The XML file itself is read by the caller, so
/// the library needs no XML reader.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ObjectSelection {
    entries: Vec<(String, bool)>,
}

impl ObjectSelection {
    pub fn new(entries: Vec<(String, bool)>) -> Self {
        Self { entries }
    }

    /// Whether the list names this localised full name, either directly or
    /// through an owner's `includeChildObjects`.
    pub fn contains(&self, localized: &str) -> bool {
        self.entries.iter().any(|(full, children)| {
            localized == full || (*children && localized.starts_with(&format!("{full}.")))
        })
    }

    /// Whether the list names the configuration itself: only then does the
    /// platform print its header above the listed objects.
    pub fn includes_configuration(&self, kinds: &dyn crate::Labels) -> bool {
        let configuration = kinds.kind("Configuration");
        self.entries.iter().any(|(full, _)| full == configuration)
    }
}

/// What the caller asks the report builder for.
pub struct BuildOptions<'a> {
    /// The `-Objects` list, when the report covers selected objects only.
    pub selection: Option<&'a ObjectSelection>,
    pub report_type: crate::text::ReportType,
    /// Whether the sources carry bodies to diff.
    pub bodies: bool,
    pub mapping: ibcmd_apply_check::apply_check::MappingRule,
    /// The report's side pairing: `main-file` resolves values that only exist
    /// against the main configuration (`UnfilledParentValue`).
    pub sides_main_file: bool,
}

/// A service's first added child (`Operation_1`, `URLTemplate_1`,
/// `Parameter_1`, `Method_1`) is not printed by the platform; a numbered
/// second child (`..._12`) is.
fn drop_platform_invisible_children(diff: &mut TreeDiff) {
    for object in &mut diff.objects {
        if !matches!(object.kind.as_str(), "WebService" | "HTTPService") {
            continue;
        }
        let before = object.before_element.as_ref();
        object.changes.retain(|change| {
            if change.op != ChangeOp::Added {
                return true;
            }
            // An added child's path ends with the child itself; its parent is
            // the collection the platform compares.
            let Some((child, parent_path)) = change.path.split_last() else {
                return true;
            };
            let Some(parent) = element_at(before, parent_path) else {
                return true;
            };
            // The platform does not report a member added to a collection
            // that was empty: only an addition beside an existing member of
            // the same kind is printed.
            parent
                .children
                .iter()
                .any(|sibling| sibling.name == child.name)
        });
    }
}

/// The element at a change path below `element`: kind segments by name, name
/// segments by the child's `Properties/Name`.
fn element_at<'a>(
    element: Option<&'a Element>,
    path: &[ibcmd_apply_check::apply_check::Seg],
) -> Option<&'a Element> {
    let mut node = element?;
    for segment in path {
        node = node.children.iter().find(|child| {
            child.name == segment.name
                && segment.label.as_deref().is_none_or(|label| {
                    child
                        .path(&["Properties", "Name"])
                        .map(|name| name.text.trim() == label)
                        .unwrap_or(false)
                })
        })?;
    }
    Some(node)
}

/// The report of two sources: the descriptor diff, the object order, the
/// bodies and the `-Objects` list, assembled the way the platform prints it.
pub fn build_report_for(
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &crate::text::Texts,
    options: &BuildOptions<'_>,
) -> crate::Report {
    use crate::{Labels, ReportVocabulary};

    let selection = options.selection;
    let report_code = if texts.language == crate::values::Language::English {
        "en"
    } else {
        "ru"
    };
    // Metadata kind names follow the platform's rule (8.5: the report's
    // language, 8.3: the configuration's); property names follow the
    // report's.
    let kinds: &dyn Labels = if crate::kinds_are_english(old, report_code) {
        &crate::English
    } else {
        &crate::Russian
    };
    let properties: &dyn Labels = if texts.language == crate::values::Language::English {
        &crate::English
    } else {
        &crate::Russian
    };
    // The names inside a value follow the report on 8.5 and the configuration
    // on 8.3.27; `None` is the current release (8.5).
    let content_language = if texts
        .platform_compatibility
        .is_none_or(|release| release >= 80_500)
    {
        texts.language
    } else {
        kinds.language()
    };
    let vocabulary = ReportVocabulary {
        kinds,
        properties,
        content_language,
    };
    let keep = |name: &str| {
        selection.is_none_or(|selection| selection.contains(&localized_name(name, kinds)))
    };
    let brief = options.report_type == crate::text::ReportType::Brief;
    let mut bodies = if options.bodies {
        crate::diff_bodies(old, new)
            .into_iter()
            .filter(|body| keep(&body.object))
            .filter_map(|body| {
                crate::render::render_body(&body, old, new, texts, &vocabulary, brief)
                    .map(|text| (body, text))
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    // In `Brief` the platform names a form's change once: `Форма` stands for
    // the module, the layout, or both. Keep the layout body (a single line)
    // and drop the module one when the same form has both.
    let mut bodies = if brief {
        merge_brief_form_bodies(bodies)
    } else {
        bodies
    };
    let mut body_nodes = bodies
        .iter()
        .map(|(body, _)| body.clone())
        .collect::<Vec<_>>();
    let body_name_set = body_nodes
        .iter()
        .map(|body| body.object.clone())
        .collect::<std::collections::BTreeSet<_>>();
    let mut diff = ibcmd_apply_check::apply_check::diff_objects_by(old, new, options.mapping);
    if options.mapping == ibcmd_apply_check::apply_check::MappingRule::ByObjectIds {
        crate::add_mapping_reference_changes(old, new, &mut diff);
    }
    drop_platform_invisible_children(&mut diff);
    crate::expand_inline_children(&mut diff);
    diff.objects.retain(|object| keep(&object.name));
    if options.bodies {
        // The platform prints a template whose type changed as the type group
        // alone (`***Тип макетов различается`), without the layout body.
        let type_changed = diff
            .objects
            .iter()
            .filter(|object| {
                object.changes.iter().any(|change| {
                    change
                        .path
                        .iter()
                        .any(|segment| segment.name == "TemplateType")
                })
            })
            .map(|object| object.name.clone())
            .collect::<std::collections::BTreeSet<_>>();
        if !type_changed.is_empty() {
            bodies.retain(|(body, _)| {
                !(body.role == "Template" && type_changed.contains(&body.object))
            });
            body_nodes
                .retain(|body| !(body.role == "Template" && type_changed.contains(&body.object)));
        }
        add_body_only_objects(&mut diff, old, new, &body_nodes);
    }
    add_missing_ancestors(&mut diff, old, new);
    crate::order::add_order_changes(&mut diff, old, new, &body_nodes);
    // The order pass adds unchanged objects of the first configuration and
    // knows nothing of the object list: keep only what the list names and the
    // ancestor headers a selected child needs.
    if selection.is_some() {
        retain_selected(&mut diff, &keep);
    }
    // The platform prints objects of one kind in the configuration's own
    // order, not alphabetically. Sort last: a parent added for a changed
    // child takes its ranked place too.
    crate::order::sort_by_configuration_order(&mut diff, old, new);
    let mut report =
        crate::build_report_with_sides(&diff, &vocabulary, options.sides_main_file, &body_name_set);
    // The platform prints the configuration's own name even when its root
    // descriptor did not change; the diff alone does not carry it.
    if let Some(name) = crate::configuration_name(old) {
        report.root = Some((vocabulary.kind("Configuration").to_owned(), name));
    }
    report.nested = selection.is_none();
    // A list that leaves the configuration itself out has no header above
    // the listed objects; one that names it keeps the header, as the
    // platform does.
    report.root_header = selection.is_none_or(|selection| selection.includes_configuration(kinds));
    if options.bodies {
        report.bodies = body_nodes;
        crate::render::attach_body_text(&mut report, &bodies);
        // A body's root property belongs at the place its tag has in the
        // configuration element, not after the properties it was appended to.
        crate::sort_configuration_properties(&mut report, &diff, &vocabulary);
    }
    report
}

/// The localised full name of a canonical one, kind by kind.
pub fn localized_name(canonical: &str, labels: &dyn crate::Labels) -> String {
    let mut out = Vec::new();
    for (index, segment) in canonical.split('.').enumerate() {
        if index % 2 == 0 {
            out.push(labels.kind(segment).to_owned());
        } else {
            out.push(segment.to_owned());
        }
    }
    out.join(".")
}

/// Keeps the selected objects and the placeholder ancestors a selected child
/// needs.
fn retain_selected(diff: &mut TreeDiff, keep: &dyn Fn(&str) -> bool) {
    let selected = diff
        .objects
        .iter()
        .filter(|object| keep(&object.name))
        .map(|object| object.name.clone())
        .collect::<Vec<_>>();
    diff.objects.retain(|object| {
        keep(&object.name)
            || (object.placeholder
                && selected.iter().any(|name| {
                    name.len() > object.name.len()
                        && name.starts_with(&object.name)
                        && name.as_bytes()[object.name.len()] == b'.'
                }))
    });
}

#[cfg(test)]
mod selection_tests {
    use super::*;
    use ibcmd_apply_check::apply_check::{
        Element, MappingRule, ObjectDiff, ObjectOp, TreeObject, diff_objects_by,
    };

    use crate::Russian;

    fn catalog(name: &str) -> TreeObject {
        let mut element = Element {
            name: "Catalog".to_owned(),
            ..Element::default()
        };
        element
            .attrs
            .push(("uuid".to_owned(), format!("uuid-{name}")));
        TreeObject::named(name.to_owned(), name.to_owned(), element)
    }

    fn objects(names: &[&str]) -> ConfigurationObjects {
        let mut objects = ConfigurationObjects::default();
        for name in names {
            let object = catalog(name);
            objects.order.push(object.uuid.clone());
            objects.objects.insert((*name).to_owned(), object);
        }
        objects
    }

    #[test]
    fn an_object_list_drops_unselected_order_changes() {
        let old = objects(&["Catalog.A", "Catalog.B"]);
        let new = objects(&["Catalog.B", "Catalog.A"]);
        let mut diff = diff_objects_by(&old, &new, MappingRule::ByObjectIds);
        assert!(diff.objects.is_empty());
        crate::order::add_order_changes(&mut diff, &old, &new, &[]);
        assert_eq!(diff.objects.len(), 2);
        let keep = |name: &str| name == "Catalog.A";
        retain_selected(&mut diff, &keep);
        assert_eq!(
            diff.objects
                .iter()
                .map(|object| object.name.as_str())
                .collect::<Vec<_>>(),
            ["Catalog.A"]
        );
    }

    #[test]
    fn a_selected_child_keeps_its_ancestor_header() {
        let old = objects(&["Catalog.C"]);
        let new = objects(&["Catalog.C"]);
        let form = ObjectDiff {
            kind: "Form".to_owned(),
            name: "Catalog.C.Form.F".to_owned(),
            id: "uuid-form".to_owned(),
            file_name: "Catalog.C.Form.F".to_owned(),
            op: ObjectOp::Changed,
            changes: Vec::new(),
            before_element: None,
            after_element: None,
            order_changed: false,
            placeholder: false,
            expanded: false,
        };
        let mut diff = TreeDiff {
            objects: vec![form],
            unreadable: Vec::new(),
        };
        add_missing_ancestors(&mut diff, &old, &new);
        assert!(
            diff.objects
                .iter()
                .any(|object| object.name == "Catalog.C" && object.placeholder)
        );
        let keep = |name: &str| name == "Catalog.C.Form.F";
        retain_selected(&mut diff, &keep);
        assert!(
            diff.objects
                .iter()
                .any(|object| object.name == "Catalog.C" && object.placeholder)
        );
        assert_eq!(diff.objects.len(), 2);
    }

    #[test]
    fn a_list_with_the_configuration_keeps_the_header() {
        let configuration = ObjectSelection::new(vec![("Конфигурация".to_owned(), false)]);
        assert!(configuration.includes_configuration(&Russian));
        let only_catalog = ObjectSelection::new(vec![("Справочник.A".to_owned(), true)]);
        assert!(!only_catalog.includes_configuration(&Russian));
    }
}
