//! The configuration's own order, and the order changes the platform prints.
//!
//! The platform reports the objects of one kind in the order the configuration
//! lists them, not alphabetically; within one owner it lists the children by
//! kind in the order the object kind declares. Both rules live here so the
//! command line only wires sources to the report.

use std::collections::{HashMap, HashSet};

use ibcmd_apply_check::apply_check::{
    ConfigurationObjects, ObjectDiff, ObjectOp, TreeDiff, TreeObject, child_kinds,
};

use crate::BodyNode;

/// `uuid -> object` for the descriptors of one source.
pub fn by_uuid(objects: &ConfigurationObjects) -> HashMap<&str, &TreeObject> {
    objects
        .objects
        .values()
        .map(|object| (object.uuid.as_str(), object))
        .collect()
}

/// Orders the diff by the configuration's own order: the platform reports
/// the objects of one kind in the order the configuration lists them, not
/// alphabetically. Objects the first configuration lacks take their place
/// from the second one, after the first one's objects.
pub fn sort_by_configuration_order(
    diff: &mut TreeDiff,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
) {
    if old.order.is_empty() && new.order.is_empty() {
        return;
    }
    // Rank by full name (a renamed object keeps the first side's name) and by
    // uuid (an inline child has no row of its own to name it).
    let old_by_uuid = by_uuid(old);
    let new_by_uuid = by_uuid(new);
    let mut by_name = HashMap::<&str, usize>::new();
    let mut by_uuid_rank = HashMap::<&str, usize>::new();
    for (index, uuid) in old.order.iter().enumerate() {
        by_uuid_rank.insert(uuid.as_str(), index);
        if let Some(object) = old_by_uuid.get(uuid.as_str()) {
            by_name.insert(object.name.as_str(), index);
        }
    }
    let first_missing = old.order.len();
    for (index, uuid) in new.order.iter().enumerate() {
        let rank = first_missing + index;
        by_uuid_rank.entry(uuid.as_str()).or_insert(rank);
        if let Some(object) = new_by_uuid.get(uuid.as_str()) {
            by_name.entry(object.name.as_str()).or_insert(rank);
        }
    }
    let rank_of = |object: &ObjectDiff| {
        by_name
            .get(object.name.as_str())
            .or_else(|| by_uuid_rank.get(object.id.as_str()))
            .copied()
            .unwrap_or(usize::MAX)
    };
    // Within one owner the platform lists the children by kind in the order
    // the object kind declares (`Document`: attributes, forms, tabular
    // sections, ...), not by the order the stored row happens to keep them.
    let mut kinds_by_name = HashMap::<&str, &str>::new();
    for object in old.objects.values().chain(new.objects.values()) {
        kinds_by_name.insert(object.name.as_str(), object.kind.as_str());
    }
    let kind_rank_of = |object: &ObjectDiff| {
        let owner = parent_name(&object.name);
        kinds_by_name
            .get(owner.as_str())
            .and_then(|owner_kind| child_kinds(owner_kind))
            .and_then(|kinds| kinds.iter().position(|kind| *kind == object.kind))
            .unwrap_or(usize::MAX)
    };
    diff.objects.sort_by(|left, right| {
        // A stable sort only: unranked inline children keep their document
        // order instead of falling back to the alphabet.
        kind_rank_of(left)
            .cmp(&kind_rank_of(right))
            .then_with(|| rank_of(left).cmp(&rank_of(right)))
    });
}

/// Adds the objects whose position among their siblings changed: the
/// platform prints their header and `^Порядок объекта изменен` even when the
/// object itself is unchanged.
pub fn add_order_changes(
    diff: &mut TreeDiff,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    body_only: &[BodyNode],
) {
    let (old_positions, new_positions) = sibling_positions(old, new);
    if old_positions.is_empty() || new_positions.is_empty() {
        return;
    }
    // A body-only object's model is unchanged; its position is not the
    // platform's `^Порядок объекта изменен` report.
    let body_names = body_only
        .iter()
        .map(|body| body.object.as_str())
        .collect::<HashSet<_>>();
    for object in &mut diff.objects {
        if body_names.contains(object.name.as_str()) {
            continue;
        }
        if let (Some(before), Some(after)) =
            (old_positions.get(&object.id), new_positions.get(&object.id))
            && before != after
        {
            object.order_changed = true;
        }
    }
    let present = diff
        .objects
        .iter()
        .map(|object| object.id.clone())
        .collect::<HashSet<_>>();
    let old_by_uuid = by_uuid(old);
    let new_by_uuid = by_uuid(new);
    let mut additions = Vec::new();
    for (uuid, before) in &old_positions {
        let Some(after) = new_positions.get(uuid) else {
            continue;
        };
        if before == after || present.contains(uuid) {
            continue;
        }
        let Some(object) = old_by_uuid
            .get(uuid.as_str())
            .or_else(|| new_by_uuid.get(uuid.as_str()))
        else {
            continue;
        };
        if body_names.contains(object.name.as_str()) {
            continue;
        }
        additions.push(ObjectDiff {
            kind: object.kind.clone(),
            name: object.name.clone(),
            id: uuid.clone(),
            file_name: object.rel.clone(),
            op: ObjectOp::Changed,
            changes: Vec::new(),
            before_element: Some(object.element.clone()),
            after_element: Some(object.element.clone()),
            order_changed: true,
            placeholder: false,
            expanded: false,
        });
    }
    diff.objects.extend(additions);
}

/// Each object's position among the siblings both configurations share. An
/// added or removed object shifts the others but changes no order; only the
/// common objects' sequence is compared.
fn sibling_positions(
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
) -> (HashMap<String, usize>, HashMap<String, usize>) {
    let old_children = group_by_parent(old);
    let new_children = group_by_parent(new);
    let mut old_positions = HashMap::new();
    let mut new_positions = HashMap::new();
    for (parent, old_list) in &old_children {
        let Some(new_list) = new_children.get(parent) else {
            continue;
        };
        let old_set = old_list.iter().map(String::as_str).collect::<HashSet<_>>();
        let new_set = new_list.iter().map(String::as_str).collect::<HashSet<_>>();
        for (index, uuid) in old_list
            .iter()
            .filter(|uuid| new_set.contains(uuid.as_str()))
            .enumerate()
        {
            old_positions.insert(uuid.clone(), index);
        }
        for (index, uuid) in new_list
            .iter()
            .filter(|uuid| old_set.contains(uuid.as_str()))
            .enumerate()
        {
            new_positions.insert(uuid.clone(), index);
        }
    }
    (old_positions, new_positions)
}

/// The objects of every parent, in the configuration's order.
fn group_by_parent(objects: &ConfigurationObjects) -> HashMap<String, Vec<String>> {
    let by_uuid = by_uuid(objects);
    let mut out = HashMap::<String, Vec<String>>::new();
    for uuid in &objects.order {
        let Some(object) = by_uuid.get(uuid.as_str()) else {
            continue;
        };
        out.entry(parent_name(&object.name))
            .or_default()
            .push(uuid.clone());
    }
    out
}

/// `Catalog.X.Attribute.Y` -> `Catalog.X`; a top-level object has no parent.
fn parent_name(name: &str) -> String {
    let segments = name.split('.').collect::<Vec<_>>();
    if segments.len() <= 2 {
        return String::new();
    }
    segments[..segments.len() - 2].join(".")
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn diff(objects: &[TreeObject]) -> TreeDiff {
        TreeDiff {
            objects: objects
                .iter()
                .map(|object| ObjectDiff {
                    kind: object.kind.clone(),
                    name: object.name.clone(),
                    id: object.uuid.clone(),
                    file_name: object.rel.clone(),
                    op: ObjectOp::Changed,
                    changes: Vec::new(),
                    before_element: Some(object.element.clone()),
                    after_element: Some(object.element.clone()),
                    order_changed: false,
                    placeholder: false,
                    expanded: false,
                })
                .collect(),
            unreadable: Vec::new(),
        }
    }

    #[test]
    fn a_parent_is_its_owner_s_full_name() {
        assert_eq!(parent_name("Catalog.X"), "");
        assert_eq!(parent_name("Catalog.X.Attribute.Y"), "Catalog.X");
        assert_eq!(
            parent_name("Catalog.X.TabularSection.T.Attribute.C"),
            "Catalog.X.TabularSection.T"
        );
    }

    #[test]
    fn swapped_siblings_are_marked_as_reordered() {
        let a = object(
            "Catalog.A.Attribute.One",
            "aaaaaaaa-0000-4000-8000-000000000001",
        );
        let b = object(
            "Catalog.A.Attribute.Two",
            "bbbbbbbb-0000-4000-8000-000000000001",
        );
        let old = source(&[a.clone(), b.clone()]);
        let mut new = source(&[b.clone(), a.clone()]);
        new.order = vec![b.uuid.clone(), a.uuid.clone()];
        let mut changed = diff(&[a, b]);
        add_order_changes(&mut changed, &old, &new, &[]);
        assert!(changed.objects.iter().all(|object| object.order_changed));
    }

    #[test]
    fn a_removed_sibling_changes_no_order() {
        let a = object(
            "Catalog.A.Attribute.One",
            "aaaaaaaa-0000-4000-8000-000000000002",
        );
        let b = object(
            "Catalog.A.Attribute.Two",
            "bbbbbbbb-0000-4000-8000-000000000002",
        );
        let old = source(&[a.clone(), b.clone()]);
        let new = source(std::slice::from_ref(&a));
        let mut changed = diff(&[a]);
        add_order_changes(&mut changed, &old, &new, &[]);
        assert!(changed.objects.iter().all(|object| !object.order_changed));
    }
}
