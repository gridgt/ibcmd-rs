//! The bodies a source tree carries beside a descriptor: the two parts of a
//! stored form the platform compares separately, the configuration's own
//! `Ext`, and the command objects an owner keeps inline in its descriptor and
//! under `Commands/<name>/Ext`.

use std::collections::BTreeMap;
use std::path::Path;

use ibcmd_module_blob::v8_container::parse_v8_container;

use super::Element;
use super::trees::{ConfigurationObjects, TreeObject};

/// Adds the parts a form's `Ext` carries for the comparison: the module
/// source and the layout. The container itself stays beside them.
pub fn add_form_parts(kind: &str, ext: &mut BTreeMap<String, Vec<u8>>) {
    if !matches!(kind, "Form" | "CommonForm") {
        return;
    }
    if let Some(module) = form_module(ext) {
        ext.insert("Module.bsl".to_owned(), module);
    }
    if let Some(layout) = form_layout(ext) {
        ext.insert("FormLayout.bin".to_owned(), layout);
    }
}

fn form_module(ext: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
    if let Some(text) = ext.get("Form/Module.bsl") {
        return Some(text.clone());
    }
    let blob = ext.get("Form.bin")?;
    parse_v8_container(blob)
        .ok()?
        .into_iter()
        .find(|element| element.name == "module")
        .map(|element| element.data)
}

fn form_layout(ext: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
    if let Some(xml) = ext.get("Form.xml") {
        let mut xml = xml.clone();
        drop_usual_form_behavior(&mut xml);
        return Some(xml);
    }
    let blob = ext.get("Form.bin")?;
    // The `form` member is the layout itself (`{27,...}`); the module is a
    // sibling member, compared separately.
    let mut data = parse_v8_container(blob)
        .ok()?
        .into_iter()
        .find(|element| element.name == "form")?
        .data;
    if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        data.drain(..3);
    }
    drop_usual_form_behavior(&mut data);
    Some(data)
}

/// `Behavior=Usual` is the default form behaviour: the platform reads a form
/// that only gained that line as unchanged, so it is not part of the layout
/// the comparison sees.
fn drop_usual_form_behavior(data: &mut Vec<u8>) {
    let needle = b"<Behavior>Usual</Behavior>";
    let Some(start) = data
        .windows(needle.len())
        .position(|window| window == needle)
    else {
        return;
    };
    let mut line_start = start;
    while line_start > 0 && matches!(data[line_start - 1], b' ' | b'\t') {
        line_start -= 1;
    }
    let mut end = start + needle.len();
    if data.get(end) == Some(&b'\r') {
        end += 1;
    }
    if data.get(end) == Some(&b'\n') {
        end += 1;
    }
    data.drain(line_start..end);
}

/// The command objects an owner keeps under `Commands/<name>/Ext`. The
/// command has no descriptor row of its own: its element is the owner's
/// inline `ChildObjects/Command`, which carries its uuid and name.
pub fn command_objects(root: &Path, owner: &TreeObject) -> Vec<TreeObject> {
    let stem = owner.rel.strip_suffix(".xml").unwrap_or(&owner.rel);
    let dir = root.join(stem).join("Commands");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Some(element) = command_element(&owner.element, &name) else {
            continue;
        };
        if element
            .attr("uuid")
            .is_none_or(|uuid| uuid.trim().is_empty())
        {
            continue;
        }
        let ext = super::trees::read_ext_files(&entry.path().join("Ext"));
        if !ext.contains_key("CommandModule.bsl") {
            continue;
        }
        let full = format!("{}.Command.{name}", owner.name);
        let rel = format!("{stem}/Commands/{name}.xml");
        let mut object = TreeObject::named(rel, full, element.clone());
        object.ext = ext;
        out.push(object);
    }
    out
}

fn command_element<'a>(owner: &'a Element, wanted: &str) -> Option<&'a Element> {
    owner.child("ChildObjects")?.children.iter().find(|child| {
        child.name == "Command"
            && child
                .path(&["Properties", "Name"])
                .map(|name| name.text.trim() == wanted)
                .unwrap_or(false)
    })
}

/// The configuration's own `Ext` folder.
pub fn configuration_ext(root: &Path) -> BTreeMap<String, Vec<u8>> {
    super::trees::read_ext_files(&root.join("Ext"))
}

/// Attaches the exported tree's `Ext` to the objects the stored rows carry,
/// and absorbs the commands the exported tree has and the rows do not. The
/// configuration's own `Ext` is attached even when the tree wrote no
/// `Configuration.xml`.
pub fn merge_exported(
    objects: &mut ConfigurationObjects,
    exported: ConfigurationObjects,
    exported_root: &Path,
) {
    let by_uuid = objects
        .objects
        .iter()
        .map(|(key, object)| (object.uuid.clone(), key.clone()))
        .collect::<BTreeMap<_, _>>();
    for exported_object in exported.objects.values() {
        if let Some(key) = by_uuid.get(&exported_object.uuid) {
            if let Some(object) = objects.objects.get_mut(key) {
                object.ext = exported_object.ext.clone();
            }
        } else {
            // The exported tree is the same source, written out in full: it
            // also carries what the stored rows left undecoded (a CF keeps no
            // descriptor of the configuration itself, and a row whose name
            // the plan could not resolve), plus the commands it lists.
            objects
                .objects
                .insert(exported_object.rel.clone(), exported_object.clone());
        }
    }
    if let Some(configuration) = objects
        .objects
        .values_mut()
        .find(|object| object.kind == "Configuration")
    {
        for (path, bytes) in configuration_ext(exported_root) {
            configuration.ext.entry(path).or_insert(bytes);
        }
    }
}

/// The stored bodies of a source, read straight from the archive rows:
/// `<uuid>.<suffix>` -> role (`roles::body_role`) -> `Ext`-relative file.
///
/// Modules are the V8 container with `info` and `text`; their `text` element
/// is the `.bsl` source. Every other role keeps the inflated payload as its
/// record bytes (`Form.bin`, `Template.bin`, `Help.bin`, ...), which is what
/// the platform stores and compares.
const CONFIGURATION_BODY_OWNER: &str = "00000000-0000-0000-0000-000000000002";

pub fn read_archive_bodies<'a>(
    objects: &ConfigurationObjects,
    entries: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> BTreeMap<String, BTreeMap<String, Vec<u8>>> {
    let kinds = objects
        .objects
        .values()
        .map(|object| (object.uuid.as_str(), object.kind.as_str()))
        .collect::<BTreeMap<_, _>>();
    let configuration_uuid = objects
        .objects
        .values()
        .find(|object| object.kind == "Configuration")
        .map(|object| object.uuid.as_str());
    let mut out = BTreeMap::<String, BTreeMap<String, Vec<u8>>>::new();
    for (name, packed) in entries {
        let Some((uuid, suffix)) = name.rsplit_once('.') else {
            continue;
        };
        let (kind, owner) = match kinds.get(uuid) {
            Some(kind) => (*kind, uuid),
            // The configuration's own bodies live under a fixed owner row,
            // not under the configuration descriptor's uuid.
            None if uuid == CONFIGURATION_BODY_OWNER => {
                let Some(configuration) = configuration_uuid else {
                    continue;
                };
                ("Configuration", configuration)
            }
            None => continue,
        };
        let Some(role) = super::roles::body_role(kind, suffix) else {
            continue;
        };
        let bytes = ibcmd_module_blob::inflate_raw(packed).unwrap_or_else(|_| packed.to_vec());
        let (path, body) = if is_module_role(role.name) {
            let text = ibcmd_module_blob::unpack_module_blob_text(packed)
                .or_else(|_| {
                    ibcmd_module_blob::unpack_plain_text_module_body(packed)
                        .ok_or_else(|| anyhow::anyhow!("not a module body"))
                })
                .unwrap_or(bytes);
            (format!("{}.bsl", role.name), text)
        } else {
            (format!("{}.bin", role.name), bytes)
        };
        out.entry(owner.to_owned()).or_default().insert(path, body);
    }
    out
}

fn is_module_role(role: &str) -> bool {
    role == "Module" || role.ends_with("Module")
}

/// The stored bodies a source exporter leaves un-decoded: the platform
/// compares their native bytes, so the comparison keeps them as `<role>.bin`.
pub const UNDECODED_BODY_ROLES: &[&str] = &["Interface"];

/// The `<uuid>.<suffix>` rows whose role is in [`UNDECODED_BODY_ROLES`],
/// inflated and keyed by owner uuid, then by file name (`Interface.bin`).
pub fn undecoded_body_files<'a>(
    objects: &ConfigurationObjects,
    entries: impl IntoIterator<Item = (&'a str, &'a [u8])>,
) -> BTreeMap<String, BTreeMap<String, Vec<u8>>> {
    let kinds = objects
        .objects
        .values()
        .map(|object| (object.uuid.as_str(), object.kind.as_str()))
        .collect::<BTreeMap<_, _>>();
    let mut out = BTreeMap::<String, BTreeMap<String, Vec<u8>>>::new();
    for (name, packed) in entries {
        let Some((uuid, suffix)) = name.rsplit_once('.') else {
            continue;
        };
        let Some(kind) = kinds.get(uuid) else {
            continue;
        };
        let Some(role) = super::roles::body_role(kind, suffix) else {
            continue;
        };
        if !UNDECODED_BODY_ROLES.contains(&role.name) {
            continue;
        }
        let bytes = ibcmd_module_blob::inflate_raw(packed).unwrap_or_else(|_| packed.to_vec());
        out.entry(uuid.to_owned())
            .or_default()
            .insert(format!("{}.bin", role.name), bytes);
    }
    out
}
