//! Nested object headers for the children a row stores inline.
//!
//! `diff_objects` pairs the objects the metadata model keeps as their own rows
//! (forms, templates, ...). Attributes, tabular sections and commands live in
//! their owner's row, so the tree diff reports them as paths under
//! `ChildObjects`. The platform prints them as ordinary nested object headers
//! (`Обработка.X.Реквизит.Y`), which [`expand_inline_children`] restores.
//!
//! A two-sided object keeps the changes of each child (already relative to the
//! child's element); a one-sided object carries no changes, so its whole
//! subtree is re-added as `Added`/`Removed` children from its element.

use std::collections::{HashMap, HashSet};

use ibcmd_apply_check::apply_check::{Change, ChangeOp, Element, ObjectDiff, ObjectOp, TreeDiff};

/// Child kinds stored inside the owner's row and printed as nested headers.
/// Forms, templates and other kinds with their own rows are excluded: they are
/// already objects in the diff.
const INLINE_KINDS: &[&str] = &[
    "Attribute",
    "TabularSection",
    "Command",
    "AddressingAttribute",
    "AccountingFlag",
    "ExtDimensionAccountingFlag",
    "Dimension",
    "Resource",
    "Column",
    "EnumValue",
    "Function",
    "Field",
    "URLTemplate",
    "Method",
    "Parameter",
    "Operation",
    "IntegrationServiceChannel",
];

/// Turns the `ChildObjects/<Kind>` changes of every object into nested object
/// headers, recursively (a tabular section's attributes become its children).
pub fn expand_inline_children(diff: &mut TreeDiff) {
    // An object that already has a node of its own (a command whose module
    // lives in the tree, for one) is not printed again as its owner's inline
    // child.
    let present = diff
        .objects
        .iter()
        .map(|object| object.name.clone())
        .collect::<HashSet<_>>();
    let mut additions = Vec::new();
    for object in &mut diff.objects {
        expand(object, &present, &mut additions);
    }
    diff.objects.extend(additions);
    // Children keep the owner's document order; only a parent has to precede
    // what it owns, so the stable depth sort leaves siblings in place.
    diff.objects
        .sort_by_key(|object| object.name.matches('.').count());
}

fn expand(object: &mut ObjectDiff, present: &HashSet<String>, out: &mut Vec<ObjectDiff>) {
    match object.op {
        ObjectOp::Changed => split_changes(object, present, out),
        ObjectOp::Added => {
            if let Some(element) = object.after_element.clone() {
                add_children(
                    &object.name,
                    &element,
                    ObjectOp::Added,
                    &object.file_name,
                    present,
                    out,
                );
            }
        }
        ObjectOp::Removed => {
            if let Some(element) = object.before_element.clone() {
                add_children(
                    &object.name,
                    &element,
                    ObjectOp::Removed,
                    &object.file_name,
                    present,
                    out,
                );
            }
        }
    }
}

fn split_changes(object: &mut ObjectDiff, present: &HashSet<String>, out: &mut Vec<ObjectDiff>) {
    // The owner's change list is in document order; keep the children in that
    // order instead of the alphabetic order a map would give.
    let mut order = Vec::<(String, String)>::new();
    let mut groups = HashMap::<(String, String), Vec<Change>>::new();
    for change in &object.changes {
        let Some((kind, name)) = child_of(change) else {
            continue;
        };
        let key = (kind.to_owned(), name.to_owned());
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push(change.clone());
    }
    if groups.is_empty() {
        return;
    }
    object.expanded = true;
    object.changes.retain(|change| child_of(change).is_none());
    for key in order {
        let changes = groups.remove(&key).expect("the key was just collected");
        let (kind, name) = key;
        let added = changes
            .iter()
            .any(|change| change.path.len() == 2 && change.op == ChangeOp::Added);
        let removed = changes
            .iter()
            .any(|change| change.path.len() == 2 && change.op == ChangeOp::Removed);
        let op = if added {
            ObjectOp::Added
        } else if removed {
            ObjectOp::Removed
        } else {
            ObjectOp::Changed
        };
        let before = child_element(object.before_element.as_ref(), &kind, &name);
        let after = child_element(object.after_element.as_ref(), &kind, &name);
        let mut relative = Vec::new();
        if op == ObjectOp::Changed {
            for change in changes {
                if change.path.len() <= 2 {
                    continue;
                }
                let mut change = change;
                change.path.drain(0..2);
                relative.push(change);
            }
        }
        let full = format!("{}.{}.{}", object.name, kind, name);
        if present.contains(&full) {
            continue;
        }
        let mut child = ObjectDiff {
            kind,
            name: full,
            id: before
                .or(after)
                .and_then(|element| element.attr("uuid"))
                .unwrap_or_default()
                .to_owned(),
            file_name: object.file_name.clone(),
            op,
            changes: relative,
            before_element: before.cloned(),
            after_element: after.cloned(),
            order_changed: false,
            placeholder: false,
            expanded: true,
        };
        expand(&mut child, present, out);
        out.push(child);
    }
}

/// A change pinned to an inline child object: its kind and its name.
fn child_of(change: &Change) -> Option<(&str, &str)> {
    let [first, second, ..] = change.path.as_slice() else {
        return None;
    };
    if first.name != "ChildObjects" {
        return None;
    }
    if !INLINE_KINDS.contains(&second.name.as_str()) {
        return None;
    }
    Some((second.name.as_str(), second.label.as_deref()?))
}

fn child_element<'a>(owner: Option<&'a Element>, kind: &str, wanted: &str) -> Option<&'a Element> {
    owner?.child("ChildObjects")?.children.iter().find(|child| {
        child.name == kind
            && child
                .path(&["Properties", "Name"])
                .map(|name| name.text.trim() == wanted)
                .unwrap_or(false)
    })
}

fn add_children(
    parent: &str,
    element: &Element,
    op: ObjectOp,
    file_name: &str,
    present: &HashSet<String>,
    out: &mut Vec<ObjectDiff>,
) {
    let Some(children) = element.child("ChildObjects") else {
        return;
    };
    for child in &children.children {
        let kind = child.name.as_str();
        if !INLINE_KINDS.contains(&kind) {
            continue;
        }
        let Some(name) = child
            .path(&["Properties", "Name"])
            .map(|name| name.text.trim())
            .filter(|name| !name.is_empty())
        else {
            continue;
        };
        let full = format!("{parent}.{kind}.{name}");
        if present.contains(&full) {
            continue;
        }
        // The tabular section's own attributes and columns are its children.
        add_children(&full, child, op, file_name, present, out);
        out.push(ObjectDiff {
            kind: kind.to_owned(),
            name: full,
            id: child.attr("uuid").unwrap_or_default().to_owned(),
            file_name: file_name.to_owned(),
            op,
            changes: Vec::new(),
            before_element: (op == ObjectOp::Removed).then(|| child.clone()),
            after_element: (op == ObjectOp::Added).then(|| child.clone()),
            order_changed: false,
            placeholder: false,
            expanded: true,
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use ibcmd_apply_check::apply_check::Seg;

    fn tag(name: &str) -> Element {
        Element {
            name: name.to_owned(),
            ..Default::default()
        }
    }

    fn child(kind: &str, name: &str) -> Element {
        let mut element = tag(kind);
        let mut properties = tag("Properties");
        let mut name_element = tag("Name");
        name_element.text = name.to_owned();
        properties.children.push(name_element);
        element.children.push(properties);
        element
    }

    fn owner(children: Vec<Element>) -> Element {
        let mut root = tag("DataProcessor");
        let mut child_objects = tag("ChildObjects");
        child_objects.children = children;
        root.children.push(child_objects);
        root
    }

    fn seg(name: &str) -> Seg {
        Seg {
            name: name.to_owned(),
            label: None,
        }
    }

    fn child_seg(kind: &str, name: &str) -> Seg {
        Seg {
            name: kind.to_owned(),
            label: Some(name.to_owned()),
        }
    }

    fn object(name: &str, op: ObjectOp) -> ObjectDiff {
        ObjectDiff {
            kind: "DataProcessor".to_owned(),
            name: name.to_owned(),
            id: "owner".to_owned(),
            file_name: String::new(),
            op,
            changes: Vec::new(),
            before_element: None,
            after_element: None,
            order_changed: false,
            placeholder: false,
            expanded: false,
        }
    }

    fn expand_one(object: ObjectDiff) -> TreeDiff {
        let mut diff = TreeDiff {
            objects: vec![object],
            unreadable: Vec::new(),
        };
        expand_inline_children(&mut diff);
        diff
    }

    #[test]
    fn an_inline_attribute_change_becomes_a_child_object() {
        let before = owner(vec![child("Attribute", "A")]);
        let after = owner(vec![child("Attribute", "A")]);
        let mut object = object("DataProcessor.X", ObjectOp::Changed);
        object.before_element = Some(before);
        object.after_element = Some(after);
        object.changes = vec![Change {
            path: vec![
                child_seg("ChildObjects", ""),
                child_seg("Attribute", "A"),
                seg("Properties"),
                seg("Tooltip"),
            ],
            op: ChangeOp::Modified {
                old: "old".to_owned(),
                new: "new".to_owned(),
            },
        }];
        let diff = expand_one(object);
        let child = diff
            .objects
            .iter()
            .find(|object| object.name == "DataProcessor.X.Attribute.A")
            .expect("the attribute is a child object");
        assert_eq!(child.op, ObjectOp::Changed);
        assert_eq!(child.changes.len(), 1);
        assert_eq!(child.changes[0].path[0].name, "Properties");
        assert!(
            diff.objects
                .iter()
                .find(|object| object.name == "DataProcessor.X")
                .is_some_and(|object| object.changes.is_empty())
        );
    }

    #[test]
    fn a_tabular_sections_attribute_nests_under_the_section() {
        let before = owner(vec![child("TabularSection", "T")]);
        let after = owner(vec![child("TabularSection", "T")]);
        let mut object = object("DataProcessor.X", ObjectOp::Changed);
        object.before_element = Some(before);
        object.after_element = Some(after);
        object.changes = vec![Change {
            path: vec![
                child_seg("ChildObjects", ""),
                child_seg("TabularSection", "T"),
                child_seg("ChildObjects", ""),
                child_seg("Attribute", "C"),
                seg("Properties"),
                seg("Name"),
            ],
            op: ChangeOp::Modified {
                old: "old".to_owned(),
                new: "new".to_owned(),
            },
        }];
        let diff = expand_one(object);
        assert!(
            diff.objects
                .iter()
                .any(|object| object.name == "DataProcessor.X.TabularSection.T")
        );
        assert!(
            diff.objects
                .iter()
                .any(|object| object.name == "DataProcessor.X.TabularSection.T.Attribute.C")
        );
    }

    #[test]
    fn an_added_object_lists_its_inline_children() {
        let mut section = child("TabularSection", "T");
        let mut section_children = tag("ChildObjects");
        section_children.children.push(child("Attribute", "C"));
        section.children.push(section_children);
        let mut object = object("DataProcessor.X", ObjectOp::Added);
        object.after_element = Some(owner(vec![child("Attribute", "A"), section]));
        let diff = expand_one(object);
        let names = diff
            .objects
            .iter()
            .map(|object| object.name.as_str())
            .collect::<Vec<_>>();
        assert!(names.contains(&"DataProcessor.X.Attribute.A"));
        assert!(names.contains(&"DataProcessor.X.TabularSection.T"));
        assert!(names.contains(&"DataProcessor.X.TabularSection.T.Attribute.C"));
    }

    #[test]
    fn a_command_object_is_not_a_second_inline_child() {
        let mut parent = object("DataProcessor.X", ObjectOp::Added);
        parent.after_element = Some(owner(vec![child("Command", "Cmd")]));
        let mut command = object("DataProcessor.X.Command.Cmd", ObjectOp::Added);
        command.kind = "Command".to_owned();
        let mut diff = TreeDiff {
            objects: vec![parent, command],
            unreadable: Vec::new(),
        };
        expand_inline_children(&mut diff);
        assert_eq!(
            diff.objects
                .iter()
                .filter(|object| object.name == "DataProcessor.X.Command.Cmd")
                .count(),
            1
        );
    }
}
