//! The check on two XML source trees: the tree of the configuration as it is
//! (an export of the database) against the tree that would replace it.
//!
//! It shares the descriptor rules with the check on rows. A metadata XML is
//! compared with its counterpart of the other tree by object (its `uuid`),
//! not by file name, so a moved object is one object; the other files
//! (modules, forms, templates, help, pictures, ...) are told apart by where
//! they lie under the object's `Ext` folder.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use rayon::prelude::*;
use walkdir::WalkDir;

use crate::metadata_model::index::kind_of_collection;
use crate::metadata_model::xml::{Element, MetadataXml, parse_element_tree};

use super::check::items_relation;
use super::descriptor::{self, ObjectRef};
use super::model::{Note, ObjectOp, Reason, ReasonClass, Verdict};
use super::roles::{Effect, file_role};
use super::rule_id::RuleId;
use super::tree_diff::Change;

/// A file of a tree.
struct Entry {
    path: PathBuf,
    size: u64,
}

fn list(root: &Path) -> Result<BTreeMap<String, Entry>> {
    if !root.is_dir() {
        bail!("not a directory: {}", root.display());
    }
    let mut out = BTreeMap::new();
    for entry in WalkDir::new(root).follow_links(false) {
        let entry = entry.with_context(|| format!("failed to walk {}", root.display()))?;
        if !entry.file_type().is_file() {
            continue;
        }
        let rel = entry
            .path()
            .strip_prefix(root)
            .unwrap_or(entry.path())
            .to_string_lossy()
            .replace('\\', "/");
        // The dump info is derived from the tree, never a change of its own.
        if rel == "ConfigDumpInfo.xml" {
            continue;
        }
        let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
        out.insert(
            rel,
            Entry {
                path: entry.path().to_path_buf(),
                size,
            },
        );
    }
    Ok(out)
}

/// `Catalogs/X.xml` -> `Catalog.X`; `Catalogs/X/Forms/F.xml` ->
/// `Catalog.X.Form.F`; `Configuration.xml` -> `Configuration`.
pub fn full_name(rel: &str) -> String {
    let stem = rel.strip_suffix(".xml").unwrap_or(rel);
    if stem == "Configuration" {
        return "Configuration".to_string();
    }
    let mut out = Vec::<String>::new();
    for pair in stem.split('/').collect::<Vec<_>>().chunks(2) {
        match pair {
            [folder, name] => {
                out.push(kind_of_collection(folder).unwrap_or(folder).to_string());
                out.push((*name).to_string());
            }
            [single] => out.push((*single).to_string()),
            _ => {}
        }
    }
    out.join(".")
}

fn is_metadata_xml(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(2048)];
    head.windows(b"<MetaDataObject".len())
        .any(|window| window == b"<MetaDataObject")
}

/// One object of a configuration, already brought to the model.
///
/// The same type is produced by every source: an XML tree, a `.cf` and the
/// active configuration of a database. The comparison below sees only this.
#[derive(Debug, Clone)]
pub struct TreeObject {
    /// The object's file in an XML tree, or its canonical name for a source
    /// without files (`Catalogs/X.xml`, `Catalog.X`).
    pub rel: String,
    /// `Catalog.X`, `Catalog.X.Form.F`, `Configuration`.
    pub name: String,
    pub uuid: String,
    pub kind: String,
    pub element: Element,
    /// The object's `Ext` files by path relative to `Ext` (`ObjectModule.bsl`,
    /// `Help/ru.html`, ...). Empty unless the source was asked for bodies; a
    /// descriptor never carries them.
    pub ext: BTreeMap<String, Vec<u8>>,
}

impl TreeObject {
    /// An object whose file path is known: the name comes from the path.
    pub fn from_element(rel: String, element: Element) -> Self {
        let uuid = element
            .attr("uuid")
            .map(str::to_ascii_lowercase)
            .unwrap_or_else(|| rel.clone());
        let name = full_name(&rel);
        Self {
            rel,
            name,
            uuid,
            kind: element.name.clone(),
            element,
            ext: BTreeMap::new(),
        }
    }

    /// An object whose full name the source already knows (`.cf`, a
    /// database): `rel` is only its stable identity in errors.
    pub fn named(rel: String, name: String, element: Element) -> Self {
        let uuid = element
            .attr("uuid")
            .map(str::to_ascii_lowercase)
            .unwrap_or_else(|| rel.clone());
        Self {
            rel,
            name,
            uuid,
            kind: element.name.clone(),
            element,
            ext: BTreeMap::new(),
        }
    }
}

/// The objects one source gives the comparison: the single contract between
/// loading and diffing.
#[derive(Debug, Clone, Default)]
pub struct ConfigurationObjects {
    /// By `rel`, so a source without files still has a stable key.
    pub objects: BTreeMap<String, TreeObject>,
    /// Objects the source could not read, with the reason.
    pub unreadable: Vec<(String, String)>,
    /// The top-level objects in the configuration's own order: the order the
    /// platform compares and reports them in. Empty when the source does not
    /// state it.
    pub order: Vec<String>,
}

/// The platform's `/CompareCfg -MappingRule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MappingRule {
    /// The platform's default: objects are paired by `Kind.Name`.
    #[default]
    ByObjectName,
    /// Objects are paired by the `uuid` of their descriptor.
    ByObjectIds,
}

fn object_key(object: &TreeObject, rule: MappingRule) -> String {
    // The configuration root is unique in a configuration: the platform pairs
    // it even when two unrelated configurations carry different root uuids.
    if object.kind == "Configuration" {
        return "Configuration".to_owned();
    }
    match rule {
        MappingRule::ByObjectName => format!("{}\u{1f}{}", object.kind, object.name),
        MappingRule::ByObjectIds => object.uuid.clone(),
    }
}

fn parse_object(rel: &str, bytes: &[u8]) -> Result<(String, TreeObject)> {
    let doc = MetadataXml::parse(bytes).with_context(|| format!("failed to parse {rel}"))?;
    let element = doc.object()?.clone();
    let object = TreeObject::from_element(rel.to_string(), element);
    Ok((object.uuid.clone(), object))
}

enum Diff {
    Same,
    Changed { old: Vec<u8>, new: Vec<u8> },
    OnlyOld(Vec<u8>),
    OnlyNew(Vec<u8>),
}

fn compare_file(old: Option<&Entry>, new: Option<&Entry>) -> Result<Diff> {
    match (old, new) {
        // The same file on both sides (a tree against itself).
        (Some(old), Some(new)) if old.path == new.path => Ok(Diff::Same),
        (Some(old), Some(new)) => {
            let old_bytes = fs::read(&old.path)
                .with_context(|| format!("failed to read {}", old.path.display()))?;
            if old.size == new.size {
                let new_bytes = fs::read(&new.path)
                    .with_context(|| format!("failed to read {}", new.path.display()))?;
                if old_bytes == new_bytes {
                    return Ok(Diff::Same);
                }
                return Ok(Diff::Changed {
                    old: old_bytes,
                    new: new_bytes,
                });
            }
            let new_bytes = fs::read(&new.path)
                .with_context(|| format!("failed to read {}", new.path.display()))?;
            Ok(Diff::Changed {
                old: old_bytes,
                new: new_bytes,
            })
        }
        (Some(old), None) => {
            Ok(Diff::OnlyOld(fs::read(&old.path).with_context(|| {
                format!("failed to read {}", old.path.display())
            })?))
        }
        (None, Some(new)) => {
            Ok(Diff::OnlyNew(fs::read(&new.path).with_context(|| {
                format!("failed to read {}", new.path.display())
            })?))
        }
        (None, None) => Ok(Diff::Same),
    }
}

/// Compares two trees.
pub fn check_trees(old_root: &Path, new_root: &Path) -> Result<Verdict> {
    let old = list(old_root)?;
    let new = list(new_root)?;
    let mut verdict = Verdict::new("trees");
    verdict.stats.old_files = old.len();
    verdict.stats.new_files = new.len();

    let names = old
        .keys()
        .chain(new.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    let names = names.into_iter().collect::<Vec<_>>();
    let diffs = crate::parallel::install(|| {
        names
            .par_iter()
            .map(|rel| (rel.clone(), compare_file(old.get(rel), new.get(rel))))
            .filter(|(_, diff)| !matches!(diff, Ok(Diff::Same)))
            .collect::<Vec<_>>()
    })?;
    verdict.stats.staged_rows = diffs.len();

    let mut old_only = HashMap::<String, TreeObject>::new();
    let mut new_only = HashMap::<String, TreeObject>::new();
    let mut files = Vec::<(String, Diff)>::new();
    for (rel, diff) in diffs {
        let diff = match diff {
            Ok(diff) => diff,
            Err(error) => {
                verdict.stats.unreadable += 1;
                verdict.push_reason(Reason::step(
                    ReasonClass::Unknown,
                    RuleId::TreeFileUnreadable,
                    &full_name(&rel),
                    &rel,
                    "",
                    &format!("{error:#}"),
                ));
                continue;
            }
        };
        files.push((rel, diff));
    }

    // Descriptors first: the pairs by object, then the objects on one side.
    let mut bodies = Vec::<(String, Diff)>::new();
    for (rel, diff) in files {
        let is_descriptor = rel.ends_with(".xml")
            && match &diff {
                Diff::Changed { old, new } => is_metadata_xml(old) && is_metadata_xml(new),
                Diff::OnlyOld(bytes) | Diff::OnlyNew(bytes) => is_metadata_xml(bytes),
                Diff::Same => false,
            };
        if !is_descriptor {
            bodies.push((rel, diff));
            continue;
        }
        match diff {
            Diff::Changed { old, new } => {
                verdict.stats.descriptors_compared += 1;
                match (parse_object(&rel, &old), parse_object(&rel, &new)) {
                    (Ok((_, before)), Ok((_, after))) => {
                        compare_pair(&rel, &before, &after, &mut verdict)
                    }
                    (Err(error), _) | (_, Err(error)) => unreadable(&rel, &error, &mut verdict),
                }
            }
            Diff::OnlyOld(bytes) => match parse_object(&rel, &bytes) {
                Ok((uuid, object)) => {
                    old_only.insert(uuid, object);
                }
                Err(error) => unreadable(&rel, &error, &mut verdict),
            },
            Diff::OnlyNew(bytes) => match parse_object(&rel, &bytes) {
                Ok((uuid, object)) => {
                    new_only.insert(uuid, object);
                }
                Err(error) => unreadable(&rel, &error, &mut verdict),
            },
            Diff::Same => {}
        }
    }
    // A moved or renamed file is the same object.
    let moved = old_only
        .keys()
        .filter(|uuid| new_only.contains_key(*uuid))
        .cloned()
        .collect::<Vec<_>>();
    for uuid in moved {
        let (Some(before), Some(after)) = (old_only.remove(&uuid), new_only.remove(&uuid)) else {
            continue;
        };
        verdict.stats.descriptors_compared += 1;
        compare_pair(&after.rel, &before, &after, &mut verdict);
    }
    for object in old_only.into_values() {
        verdict.stats.removed_files += 1;
        let name = full_name(&object.rel);
        descriptor::lifecycle(
            &ObjectRef {
                kind: &object.kind,
                name: &name,
                file_name: &object.rel,
                id: &object.uuid,
            },
            false,
            &mut verdict,
        );
    }
    for object in new_only.into_values() {
        verdict.stats.added_files += 1;
        let name = full_name(&object.rel);
        descriptor::lifecycle(
            &ObjectRef {
                kind: &object.kind,
                name: &name,
                file_name: &object.rel,
                id: &object.uuid,
            },
            true,
            &mut verdict,
        );
    }

    // Everything else.
    for (rel, diff) in bodies {
        let what = match &diff {
            Diff::Changed { .. } => "changed",
            Diff::OnlyOld(_) => {
                verdict.stats.removed_files += 1;
                "removed"
            }
            Diff::OnlyNew(_) => {
                verdict.stats.added_files += 1;
                "added"
            }
            Diff::Same => continue,
        };
        let owner = body_owner(&rel);
        match file_role(&rel) {
            Some(role) if role.effect == Effect::Safe => {
                *verdict
                    .stats
                    .body_rows_by_role
                    .entry(role.name.to_string())
                    .or_default() += 1;
            }
            Some(role)
                if role.name == "Content"
                    && matches!(&diff, Diff::Changed { old, new } if content_relation(old, new).is_some()) =>
            {
                verdict.stats.body_rows_compared += 1;
                let change = match &diff {
                    Diff::Changed { old, new } => content_relation(old, new).unwrap_or_default(),
                    _ => "",
                };
                verdict.push_note(Note {
                    object: owner,
                    file_name: rel,
                    property: role.name.to_string(),
                    change: change.to_string(),
                });
            }
            Some(role) => {
                verdict.stats.body_rows_compared += 1;
                let class = if role.effect == Effect::Data {
                    ReasonClass::Data
                } else {
                    ReasonClass::Structure
                };
                let rule = match &diff {
                    Diff::Changed { .. } => RuleId::BodyContentChanged,
                    Diff::OnlyOld(_) => RuleId::BodyRowRemoved,
                    _ => RuleId::BodyRowAdded,
                };
                verdict.push_reason(Reason::step(class, rule, &owner, &rel, role.name, what));
            }
            None => verdict.push_reason(Reason::step(
                ReasonClass::Unknown,
                RuleId::TreeFileUnknown,
                &owner,
                &rel,
                "",
                &format!("{what}: a file the check does not know"),
            )),
        }
    }
    Ok(verdict)
}

/// The items of an exchange plan's `Content.xml` (`Metadata`, `AutoRecord`),
/// order aside; `None` when the file is not one.
#[allow(
    clippy::type_complexity,
    reason = "the two item lists of the file, each a pair of names"
)]
fn content_items(bytes: &[u8]) -> Option<(Vec<(String, String)>, Vec<(String, String)>)> {
    let root = parse_element_tree(bytes).ok()?;
    if root.name != "ExchangePlanContent" {
        return None;
    }
    let mut items = Vec::new();
    for child in &root.children {
        if child.name != "Item" {
            return None;
        }
        items.push((
            child.child_text("Metadata")?.to_string(),
            child.child_text("AutoRecord")?.to_string(),
        ));
    }
    items.sort();
    Some((root.attrs.clone(), items))
}

/// How two `Content.xml` differ when the platform lets it pass (see
/// `check::items_relation`): the same items in another order, or the same
/// objects with other flags of automatic registration.
fn content_relation(old: &[u8], new: &[u8]) -> Option<&'static str> {
    let (old, new) = (content_items(old)?, content_items(new)?);
    if old.0 != new.0 {
        return None;
    }
    items_relation(&old.1, &new.1)
}

fn unreadable(rel: &str, error: &anyhow::Error, verdict: &mut Verdict) {
    verdict.stats.unreadable += 1;
    let name = full_name(rel);
    verdict.push_reason(Reason::step(
        ReasonClass::Unknown,
        RuleId::TreeFileUnreadable,
        &name,
        rel,
        "",
        &format!("{error:#}"),
    ));
    descriptor::unresolved(
        &ObjectRef {
            kind: "",
            name: &name,
            file_name: rel,
            id: rel,
        },
        ObjectOp::Changed,
        verdict,
    );
}

fn compare_pair(rel: &str, before: &TreeObject, after: &TreeObject, verdict: &mut Verdict) {
    let name = full_name(rel);
    if before.kind != after.kind {
        descriptor::kind_changed(
            &ObjectRef {
                kind: &after.kind,
                name: &name,
                file_name: rel,
                id: &after.uuid,
            },
            &before.kind,
            verdict,
        );
        return;
    }
    descriptor::compare(
        &ObjectRef {
            kind: &after.kind,
            name: &name,
            file_name: rel,
            id: &after.uuid,
        },
        &before.element,
        &after.element,
        verdict,
    );
}

/// The object a body file belongs to: the path up to its `Ext` folder.
fn body_owner(rel: &str) -> String {
    let parts = rel.split('/').collect::<Vec<_>>();
    match parts.iter().rposition(|part| *part == "Ext") {
        Some(0) => "Configuration".to_string(),
        Some(index) => full_name(&format!("{}.xml", parts[..index].join("/"))),
        None => rel.to_string(),
    }
}

/// One object's raw differences between two trees: the platform's
/// `/CompareCfg` input before any classification.
#[derive(Debug, Clone)]
pub struct ObjectDiff {
    /// The descriptor's XML element (`Catalog`).
    pub kind: String,
    /// `Catalog.X`, the full name `check_trees` reports too.
    pub name: String,
    /// The descriptor's uuid.
    pub id: String,
    /// The descriptor's file in the tree it was read from.
    pub file_name: String,
    pub op: ObjectOp,
    /// The descriptor's element changes; empty for an added or removed object.
    pub changes: Vec<Change>,
    /// The model on each side, for a report that has to print a structured
    /// property (`Тип`, `Состав`) that leaves alone cannot describe.
    pub before_element: Option<Element>,
    pub after_element: Option<Element>,
    /// The object's position among its siblings changed, even when its own
    /// model did not. The platform prints its header and `^Порядок объекта
    /// изменен` under it.
    pub order_changed: bool,
    /// The object was added only to nest a changed child; it carries no
    /// changes of its own. It disappears when no child remains.
    pub placeholder: bool,
    /// The object was split out of an owner's inline children; its own
    /// changes may all have moved to further child objects.
    pub expanded: bool,
}

/// What `diff_trees` found.
#[derive(Debug, Clone, Default)]
pub struct TreeDiff {
    pub objects: Vec<ObjectDiff>,
    /// The files nobody could read, with the error.
    pub unreadable: Vec<(String, String)>,
}

/// Reads a source tree into the one contract the comparison consumes.
///
/// Where the `Ext` folder of the object in `rel` lies: `Catalogs/X.xml` owns
/// `Catalogs/X/Ext`, the configuration's own `Configuration.xml` owns `Ext`.
fn ext_dir(root: &Path, rel: &str) -> PathBuf {
    if rel == "Configuration.xml" {
        return root.join("Ext");
    }
    let stem = rel.strip_suffix(".xml").unwrap_or(rel);
    root.join(stem).join("Ext")
}

/// The files of one `Ext` folder, by `/`-separated path relative to it.
pub(crate) fn read_ext_files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    if !dir.is_dir() {
        return out;
    }
    for entry in WalkDir::new(dir).follow_links(false) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(_) => continue,
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(relative) = entry.path().strip_prefix(dir) else {
            continue;
        };
        let key = relative.to_string_lossy().replace('\\', "/");
        if let Ok(bytes) = fs::read(entry.path()) {
            out.insert(key, bytes);
        }
    }
    out
}

/// Reads an XML tree. Descriptors only: bodies are not part of the
/// descriptor comparison.
pub fn read_tree_objects(root: &Path) -> Result<ConfigurationObjects> {
    read_tree_objects_with(root, false)
}

/// Reads an XML tree; with `bodies` also reads each object's `Ext` files.
///
/// Only metadata XML is read as descriptors; body files are not part of the
/// descriptor comparison. A file that cannot be read or parsed is kept in
/// `unreadable` instead of failing the whole source.
pub fn read_tree_objects_with(root: &Path, bodies: bool) -> Result<ConfigurationObjects> {
    let entries = list(root)?;
    let mut out = ConfigurationObjects::default();
    let mut seen = HashMap::<String, String>::new();
    for (rel, entry) in entries {
        if !rel.ends_with(".xml") {
            continue;
        }
        let bytes = match fs::read(&entry.path) {
            Ok(bytes) => bytes,
            Err(error) => {
                out.unreadable.push((
                    rel.clone(),
                    format!("failed to read {}: {error}", entry.path.display()),
                ));
                continue;
            }
        };
        if !is_metadata_xml(&bytes) {
            continue;
        }
        match parse_object(&rel, &bytes) {
            Ok((uuid, mut object)) => {
                if let Some(first) = seen.insert(uuid.clone(), rel.clone()) {
                    out.unreadable.push((
                        rel,
                        format!("the same object (uuid {uuid}) is also in {first}"),
                    ));
                    continue;
                }
                if bodies {
                    object.ext = read_ext_files(&ext_dir(root, &rel));
                    super::bodies::add_form_parts(&object.kind, &mut object.ext);
                }
                let commands = if bodies {
                    super::bodies::command_objects(root, &object)
                } else {
                    Vec::new()
                };
                out.objects.insert(rel, object);
                for command in commands {
                    out.objects.insert(command.rel.clone(), command);
                }
            }
            Err(error) => out.unreadable.push((rel, format!("{error:#}"))),
        }
    }
    out.unreadable.sort();
    Ok(out)
}

/// The same tree, read from the files an in-memory export produced instead of
/// a directory: every key is a `/`-separated path below the export's root.
/// Bodies are attached from the same map, so nothing reaches the disk.
pub fn read_tree_objects_from_files(
    files: &BTreeMap<String, Vec<u8>>,
    bodies: bool,
) -> Result<ConfigurationObjects> {
    let mut out = ConfigurationObjects::default();
    let mut seen = HashMap::<String, String>::new();
    for (rel, bytes) in files {
        if !rel.ends_with(".xml") || rel == "ConfigDumpInfo.xml" {
            continue;
        }
        if !is_metadata_xml(bytes) {
            continue;
        }
        match parse_object(rel, bytes) {
            Ok((uuid, mut object)) => {
                if let Some(first) = seen.insert(uuid.clone(), rel.clone()) {
                    out.unreadable.push((
                        rel.clone(),
                        format!("the same object (uuid {uuid}) is also in {first}"),
                    ));
                    continue;
                }
                if bodies {
                    object.ext = ext_files_from_map(files, rel);
                    super::bodies::add_form_parts(&object.kind, &mut object.ext);
                }
                out.objects.insert(rel.clone(), object);
            }
            Err(error) => out.unreadable.push((rel.clone(), format!("{error:#}"))),
        }
    }
    out.unreadable.sort();
    Ok(out)
}

/// The `Ext` prefix of one exported descriptor: `Configuration.xml` keeps its
/// files directly under `Ext/`, every other object under `<stem>/Ext/`.
fn ext_prefix(rel: &str) -> Option<String> {
    if rel == "Configuration.xml" {
        return Some("Ext/".to_owned());
    }
    let stem = rel.strip_suffix(".xml")?;
    Some(format!("{stem}/Ext/"))
}

fn ext_files_from_map(files: &BTreeMap<String, Vec<u8>>, rel: &str) -> BTreeMap<String, Vec<u8>> {
    let Some(prefix) = ext_prefix(rel) else {
        return BTreeMap::new();
    };
    files
        .iter()
        .filter_map(|(path, bytes)| {
            path.strip_prefix(&prefix)
                .map(|key| (key.to_owned(), bytes.clone()))
        })
        .collect()
}

/// Compares two already-loaded sources by `uuid`. The comparison sees no
/// paths, no archives and no database: only [`ConfigurationObjects`].
pub fn diff_objects(old: &ConfigurationObjects, new: &ConfigurationObjects) -> TreeDiff {
    diff_objects_by(old, new, MappingRule::ByObjectIds)
}

/// Compares two already-loaded sources with the platform's mapping rule.
pub fn diff_objects_by(
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    rule: MappingRule,
) -> TreeDiff {
    let mut out = TreeDiff {
        objects: Vec::new(),
        unreadable: old
            .unreadable
            .iter()
            .chain(new.unreadable.iter())
            .cloned()
            .collect(),
    };
    let old_by_key = old
        .objects
        .values()
        .map(|object| (object_key(object, rule), object))
        .collect::<HashMap<_, _>>();
    let new_by_key = new
        .objects
        .values()
        .map(|object| (object_key(object, rule), object))
        .collect::<HashMap<_, _>>();
    let mut old_only = HashMap::<String, TreeObject>::new();
    let mut new_only = HashMap::<String, TreeObject>::new();
    let mut pairs = Vec::<(TreeObject, TreeObject)>::new();
    for (key, before) in &old_by_key {
        match new_by_key.get(key) {
            Some(after) => {
                let changes = if before.kind == after.kind {
                    super::tree_diff::diff(&before.element, &after.element)
                } else {
                    Vec::new()
                };
                // A common object whose model is equal is not a change, even
                // when its file moved.
                if changes.is_empty() && before.kind == after.kind {
                    continue;
                }
                pairs.push(((*before).clone(), (*after).clone()));
            }
            None => {
                old_only.insert(key.clone(), (*before).clone());
            }
        }
    }
    for (key, after) in &new_by_key {
        if !old_by_key.contains_key(key) {
            new_only.insert(key.clone(), (*after).clone());
        }
    }
    for (before, after) in pairs {
        // A renamed object keeps the first side's name, as the platform's
        // comparison does; the pairing is by identity, not by spelling.
        out.objects.push(ObjectDiff {
            kind: before.kind.clone(),
            name: before.name.clone(),
            id: after.uuid.clone(),
            file_name: after.rel.clone(),
            op: ObjectOp::Changed,
            changes: if before.kind == after.kind {
                super::tree_diff::diff(&before.element, &after.element)
            } else {
                Vec::new()
            },
            before_element: Some(before.element),
            after_element: Some(after.element),
            order_changed: false,
            placeholder: false,
            expanded: false,
        });
    }
    for object in old_only.into_values() {
        out.objects.push(ObjectDiff {
            kind: object.kind,
            name: object.name,
            id: object.uuid,
            file_name: object.rel,
            op: ObjectOp::Removed,
            changes: Vec::new(),
            before_element: Some(object.element),
            after_element: None,
            order_changed: false,
            placeholder: false,
            expanded: false,
        });
    }
    for object in new_only.into_values() {
        out.objects.push(ObjectDiff {
            kind: object.kind,
            name: object.name,
            id: object.uuid,
            file_name: object.rel,
            op: ObjectOp::Added,
            changes: Vec::new(),
            before_element: None,
            after_element: Some(object.element),
            order_changed: false,
            placeholder: false,
            expanded: false,
        });
    }
    out.objects
        .sort_by(|left, right| left.name.cmp(&right.name));
    out
}

/// Compares two XML trees and returns every object that differs with its raw
/// element changes: the input of a report that names what changed and with
/// which values, without the restructuring rules.
///
/// Descriptors are matched by `uuid`, so a moved object is one object.
/// Body files (modules, forms, templates) are not compared: they carry no
/// descriptor of their own.
pub fn diff_trees(old_root: &Path, new_root: &Path) -> Result<TreeDiff> {
    let old = read_tree_objects(old_root)?;
    let new = read_tree_objects(new_root)?;
    Ok(diff_objects(&old, &new))
}
#[cfg(test)]
#[path = "trees_tests.rs"]
mod tests;
