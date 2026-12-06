//! Body differences: the `Ext` files of two sources, by object and role.
//!
//! A body is not part of a descriptor, so `tree_diff` never sees it. The
//! report of a source that was loaded with bodies ([`ConfigurationObjects`])
//! carries this list beside the descriptor objects; the platform's exact
//! body rendering is a later step, so the list names the changed role and
//! files instead of reproducing its line diff.

use std::collections::{BTreeMap, BTreeSet};

use ibcmd_apply_check::apply_check::{ConfigurationObjects, TreeObject};
use serde::Serialize;

use crate::report::Status;

/// One file of a changed body (`ObjectModule.bsl`, `Help/ru.html`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyFileNode {
    /// The path relative to the object's `Ext` folder.
    pub path: String,
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_len: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second_len: Option<usize>,
}

/// One body role of one object (`ObjectModule`, `Help`, `Rights`, ...).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyNode {
    /// The object's canonical name (`Catalog.X`).
    pub object: String,
    /// The object's descriptor uuid, the pairing key.
    pub uuid: String,
    /// The role: the first component of the `Ext` path, without extension.
    pub role: String,
    pub status: Status,
    pub files: Vec<BodyFileNode>,
}

/// The role a file under `Ext` belongs to: `ObjectModule.bsl` ->
/// `ObjectModule`, `Help/ru.html` -> `Help`.
fn role_of(path: &str) -> String {
    let first = path.split('/').next().unwrap_or(path);
    first.split('.').next().unwrap_or(first).to_owned()
}

fn object_by_uuid(objects: &ConfigurationObjects) -> BTreeMap<&str, &TreeObject> {
    objects
        .objects
        .values()
        .map(|object| (object.uuid.as_str(), object))
        .collect()
}

fn files_of<'a>(object: Option<&'a TreeObject>, role: &str) -> BTreeMap<&'a str, &'a [u8]> {
    let Some(object) = object else {
        return BTreeMap::new();
    };
    object
        .ext
        .iter()
        .filter(|(path, _)| role_of(path) == role)
        .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
        .collect()
}

fn role_names(old: Option<&TreeObject>, new: Option<&TreeObject>) -> BTreeSet<String> {
    old.into_iter()
        .chain(new)
        .flat_map(|object| object.ext.keys().map(|path| role_of(path)))
        .collect()
}

/// The changed bodies of two sources, paired by the object's `uuid`.
///
/// A source loaded without bodies (`ext` empty on both sides) yields an
/// empty list, so the descriptor-only comparison is unchanged.
pub fn diff_bodies(old: &ConfigurationObjects, new: &ConfigurationObjects) -> Vec<BodyNode> {
    let old_by_uuid = object_by_uuid(old);
    let new_by_uuid = object_by_uuid(new);
    let uuids = old_by_uuid
        .keys()
        .chain(new_by_uuid.keys())
        .copied()
        .collect::<BTreeSet<_>>();
    let mut out = Vec::new();
    for uuid in uuids {
        let before = old_by_uuid.get(uuid).copied();
        let after = new_by_uuid.get(uuid).copied();
        // A one-sided object has no body to diff: the platform prints its
        // header and added children, but no module or template text.
        let (Some(before), Some(after)) = (before, after) else {
            continue;
        };
        push_body_nodes(uuid, before, after, &mut out);
    }
    // The configuration root is unique: two unrelated configurations carry
    // different root uuids, and their root bodies still pair by kind.
    let old_root = old
        .objects
        .values()
        .find(|object| object.kind == "Configuration");
    let new_root = new
        .objects
        .values()
        .find(|object| object.kind == "Configuration");
    if let (Some(before), Some(after)) = (old_root, new_root)
        && before.uuid != after.uuid
    {
        push_body_nodes(&before.uuid, before, after, &mut out);
    }
    out.sort_by(|left, right| {
        left.object
            .cmp(&right.object)
            .then_with(|| left.role.cmp(&right.role))
    });
    out
}

/// The body roles whose files differ between two paired objects.
fn push_body_nodes(uuid: &str, before: &TreeObject, after: &TreeObject, out: &mut Vec<BodyNode>) {
    // A renamed object keeps the first side's name, the same identity
    // `diff_objects` reports it under.
    let name = before.name.clone();
    for role in role_names(Some(before), Some(after)) {
        let old_files = files_of(Some(before), &role);
        let new_files = files_of(Some(after), &role);
        let paths = old_files
            .keys()
            .chain(new_files.keys())
            .copied()
            .collect::<BTreeSet<_>>();
        let mut files = Vec::new();
        let mut first_only = true;
        let mut second_only = true;
        for path in paths {
            let old_bytes = old_files.get(path).copied();
            let new_bytes = new_files.get(path).copied();
            let status = match (old_bytes, new_bytes) {
                (Some(old), Some(new)) if old == new => continue,
                (Some(_), Some(_)) => {
                    first_only = false;
                    second_only = false;
                    Status::Changed
                }
                (Some(_), None) => {
                    second_only = false;
                    Status::FirstOnly
                }
                (None, Some(_)) => {
                    first_only = false;
                    Status::SecondOnly
                }
                (None, None) => continue,
            };
            files.push(BodyFileNode {
                path: path.to_owned(),
                status,
                first_len: old_bytes.map(<[u8]>::len),
                second_len: new_bytes.map(<[u8]>::len),
            });
        }
        if files.is_empty() {
            continue;
        }
        let status = if first_only {
            Status::FirstOnly
        } else if second_only {
            Status::SecondOnly
        } else {
            Status::Changed
        };
        out.push(BodyNode {
            object: name.clone(),
            uuid: uuid.to_owned(),
            role,
            status,
            files,
        });
    }
}
