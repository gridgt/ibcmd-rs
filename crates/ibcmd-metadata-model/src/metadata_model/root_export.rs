//! The export direction of the Configuration row: the stored row -> the
//! `<Configuration>` element of `Configuration.xml`, and the objects the row
//! lists -- what a name index built from rows needs first.
//!
//! The row is read back field by field the way `root.rs` compiles it: every
//! field `root.rs` derives or keeps constant is checked, so a row this file
//! decodes compiles back to itself, and a row holding a value no corpus has
//! shown is refused instead of printed wrong. Properties the row does not
//! carry at all (`ScriptVariant`, `DataLockControlMode`, ...) are printed at
//! the only value every corpus has, which is what `root.rs` accepts.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Result, anyhow, bail};

use super::{
    ConfigurationShape, DESIGN_TIME_REFERENCE_CLASS_ID, FUNCTIONALITIES, SECTIONS,
    SHARE_REQUEST_TYPE_CLASS_ID, USE_PURPOSE_CLASS_ID, Wrapper, legacy_permissions_of,
    permission_flags, permission_table, permissions_of,
};
use crate::metadata_model::brace::{Brace, NIL_UUID, parse_row, serialize, serialize_row};
use crate::metadata_model::export::values::{Header, header, localized_element, reference_name};
use crate::metadata_model::export::{
    Build, ExportContext, ObjectNames, atom, el, item, leaf, list, number, short, string, xml_text,
};
use crate::metadata_model::xml::Element;

/// The `app:MobileApplicationURL` class in a typed-value table.
const MOBILE_APPLICATION_URL_CLASS_ID: &str = "75978d46-0060-4051-9c7e-ee13dd829d2b";

/// The row taken apart: its identity, the seven sections' contained objects
/// and slots, and the properties tuple.
struct RootRow<'a> {
    uuid: String,
    /// `DefaultConstantsForm` from the CommonForm section header, when set.
    default_constants_form: Option<String>,
    /// (section class id, contained object id), in stored order.
    contained: Vec<(&'static str, String)>,
    /// (kind, uuids) of every non-empty slot, in stored order.
    objects: Vec<(&'static str, Vec<String>)>,
    tuple: &'a [Brace],
    shape: ConfigurationShape,
    properties_header: Header,
}

fn identity_of(node: &Brace) -> Result<String> {
    // `{1,0,<uuid>}`
    let items = list(node)?;
    if items.len() != 3 || atom(item(items, 0)?)? != "1" || atom(item(items, 1)?)? != "0" {
        bail!("not an object identity: {}", short(node));
    }
    Ok(atom(item(items, 2)?)?.to_ascii_lowercase())
}

/// The stored shape of a Configuration row's properties tuple: `{76,...}`
/// for a configuration kept in compatibility 8.5 or later.
#[doc(hidden)]
pub fn stored_shape(row: &Brace) -> Result<ConfigurationShape> {
    Ok(read_row(row)?.shape)
}

/// The configuration uuid the `root` row names: `{2,<uuid>,...}`.
#[doc(hidden)]
pub fn root_configuration_uuid(row: &Brace) -> Result<String> {
    let items = list(row)?;
    if atom(item(items, 0)?)? != "2" {
        bail!("the root row does not open with 2");
    }
    Ok(atom(item(items, 1)?)?.to_ascii_lowercase())
}

/// Bind the module-group owner to the configuration descriptor named by `root`.
#[doc(hidden)]
pub fn configuration_module_group(row: &Brace, configuration: &str) -> Result<String> {
    let root = read_row(row)?;
    if root.uuid != configuration {
        bail!("configuration descriptor identity mismatch");
    }
    root.contained
        .into_iter()
        .find_map(|(class, id)| (class == super::MODULE_GROUP_CLASS_ID).then_some(id))
        .ok_or_else(|| anyhow!("configuration descriptor lacks its module group"))
}

fn read_row(row: &Brace) -> Result<RootRow<'_>> {
    let items = list(row)?;
    if atom(item(items, 0)?)? != "2" {
        bail!("the Configuration row does not open with 2");
    }
    let uuid = atom(item(list(item(items, 1)?)?, 0)?)?.to_ascii_lowercase();
    let count = number(item(items, 2)?)? as usize;
    if count != SECTIONS.len() || items.len() != 3 + count + 1 {
        bail!(
            "the Configuration row holds {count} sections in {} members; every corpus has 7 in 11",
            items.len()
        );
    }
    let mut contained = Vec::with_capacity(SECTIONS.len());
    let mut objects = Vec::new();
    let mut tuple = None;
    let mut default_constants_form = None;
    let mut properties_header = None;
    for (index, section) in SECTIONS.iter().enumerate() {
        let node = list(item(items, 3 + index)?)?;
        let class_id = atom(item(node, 0)?)?;
        if class_id != section.class_id {
            bail!(
                "section {index} is {class_id}, expected {}",
                section.class_id
            );
        }
        let body = list(item(node, 1)?)?;
        // (contained object id, slot count at, first slot at, slot list)
        let (object_id, members): (String, &[Brace]) = match section.wrapper {
            Wrapper::Properties => {
                if atom(item(body, 0)?)? != "1" {
                    bail!("the properties section does not open with 1");
                }
                let properties = list(item(body, 1)?)?;
                tuple = Some(properties);
                // The properties header is keyed by the module group.
                let first = list(item(properties, 1)?)?;
                if atom(item(first, 0)?)? != "0" {
                    bail!("the Configuration header wrapper does not open with 0");
                }
                let head = header(item(first, 1)?)?;
                let object_id = head.uuid.to_ascii_lowercase();
                properties_header = Some(head);
                (object_id, &body[2..])
            }
            Wrapper::Directory => {
                if atom(item(body, 0)?)? != "6" {
                    bail!("the directory section does not open with 6");
                }
                let inner = list(item(body, 1)?)?;
                if atom(item(inner, 0)?)? != "1" {
                    bail!("the directory section body does not open with 1");
                }
                let identity = list(item(inner, 1)?)?;
                // The CommonForm section keeps `DefaultConstantsForm` in the
                // second identity slot. An extension row keeps the parent
                // configuration uuid there instead; the export does not print
                // that one.
                if section.class_id == "9fcd25a0-4822-11d4-9414-008048da11f9" {
                    let reference = atom(item(identity, 1)?)?.to_ascii_lowercase();
                    if reference != NIL_UUID {
                        default_constants_form = Some(reference);
                    }
                }
                (identity_of(item(identity, 0)?)?, &inner[2..])
            }
            Wrapper::Zero => {
                if atom(item(body, 0)?)? != "1" {
                    bail!("section {index} does not open with 1");
                }
                let identity = list(item(body, 1)?)?;
                if atom(item(identity, 0)?)? != "0" {
                    bail!("section {index} identity does not open with 0");
                }
                (identity_of(item(identity, 1)?)?, &body[2..])
            }
            Wrapper::Direct => {
                if atom(item(body, 0)?)? != "1" {
                    bail!("section {index} does not open with 1");
                }
                let identity = list(item(body, 1)?)?;
                (identity_of(item(identity, 0)?)?, &body[2..])
            }
        };
        contained.push((section.class_id, object_id));
        let slot_count = number(item(members, 0)?)? as usize;
        let slots = &members[1..];
        if slots.len() != slot_count {
            bail!(
                "section {index} declares {slot_count} slots and holds {}",
                slots.len()
            );
        }
        for slot in slots {
            let slot = list(slot)?;
            let class_id = atom(item(slot, 0)?)?;
            let n = number(item(slot, 1)?)? as usize;
            let uuids = slot[2..]
                .iter()
                .map(|uuid| atom(uuid).map(str::to_ascii_lowercase))
                .collect::<Result<Vec<_>>>()?;
            if uuids.len() != n {
                bail!(
                    "slot {class_id} declares {n} objects and lists {}",
                    uuids.len()
                );
            }
            let known = section
                .slots
                .iter()
                .find(|candidate| candidate.class_id == class_id)
                .ok_or_else(|| anyhow!("section {index} has an unknown slot {class_id}"))?;
            if uuids.is_empty() {
                continue;
            }
            let kind = known.kind.ok_or_else(|| {
                anyhow!("slot {class_id}, which no XML kind fills, lists objects")
            })?;
            objects.push((kind, uuids));
        }
    }
    let tuple = tuple.ok_or_else(|| anyhow!("the Configuration row has no properties"))?;
    let shape = match (atom(item(tuple, 0)?)?, tuple.len()) {
        ("66", 59) => ConfigurationShape::V66,
        ("67", 60) => ConfigurationShape::V67,
        ("68", 61) => ConfigurationShape::V68,
        ("76", 77) => ConfigurationShape::V76,
        (tag, len) => {
            bail!("a {{{tag},...}} properties tuple of {len} fields has no known reading")
        }
    };
    Ok(RootRow {
        uuid,
        default_constants_form,
        contained,
        objects,
        tuple,
        shape,
        properties_header: properties_header
            .ok_or_else(|| anyhow!("the Configuration row has no properties header"))?,
    })
}

/// A Configuration row a later platform staged, in the `{68}` shape, whose
/// extension compatibility mode (field 43) is the edition of that platform
/// while the compatibility mode (field 26) is the configuration's own: the
/// row [`decode`] used to refuse, because no corpus showed which of the two
/// the platform prints. The native export of such a stage shows it: field 26 is
/// `CompatibilityMode` and field 43 `ConfigurationExtensionCompatibilityMode`
/// (`Version8_3_24` and `Version8_3_27` for the БСП demo), and [`decode`] reads
/// the row that way on the platform that writes the shape. The pair of a `{67}`
/// row and this row appears in the
/// staged image of every native import of a configuration kept in an older
/// compatibility mode (`docs/apply/restructuring-check.md`, section 8.9): the
/// import leaves the compatibility mode alone (it decides the record
/// versions) and stores its own edition as the extension one.
///
/// Returns the row with field 43 set to field 26's value (which [`decode`]
/// accepts) and the value field 43 held, for the caller to put back into the
/// decoded `ConfigurationExtensionCompatibilityMode`. `None` when the row is
/// not of that kind (the fields agree, the extension mode is the older one,
/// the shape is another, the row is not a Configuration row): [`decode`] then
/// speaks for it. The comparison of a stage with a tree calls this to read the
/// row as the tree's `{67}`-shaped twin; the export reads the split row itself.
#[doc(hidden)]
pub fn fold_split_compatibility(row: &Brace) -> Option<(Brace, u32)> {
    let parsed = read_row(row).ok()?;
    if parsed.shape != ConfigurationShape::V68 {
        return None;
    }
    let compatibility = stored_compatibility(parsed.tuple).ok()?;
    let extension = packed(parsed.tuple, 43).ok()?;
    if extension <= compatibility {
        return None;
    }
    let section = SECTIONS
        .iter()
        .position(|section| matches!(section.wrapper, Wrapper::Properties))?;
    let mut folded = row.clone();
    let tuple = folded
        .as_list_mut()?
        .get_mut(3 + section)?
        .as_list_mut()?
        .get_mut(1)?
        .as_list_mut()?
        .get_mut(1)?
        .as_list_mut()?;
    *tuple.get_mut(43)? = Brace::atom(compatibility);
    Some((folded, extension))
}

/// (kind, uuid) of every object the configuration lists, in stored order.
pub fn top_level_objects(row: &Brace) -> Result<Vec<(String, String)>> {
    let row = read_row(row)?;
    Ok(row
        .objects
        .into_iter()
        .flat_map(|(kind, uuids)| uuids.into_iter().map(move |uuid| (kind.to_string(), uuid)))
        .collect())
}

/// Updates the roster of a supported stored Configuration descriptor while keeping
/// its properties, contained identities and CF footer. Use only after the
/// tree comparison proves that the roster is the entire change.
pub fn replace_child_roster(stored: &[u8], compiled: &[u8]) -> Result<Vec<u8>> {
    let mut row = parse_row(stored)?;
    let desired_row = parse_row(compiled)?;
    let current = read_row(&row)?;
    let desired = read_row(&desired_row)?;
    if current.uuid != desired.uuid
        || current.contained != desired.contained
        || serialize_row(&row) != stored
    {
        bail!("Configuration roster replacement requires a matching stored descriptor");
    }
    let mut objects = desired.objects.into_iter().collect::<BTreeMap<_, _>>();
    let [_, _, _, sections @ .., _] = row.as_list_mut().unwrap().as_mut_slice() else {
        unreachable!("read_row validated the Configuration row");
    };
    for (node, section) in sections.iter_mut().zip(SECTIONS) {
        let [_, body, ..] = node.as_list_mut().unwrap().as_mut_slice() else {
            unreachable!("read_row validated the section");
        };
        let body = if matches!(section.wrapper, Wrapper::Directory) {
            let [_, inner, ..] = body.as_list_mut().unwrap().as_mut_slice() else {
                unreachable!("read_row validated the directory section");
            };
            inner
        } else {
            body
        };
        let [_, _, _, slots @ ..] = body.as_list_mut().unwrap().as_mut_slice() else {
            unreachable!("read_row validated the section slots");
        };
        let mut seen = BTreeSet::new();
        for slot in slots {
            let [class, ..] = slot.as_list().unwrap() else {
                unreachable!("read_row validated the collection");
            };
            let class_id = class.as_atom().unwrap();
            if !seen.insert(class_id.to_string()) {
                bail!("duplicate Configuration collection {class_id}");
            }
            let Some(kind) = section
                .slots
                .iter()
                .find(|spec| spec.class_id == class_id)
                .and_then(|spec| spec.kind)
            else {
                continue;
            };
            let ids = objects.remove(kind).unwrap_or_default();
            let mut members = vec![class.clone(), Brace::num(ids.len() as i64)];
            members.extend(ids.iter().map(|id| Brace::uuid(id)));
            *slot = Brace::List(members);
        }
    }
    if !objects.is_empty() {
        bail!("the stored Configuration has no slot for a compiled child collection");
    }
    Ok(serialize_row(&row))
}

/// Configuration facts used by service-information writers. The root UUID
/// identifies the configuration; its properties header identifies the
/// contained module group and must not replace that UUID.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigurationServiceFacts {
    pub uuid: String,
    /// The contained properties/module-group identity owns Configuration assets.
    pub module_group_uuid: String,
    pub name: String,
    pub synonym: Brace,
    pub include_help_in_contents: bool,
    pub compatibility: u32,
    /// Top-level child groups in the shared XML metadata order. Each group
    /// retains the descriptor's own object order.
    pub children: Vec<(String, Vec<String>)>,
}

pub fn configuration_service_facts(row: &Brace) -> Result<ConfigurationServiceFacts> {
    let root = read_row(row)?;
    let mut children = Vec::with_capacity(root.objects.len());
    let mut seen = BTreeSet::new();
    for (kind, objects) in root.objects {
        let (rank, _) = ibcmd_schema::configuration_root::child_xml_kind(kind)
            .ok_or_else(|| anyhow!("no XML metadata order for {kind}"))?;
        if !seen.insert(kind) {
            bail!("two slots list {kind} objects");
        }
        children.push((rank, kind.to_owned(), objects));
    }
    children.sort_by_key(|(rank, _, _)| *rank);
    let module_group_uuid = root.properties_header.uuid.to_ascii_lowercase();
    let group = ibcmd_core::identity::ObjectUuid::parse(&module_group_uuid)
        .map_err(|_| anyhow!("Configuration module group has an invalid UUID"))?;
    if group.to_string() == NIL_UUID || module_group_uuid == root.uuid {
        bail!("Configuration module group identity is nil or aliases the root");
    }
    if children
        .iter()
        .any(|(_, _, objects)| objects.iter().any(|object| object == &module_group_uuid))
    {
        bail!("Configuration module group conflicts with a declared descriptor identity");
    }
    Ok(ConfigurationServiceFacts {
        uuid: root.uuid,
        module_group_uuid,
        name: root.properties_header.name,
        synonym: root.properties_header.synonym,
        include_help_in_contents: include_help_flag(root.tuple)?.parse()?,
        compatibility: stored_compatibility(root.tuple)?,
        children: children
            .into_iter()
            .map(|(_, kind, objects)| (kind, objects))
            .collect(),
    })
}

/// What the Configuration row contributes to a name index: itself (under
/// the name `Configuration`, as the tree's index keys it). The objects it
/// lists are named by their own rows; `top_level_objects` says which rows
/// those are.
pub(crate) fn names(row: &Brace) -> Result<ObjectNames> {
    let row = read_row(row)?;
    Ok(ObjectNames {
        type_definition: None,
        uuid: row.uuid,
        full_name: "Configuration".to_string(),
        children: Vec::new(),
        types: Vec::new(),
        string_types: Vec::new(),
    })
}

/// Fields 67 and 68 of an 8.5 `{76,...}` tuple: `0,0` where БСП 3.2.1.356
/// (8.5.1.1150) keeps `OpenDataInTabs` and `Use`, `1,1` in the configuration
/// 8.5.1.1529 saved from an XML 2.20 tree, which names neither property
/// (`home_page/one_column_v85/input.cf`, `_onecdec/make_home_page_fixtures.py`):
/// the values 8.5 gives a configuration without them, which it prints for a
/// `{68,...}` tuple as `OpenDataInDialogs` and `DontUse` (ERP УХ under
/// 8.5.1.1150). Which of the two fields holds which property is not known;
/// any other pair is refused. `true` for the second pair.
fn v76_defaults_of_8_3(tuple: &[Brace]) -> Result<bool> {
    let pair = (
        serialize(item(tuple, 67)?).replace("\r\n", ""),
        serialize(item(tuple, 68)?).replace("\r\n", ""),
    );
    match (pair.0.as_str(), pair.1.as_str()) {
        ("0", "0") => Ok(false),
        ("1", "1") => Ok(true),
        // An authentic 8.5.1 tree from XML 2.21 measured with `1,0`.
        ("1", "0") => Ok(true),
        ("0", "1") => Ok(false),
        (a, b) => bail!("Configuration fields 67, 68 hold {a}, {b}; no known configuration does"),
    }
}

/// A bucket map the compiler writes: checked as key -> value pairs, ignoring
/// bucket order. Some layouts leave the `Undefined` (`{"U"}`) row out.
fn expect_map(tuple: &[Brace], index: usize, expected: &Brace, drop_undefined: bool) -> Result<()> {
    fn buckets(items: &[Brace], drop_undefined: bool) -> Result<BTreeMap<String, String>> {
        let mut map = BTreeMap::new();
        for entry in items.iter().skip(1) {
            let pair = list(entry)?;
            let key = serialize(item(pair, 0)?).replace("\r\n", "");
            if drop_undefined && key == "{\"U\"}" {
                continue;
            }
            map.insert(key, serialize(item(pair, 1)?).replace("\r\n", ""));
        }
        Ok(map)
    }
    let found = buckets(list(item(tuple, index)?)?, drop_undefined)?;
    let want = buckets(list(expected)?, drop_undefined)?;
    if found != want {
        bail!(
            "Configuration field {index} holds a permission map the mobile functionality table does not imply"
        );
    }
    Ok(())
}

/// A field the compiler writes as a constant: checked, not decoded.
fn expect(tuple: &[Brace], index: usize, expected: &str) -> Result<()> {
    let found = serialize(item(tuple, index)?).replace("\r\n", "");
    if found != expected {
        bail!(
            "Configuration field {index} holds {found}; every known configuration holds {expected}"
        );
    }
    Ok(())
}

fn nil_or_reference(
    tuple: &[Brace],
    index: usize,
    kind: &str,
    context: &ExportContext,
) -> Result<String> {
    let uuid = atom(item(tuple, index)?)?.to_ascii_lowercase();
    let name = reference_name(&uuid, &context.names)?;
    if !name.is_empty() && !name.starts_with(&format!("{kind}.")) {
        bail!("Configuration field {index} names {name}, not a {kind}");
    }
    Ok(name)
}

/// A `{0,count,{"#",<design-time reference>,{1,<uuid>}}...}` list: the
/// default roles, the standalone restriction roles and the root content.
fn reference_list(
    tuple: &[Brace],
    index: usize,
    context: &ExportContext,
) -> Result<Vec<(String, String)>> {
    let node = list(item(tuple, index)?)?;
    // An absent list is `{0,0}`; trees written by an older compiler kept the
    // one-member `{0}`, which means the same empty list.
    if node.len() == 1 && atom(item(node, 0)?)? == "0" {
        return Ok(Vec::new());
    }
    if atom(item(node, 0)?)? != "0" {
        bail!("reference list {index} does not open with 0");
    }
    let count = number(item(node, 1)?)? as usize;
    if node.len() != 2 + count {
        bail!(
            "reference list {index} declares {count} items and holds {}",
            node.len() - 2
        );
    }
    let mut out = Vec::with_capacity(count);
    for entry in &node[2..] {
        let fields = list(entry)?;
        if string(item(fields, 0)?)? != "#"
            || atom(item(fields, 1)?)? != DESIGN_TIME_REFERENCE_CLASS_ID
        {
            bail!("reference list {index} holds a non-reference item");
        }
        let target = list(item(fields, 2)?)?;
        if atom(item(target, 0)?)? != "1" {
            bail!("a reference-list target does not open with 1");
        }
        let uuid = atom(item(target, 1)?)?.to_ascii_lowercase();
        let name = reference_name(&uuid, &context.names)?;
        out.push((uuid, name));
    }
    Ok(out)
}

fn reference_element(
    name: &str,
    tuple: &[Brace],
    index: usize,
    context: &ExportContext,
) -> Result<Element> {
    Ok(el(name).children(
        reference_list(tuple, index, context)?
            .into_iter()
            .map(|(_, reference)| leaf("xr:Item", reference).attr("type", "xr:MDObjectRef")),
    ))
}

fn mobile_application_urls(tuple: &[Brace], index: usize) -> Result<Element> {
    let node = list(item(tuple, index)?)?;
    let count = number(item(node, 0)?)? as usize;
    if node.len() != 1 + count {
        bail!(
            "mobile application URLs declare {count} values and hold {}",
            node.len() - 1
        );
    }
    let mut element = el("MobileApplicationURLs");
    for entry in &node[1..] {
        let typed = list(entry)?;
        if string(item(typed, 0)?)? != "#"
            || atom(item(typed, 1)?)? != MOBILE_APPLICATION_URL_CLASS_ID
        {
            bail!("a mobile application URL is not a typed value");
        }
        let payload = list(item(typed, 2)?)?;
        if payload.len() != 5 {
            bail!(
                "a mobile application URL payload has {} members",
                payload.len()
            );
        }
        let flag = |value: &Brace| -> Result<&'static str> {
            match atom(value)? {
                "0" => Ok("false"),
                "1" => Ok("true"),
                other => bail!("a mobile application URL flag holds {other}"),
            }
        };
        element.children.push(
            el("v8:Value")
                .attr("type", "app:MobileApplicationURL")
                .child(leaf("app:baseUrl", string(item(payload, 1)?)?))
                .child(leaf("app:useAndroid", flag(item(payload, 2)?)?))
                .child(leaf("app:useIOS", flag(item(payload, 3)?)?))
                .child(leaf("app:useWindows", flag(item(payload, 4)?)?)),
        );
    }
    Ok(element)
}

fn flag(tuple: &[Brace], index: usize) -> Result<&'static str> {
    match atom(item(tuple, index)?)? {
        "0" => Ok("false"),
        "1" => Ok("true"),
        other => bail!("Configuration field {index} holds {other}, not a flag"),
    }
}

fn include_help_flag(tuple: &[Brace]) -> Result<&'static str> {
    flag(tuple, 13)
}

fn code(tuple: &[Brace], index: usize, table: &[(&'static str, &str)]) -> Result<&'static str> {
    let value = atom(item(tuple, index)?)?;
    table
        .iter()
        .find(|(_, candidate)| *candidate == value)
        .map(|(text, _)| *text)
        .ok_or_else(|| {
            anyhow!("Configuration field {index} holds {value}, which has no known name")
        })
}

/// Legacy `Version8_1` compatibility code stored in Configuration field 26
/// (measured on native 8.3.27.2214 and 8.5.1.1529).
const VERSION_8_1_PACKED: u32 = 1;

/// `80324` -> `Version8_3_24`; `0` -> `Version8_2_16`, `1` -> `Version8_1`,
/// `2` -> `Version8_2_13` (the legacy small codes measured on both 8.3.27 and
/// 8.5.1).
#[doc(hidden)]
pub fn version_text(value: u32) -> String {
    match value {
        0 => "Version8_2_16".to_owned(),
        VERSION_8_1_PACKED => "Version8_1".to_owned(),
        2 => "Version8_2_13".to_owned(),
        value => format!(
            "Version{}_{}_{}",
            value / 10000,
            (value / 100) % 100,
            value % 100
        ),
    }
}

fn packed(tuple: &[Brace], index: usize) -> Result<u32> {
    let value = atom(item(tuple, index)?)?;
    value
        .parse::<u32>()
        .ok()
        // 0, 1 and 2 are the legacy codes of 8.2.16, 8.1 and 8.2.13.
        .filter(|value| matches!(value, 0..=2) || *value >= 80000)
        .ok_or_else(|| anyhow!("Configuration field {index} holds {value}, not a platform version"))
}

fn stored_compatibility(tuple: &[Brace]) -> Result<u32> {
    packed(tuple, 26)
}

/// The top-level objects by kind in `<ChildObjects>` order, as XML elements.
fn child_objects(row: &RootRow<'_>, context: &ExportContext) -> Result<Element> {
    let mut groups = Vec::with_capacity(row.objects.len());
    let mut seen = BTreeSet::new();
    for (kind, uuids) in &row.objects {
        let (order, _) = ibcmd_schema::configuration_root::child_xml_kind(kind)
            .ok_or_else(|| anyhow!("no corpus shows where {kind} objects are listed"))?;
        if !seen.insert(*kind) {
            bail!("two slots list {kind} objects");
        }
        groups.push((order, *kind, uuids));
    }
    groups.sort_by_key(|(order, _, _)| *order);
    let mut element = el("ChildObjects");
    for (_, kind, uuids) in groups {
        for uuid in uuids {
            let full = context
                .names
                .name(uuid)
                .ok_or_else(|| anyhow!("no name for the {kind} {uuid}"))?;
            let name = full
                .strip_prefix(kind)
                .and_then(|rest| rest.strip_prefix('.'))
                // CommonAttribute's declared top-level name may itself
                // contain a period (the root collection proves ownership).
                .filter(|name| {
                    if kind == ibcmd_schema::common_attribute::KIND {
                        ibcmd_1c_text::is_source_path_segment(name)
                    } else {
                        !name.is_empty() && !name.contains('.')
                    }
                })
                .ok_or_else(|| anyhow!("{uuid} is {full}, not a top-level {kind}"))?;
            element.children.push(leaf(kind, name));
        }
    }
    Ok(element)
}

/// Decodes the Configuration row into its `<Configuration>` element.
pub(crate) fn decode(row: &Brace, context: &ExportContext) -> Result<Element> {
    let parsed = read_row(row)?;
    let t = parsed.tuple;
    let shape = parsed.shape;
    let xml_2_21 = context.is_xml_2_21();
    // The platform the tree is written for reads the tuple shapes up to the
    // one it writes itself.
    let platform = context.platform();
    let own_shape = ConfigurationShape::for_compatibility(platform.compatibility_packed());
    if shape > own_shape {
        bail!(
            "{platform} does not read a configuration kept in compatibility {}",
            if shape == ConfigurationShape::V76 {
                "8.5"
            } else {
                "newer than its own"
            }
        );
    }

    // The constants `root.rs` writes.
    // Fields the decoder reads itself are not constants; only the fields no
    // reader models stay pinned to the evidenced all-default value. Field 52
    // (`StandaloneConfigurationRestrictionRoles`) is decoded below and may be
    // the older one-member `{0}` or `{0,0}`, so it is not pinned here.
    for (index, expected) in [(20, "{0,0}"), (42, "\"\""), (49, "1")] {
        expect(t, index, expected)?;
    }
    match shape {
        ConfigurationShape::V66 => {}
        ConfigurationShape::V67 => {}
        ConfigurationShape::V68 => {}
        ConfigurationShape::V76 => {
            for (index, expected) in [(61, "0"), (63, "0"), (66, "0")] {
                expect(t, index, expected)?;
            }
            // 67 and 68 are read below (`v76_defaults_of_8_3`).
            v76_defaults_of_8_3(t)?;
            // 69..=76 are the eight auxiliary CommonForm references; each
            // may be nil or a CommonForm UUID (measured one by one on 8.5.1).
        }
    }

    // The header, keyed by the module group, was checked by read_row.
    let head = &parsed.properties_header;

    // Compatibility: fields 26 and 43 hold the same value in every row
    // `root.rs` writes and in every corpus; the 60-field shape is read at 43,
    // the others at 26.
    //
    // The one row that differs is the one a native import stages for an older
    // configuration: it is rewritten to the shape the platform writes, with the
    // configuration's own compatibility in field 26 and the platform's edition
    // in field 43 (80324 and 80327 in the stage of the БСП demo, twice). The
    // platform prints field 26 as `CompatibilityMode` and field 43 as
    // `ConfigurationExtensionCompatibilityMode`.
    let compat_26 = stored_compatibility(t)?;
    let compat_43 = packed(t, 43)?;
    // The 59-field `{66}` supply layout keeps the configuration's
    // compatibility in field 26 and the saving platform's edition in field 43
    // (2 and 80307 in the ir supply, dumped by 8.3.27 as 8.2.13 and 8.3.27),
    // so the two fields are not expected to agree there.
    let older_v66 = shape == ConfigurationShape::V66;
    // A row saved by a newer platform keeps the configuration's own
    // compatibility in field 26 and the saver's edition in field 43; the shape
    // need not equal the saver's own layout (an 8.5.1 platform keeps a
    // compatibility-8.3.27 configuration in the `{68}` shape and still stores
    // 80501 in 43).
    let staged = compat_43 > compat_26
        && matches!(
            shape,
            ConfigurationShape::V67 | ConfigurationShape::V68 | ConfigurationShape::V76
        );
    if compat_26 != compat_43 && !staged && !older_v66 {
        bail!(
            "Configuration fields 26 and 43 hold {compat_26} and {compat_43}; no corpus shows which one the platform prints"
        );
    }
    if compat_26.max(compat_43) > platform.compatibility_packed() {
        bail!(
            "compatibility {} is newer than the platform the tree is written for ({platform})",
            compat_26.max(compat_43)
        );
    }
    let compatibility = version_text(compat_26);
    // The extension compatibility the platform prints: field 43 on a split row
    // (the saver's edition), otherwise its own edition for ordinary
    // V67/V68/V76 configurations (matching native 8.3.27.2214 and 8.5.1.1529).
    let extension_compatibility =
        if staged && shape == ConfigurationShape::V68 && compat_43 != compat_26 {
            version_text(compat_43)
        } else {
            platform.compatibility_mode()
        };

    // Default roles (field 39; field 12 keeps the first of them) and
    // Configuration <Content> (field 27). Both store design-time reference lists.
    let read_design_time_references =
        |index: usize, label: &str| -> Result<(Vec<String>, Vec<String>)> {
            let node = list(item(t, index)?)?;
            if number(item(node, 0)?)? != 0 {
                bail!("the {label} list does not open with 0");
            }
            let count = usize::try_from(number(item(node, 1)?)?)
                .map_err(|_| anyhow!("the {label} list declares a negative item count"))?;
            if node.len() != 2 + count {
                bail!(
                    "the {label} list declares {count} items and holds {}",
                    node.len() - 2
                );
            }
            let mut resolved = Vec::with_capacity(count);
            let mut uuids = Vec::with_capacity(count);
            for entry in &node[2..] {
                let fields = list(entry)?;
                if fields.len() != 3 {
                    bail!(
                        "a {label} entry has {} fields instead of 3: {}",
                        fields.len(),
                        short(entry)
                    );
                }
                if string(item(fields, 0)?)? != "#"
                    || atom(item(fields, 1)?)? != DESIGN_TIME_REFERENCE_CLASS_ID
                {
                    bail!(
                        "a {label} entry is not a design-time reference: {}",
                        short(entry)
                    );
                }
                let target = list(item(fields, 2)?)?;
                if target.len() != 2 || number(item(target, 0)?)? != 1 {
                    bail!("a {label} reference does not open with 1");
                }
                let uuid = atom(item(target, 1)?)?.to_ascii_lowercase();
                let name = reference_name(&uuid, &context.names)?;
                uuids.push(uuid);
                resolved.push(name);
            }
            Ok((resolved, uuids))
        };
    let (roles, role_uuids) = read_design_time_references(39, "default roles")?;
    for (uuid, name) in role_uuids.iter().zip(&roles) {
        if !name.starts_with("Role.") {
            bail!("default role {uuid} is {name}");
        }
    }
    let main_role = role_uuids.first().map_or(NIL_UUID, String::as_str);
    expect(t, 12, main_role)?;

    let (content_refs, _) = read_design_time_references(27, "content")?;

    // Use purposes.
    let purposes = list(item(t, 33)?)?;
    let purpose_count = usize::try_from(number(item(purposes, 0)?)?)
        .map_err(|_| anyhow!("negative use purpose count"))?;
    if purpose_count.checked_add(1) != Some(purposes.len()) {
        bail!(
            "the use purposes declare {purpose_count} and hold {}",
            purposes.len() - 1
        );
    }
    let mut use_purposes = el("UsePurposes");
    for purpose in &purposes[1..] {
        let fields = list(purpose)?;
        if string(item(fields, 0)?)? != "#" || atom(item(fields, 1)?)? != USE_PURPOSE_CLASS_ID {
            bail!("a use purpose is not typed: {}", short(purpose));
        }
        let name = match atom(item(fields, 2)?)? {
            "1" => "PlatformApplication",
            other => bail!("use purpose {other} has no known name"),
        };
        use_purposes
            .children
            .push(leaf("v8:Value", name).attr("type", "app:ApplicationUsePurpose"));
    }

    // Mobile functionalities, and the permission fields derived from them.
    let table = list(item(t, 53)?)?;
    // The older `{66}` layout opens the table with `1`; the newer layouts
    // open it with `2`. The pair count follows.
    let table_head = atom(item(table, 0)?)?;
    if !matches!(table_head, "1" | "2") {
        bail!("the mobile functionality table opens with {table_head}");
    }
    let pairs = number(item(table, 1)?)? as usize;
    // Old supplies wrote the table before the last capability existed, so the
    // `{66}` layout may hold either the full list or all but the last entry.
    let pairs_ok = match shape {
        ConfigurationShape::V66 => {
            pairs == FUNCTIONALITIES.len() || pairs == FUNCTIONALITIES.len() - 1
        }
        ConfigurationShape::V67 => pairs == FUNCTIONALITIES.len() - 1,
        _ => pairs == FUNCTIONALITIES.len(),
    };
    if !pairs_ok || table.len() < 2 + pairs + 1 {
        bail!(
            "the mobile functionality table holds {pairs} pairs in {} members",
            table.len()
        );
    }
    let mut used = BTreeSet::new();
    for ((id, _), pair) in FUNCTIONALITIES.iter().zip(&table[2..2 + pairs]) {
        let fields = list(pair)?;
        if number(item(fields, 0)?)? != i64::from(*id) {
            bail!("mobile functionality {id} is out of order: {}", short(pair));
        }
        match atom(item(fields, 1)?)? {
            "0" => {}
            "1" => {
                used.insert(*id);
            }
            other => bail!("mobile functionality {id} holds {other}"),
        }
    }
    let tail_start = ibcmd_schema::configuration_mobile::functionality_tail_start(pairs)
        .ok_or_else(|| anyhow!("mobile pair count overflow"))?;
    let tail = table
        .get(tail_start..)
        .ok_or_else(|| anyhow!("missing mobile tail"))?;
    let mut messages = Vec::new();
    if matches!(shape, ConfigurationShape::V66 | ConfigurationShape::V67) {
        let [flag] = tail else {
            bail!("legacy mobile tail has extra members");
        };
        let enabled = crate::metadata_model::export::values::bool_text(flag)?.parse::<bool>()?;
        if enabled {
            used.insert(41);
        }
    } else {
        let [count, records @ ..] = tail else {
            bail!("missing mobile message count");
        };
        if usize::try_from(number(count)?)? != records.len() {
            bail!("mobile message count mismatch");
        }
        let mut seen = BTreeSet::new();
        for record in records {
            let [id, description] = list(record)? else {
                bail!("mobile message has unknown members");
            };
            let id = u32::try_from(number(id)?)?;
            let name = ibcmd_schema::configuration_mobile::PERMISSIONS
                .iter()
                .find_map(|(candidate, name)| (*candidate == id).then_some(*name))
                .ok_or_else(|| anyhow!("unknown mobile permission {id}"))?;
            if !seen.insert(id) {
                bail!("duplicate mobile permission {id}");
            }
            let [count, values @ ..] = list(description)? else {
                bail!("missing description count");
            };
            let mut languages = BTreeSet::new();
            let mut pairs = values.chunks_exact(2);
            for pair in pairs.by_ref() {
                let [lang, content] = pair else {
                    unreachable!()
                };
                let lang = string(lang)?;
                let _ = string(content)?;
                if lang.is_empty() || !languages.insert(lang) {
                    bail!("empty or duplicate description language");
                }
            }
            if !pairs.remainder().is_empty() || usize::try_from(number(count)?)? != languages.len()
            {
                bail!("description count mismatch");
            }
            messages.push((id, name, description));
        }
    }
    let mut permissions = permissions_of(&used);
    let mut legacy_permissions = legacy_permissions_of(&used);
    for (id, _, _) in &messages {
        if let Some(legacy) = ibcmd_schema::configuration_mobile::legacy_permission_id(*id) {
            permissions.insert(legacy);
            legacy_permissions.insert(legacy);
        }
    }
    let expected_40 = permission_table(&permissions, used.contains(&40));
    if shape == ConfigurationShape::V66 {
        // The older supply layout stores its own bucket order and leaves the
        // `Undefined` row out; the key -> flag map is the same.
        expect_map(t, 40, &expected_40, true)?;
    } else {
        expect(t, 40, &serialize(&expected_40).replace("\r\n", ""))?;
    }
    let descriptions = messages
        .iter()
        .map(|(id, _, description)| {
            ibcmd_schema::configuration_mobile::legacy_permission_id(*id)
                .map(|legacy| (legacy, *description))
                .ok_or_else(|| anyhow!("mobile permission has no measured legacy capability"))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    let expected_permissions = permission_flags(&legacy_permissions, &descriptions, shape);
    if item(
        t,
        ibcmd_schema::configuration_mobile::LEGACY_PERMISSION_TABLE_FIELD,
    )? != &expected_permissions
    {
        bail!(
            "legacy mobile permission flags or descriptions disagree with the functionality table"
        );
    }
    let mut functionalities = el("UsedMobileApplicationFunctionalities");
    for (id, name) in FUNCTIONALITIES {
        functionalities.children.push(
            el("app:functionality")
                .child(leaf("app:functionality", name))
                .child(leaf(
                    "app:use",
                    if used.contains(&id) { "true" } else { "false" },
                )),
        );
    }

    for (_, name, description) in messages {
        functionalities.children.push(
            el("app:permissionMessage")
                .child(leaf("app:permission", name))
                .child(localized_element("app:description", description)?),
        );
    }

    // Incoming share request types. The older `{66}` shape has no field 59.
    let share_default = Brace::list(vec![Brace::atom(0)]);
    let share = list(t.get(59).unwrap_or(&share_default))?;
    let share_count = number(item(share, 0)?)? as usize;
    if share.len() != 1 + share_count {
        bail!(
            "the share request types declare {share_count} and hold {}",
            share.len() - 1
        );
    }
    let mut share_types = el("AllowedIncomingShareRequestTypes");
    for entry in &share[1..] {
        let typed = list(entry)?;
        if string(item(typed, 0)?)? != "#" || atom(item(typed, 1)?)? != SHARE_REQUEST_TYPE_CLASS_ID
        {
            bail!("a share request type is not typed: {}", short(entry));
        }
        let payload = list(item(typed, 2)?)?;
        if payload.len() != 6 || atom(item(payload, 0)?)? != "0" {
            bail!("a share request type has no known shape: {}", short(entry));
        }
        share_types.children.push(
            el("v8:Value")
                .attr("type", "app:AllowedIncomingShareRequestType")
                .child(leaf("app:mime", string(item(payload, 1)?)?))
                .child(leaf("app:uti", string(item(payload, 2)?)?))
                .child(leaf("app:ext", string(item(payload, 3)?)?))
                .child(
                    leaf("app:processingVariant", atom(item(payload, 4)?)?)
                        .attr("type", "xs:decimal"),
                )
                .child(leaf(
                    "app:isCustom",
                    match atom(item(payload, 5)?)? {
                        "0" => "false",
                        "1" => "true",
                        other => bail!("a share request type's custom flag holds {other}"),
                    },
                )),
        );
    }

    let interface_compatibility = match shape {
        ConfigurationShape::V76 => {
            let first = atom(item(t, 38)?)?;
            let second = atom(item(t, 62)?)?;
            let codes = first.parse::<u8>().ok().zip(second.parse::<u8>().ok());
            let mode = codes.and_then(|(a, b)| {
                // Stored single-byte scalar coordinates, not padded numbers.
                (first.len() == 1 && second.len() == 1)
                    .then(|| ibcmd_schema::configuration_root::V76InterfaceCompatibility::from_stored_codes(a, b))
                    .flatten()
            });
            let mode = mode.ok_or_else(|| {
                anyhow!("interface compatibility {first}/{second} has no known V76 pair")
            })?;
            if !mode.supports_xml_dialect(&context.version) {
                bail!(
                    "Configuration <InterfaceCompatibilityMode> {} requires XML 2.21; selected edition is {}",
                    mode.xml_name(),
                    context.version
                );
            }
            mode.xml_name()
        }
        _ => code(
            t,
            38,
            &[
                ("Version8_2", "0"),
                ("Version8_2EnableTaxi", "1"),
                ("TaxiEnableVersion8_2", "2"),
                ("Taxi", "3"),
            ],
        )?,
    };
    let modes = [("Use", "0"), ("UseWithWarnings", "1"), ("DontUse", "2")];

    let mut p = el("Properties");
    let mut push = |element: Element| p.children.push(element);
    push(leaf("Name", head.name.clone()));
    push(localized_element("Synonym", &head.synonym)?);
    push(leaf("Comment", xml_text(&head.comment)));
    // Field 44 is `ConfigurationExtensionPurpose`: `0` Patch, `2` AddOn.
    // `1` covers both Customization and a non-extension configuration, so it
    // is not printed.
    match atom(item(t, 44)?)? {
        "0" => push(leaf("ConfigurationExtensionPurpose", "Patch")),
        "2" => push(leaf("ConfigurationExtensionPurpose", "AddOn")),
        "1" => {}
        other => bail!("Configuration field 44 holds {other}, not a purpose"),
    }
    // Field 49 is `KeepMappingToExtendedConfigurationObjectsByIDs`: it is an
    // extension-root property (default `true`), and the platform never prints
    // it in a regular configuration's `Configuration.xml` — measured on 8.5.1
    // (fields 1 and 0 both export without the element) and on the 8.3.27
    // native corpus (field 1, no element). Extension roots are written by the
    // extension exporter, which prints the property from the same field.
    push(leaf("NamePrefix", xml_text(string(item(t, 2)?)?)));
    push(leaf(
        "ConfigurationExtensionCompatibilityMode",
        extension_compatibility,
    ));
    push(leaf(
        "DefaultRunMode",
        code(
            t,
            21,
            &[
                ("OrdinaryApplication", "0"),
                ("ManagedApplication", "1"),
                ("Auto", "2"),
            ],
        )?,
    ));
    push(use_purposes);
    // Field 3 (`1` Russian, `0` English; see the compiler's root layout).
    push(leaf(
        "ScriptVariant",
        code(t, 3, &[("English", "0"), ("Russian", "1")])?,
    ));
    push(
        el("DefaultRoles").children(
            roles
                .into_iter()
                .map(|role| leaf("xr:Item", role).attr("type", "xr:MDObjectRef")),
        ),
    );
    push(leaf("Vendor", xml_text(string(item(t, 14)?)?)));
    push(leaf("Version", xml_text(string(item(t, 15)?)?)));
    push(leaf(
        "UpdateCatalogAddress",
        xml_text(string(item(t, 16)?)?),
    ));
    push(leaf("IncludeHelpInContents", include_help_flag(t)?));
    push(leaf("UseManagedFormInOrdinaryApplication", flag(t, 28)?));
    push(leaf("UseOrdinaryFormInManagedApplication", flag(t, 29)?));
    push(reference_element(
        "AdditionalFullTextSearchDictionaries",
        t,
        18,
        context,
    )?);
    push(leaf(
        "CommonSettingsStorage",
        nil_or_reference(t, 22, "SettingsStorage", context)?,
    ));
    push(leaf(
        "ReportsUserSettingsStorage",
        nil_or_reference(t, 23, "SettingsStorage", context)?,
    ));
    push(leaf(
        "ReportsVariantsStorage",
        nil_or_reference(t, 24, "SettingsStorage", context)?,
    ));
    push(leaf(
        "FormDataSettingsStorage",
        nil_or_reference(t, 25, "SettingsStorage", context)?,
    ));
    push(leaf(
        "DynamicListsUserSettingsStorage",
        nil_or_reference(t, 34, "SettingsStorage", context)?,
    ));
    push(leaf(
        "URLExternalDataStorage",
        nil_or_reference(t, 55, "SettingsStorage", context)?,
    ));
    push(
        el("Content").children(
            content_refs
                .into_iter()
                .map(|item| leaf("xr:Item", item).attr("type", "xr:MDObjectRef")),
        ),
    );
    push(leaf(
        "DefaultReportForm",
        nil_or_reference(t, 30, "CommonForm", context)?,
    ));
    push(leaf(
        "DefaultReportVariantForm",
        nil_or_reference(t, 31, "CommonForm", context)?,
    ));
    push(leaf(
        "DefaultReportSettingsForm",
        nil_or_reference(t, 32, "CommonForm", context)?,
    ));
    push(leaf(
        "DefaultReportAppearanceTemplate",
        xml_text(string(item(t, 56)?)?),
    ));
    push(leaf(
        "DefaultDynamicListSettingsForm",
        nil_or_reference(t, 35, "CommonForm", context)?,
    ));
    // Field 37, written by `root.rs` (Управление задачами names
    // `CommonForm.ФормаПоиска` there).
    push(leaf(
        "DefaultSearchForm",
        nil_or_reference(t, 37, "CommonForm", context)?,
    ));
    for (name, index) in [
        ("DefaultDataHistoryChangeHistoryForm", 46),
        ("DefaultDataHistoryVersionDataForm", 47),
        ("DefaultDataHistoryVersionDifferencesForm", 48),
        ("DefaultCollaborationSystemUsersChoiceForm", 50),
    ] {
        push(leaf(
            name,
            nil_or_reference(t, index, "CommonForm", context)?,
        ));
    }
    if xml_2_21 {
        let auxiliary = [
            ("AuxiliaryReportForm", 69),
            ("AuxiliaryReportVariantForm", 70),
            ("AuxiliaryReportSettingsForm", 71),
            ("AuxiliaryDynamicListSettingsForm", 72),
            ("AuxiliaryDataHistoryChangeHistoryForm", 73),
            ("AuxiliaryDataHistoryVersionDataForm", 74),
            ("AuxiliaryDataHistoryVersionDifferencesForm", 75),
            ("AuxiliaryCollaborationSystemUsersChoiceForm", 76),
        ];
        if t.len() > 76 {
            for (name, index) in auxiliary {
                push(leaf(
                    name,
                    nil_or_reference(t, index, "CommonForm", context)?,
                ));
            }
        } else {
            for (name, _) in auxiliary {
                push(el(name));
            }
        }
    }
    push(el("RequiredMobileApplicationPermissions"));
    push(functionalities);
    push(reference_element(
        "StandaloneConfigurationRestrictionRoles",
        t,
        52,
        context,
    )?);
    push(mobile_application_urls(t, 54)?);
    push(share_types);
    // A tuple older than 8.5 read by 8.5 gets the defaults 8.5 gives such a
    // configuration (ERP УХ); the 8.5 tuple stores either БСП's set or those
    // same defaults (`v76_defaults_of_8_3`), checked above.
    let tuple_8_5_1 = shape == ConfigurationShape::V76 && !v76_defaults_of_8_3(t)?;
    if xml_2_21 {
        if t.len() > 66 {
            push(leaf(
                "MainClientApplicationWindowInterfaceVariant",
                code(t, 66, &[("NavigationLeft", "0"), ("NavigationTop", "1")])?,
            ));
        } else {
            push(leaf(
                "MainClientApplicationWindowInterfaceVariant",
                "NavigationLeft",
            ));
        }
        if t.len() > 63 {
            push(leaf(
                "ClientApplicationTheme",
                code(t, 63, &[("Auto", "0"), ("Light", "1"), ("Dark", "2")])?,
            ));
        } else {
            push(leaf("ClientApplicationTheme", "Auto"));
        }
    }
    push(leaf(
        "MainClientApplicationWindowMode",
        code(
            t,
            45,
            &[
                ("Normal", "0"),
                ("Workplace", "1"),
                ("FullscreenWorkplace", "2"),
                ("Kiosk", "3"),
                ("EmbeddedWorkplace", "4"),
            ],
        )?,
    ));
    if xml_2_21 {
        push(leaf(
            "ClientApplicationWindowsOpenVariant",
            if t.len() > 67 {
                code(
                    t,
                    67,
                    &[("OpenDataInTabs", "0"), ("OpenDataInDialogs", "1")],
                )?
            } else {
                "OpenDataInDialogs"
            },
        ));
    }
    push(leaf(
        "DefaultInterface",
        nil_or_reference(t, 11, "Interface", context)?,
    ));
    if xml_2_21 {
        if shape == ConfigurationShape::V76 {
            push(localized_element("Caption", item(t, 64)?)?);
            push(localized_element("ShortCaption", item(t, 65)?)?);
        } else {
            push(el("Caption"));
            push(el("ShortCaption"));
        }
    }
    push(leaf(
        "DefaultStyle",
        nil_or_reference(t, 9, "Style", context)?,
    ));
    push(leaf(
        "DefaultLanguage",
        nil_or_reference(t, 10, "Language", context)?,
    ));
    // Field 4 is the detailed text, 5 the brief one.
    push(localized_element("BriefInformation", item(t, 5)?)?);
    push(localized_element("DetailedInformation", item(t, 4)?)?);
    push(localized_element("Copyright", item(t, 6)?)?);
    push(localized_element("VendorInformationAddress", item(t, 7)?)?);
    push(localized_element(
        "ConfigurationInformationAddress",
        item(t, 8)?,
    )?);
    // Field 57 is `BinaryDataStorageMode`: `1` is Use, `0` DontUse.
    // Field 60 is `BinaryDataBlockStorageUseMode` with the inverted sense:
    // `0` is Use, `1` DontUse. Both layouts print them right after
    // `DataLockControlMode` (the 8.3.27 native export of a filled 2.20 tree
    // and the 8.5.1 export agree).
    let mut binary_data = Vec::new();
    if t.len() > 57 {
        if atom(item(t, 57)?)? == "1" {
            binary_data.push(leaf("BinaryDataStorageMode", "Use"));
        }
        if t.len() > 60 && atom(item(t, 60)?)? == "0" {
            binary_data.push(leaf("BinaryDataBlockStorageUseMode", "Use"));
        }
    }
    // Field 17 is `DataLockControlMode`: `1` is Managed, `0` Automatic.
    // Field 19 is `ObjectAutonumerationMode`: `1` NotAutoFree, `0` AutoFree.
    push(leaf(
        "DataLockControlMode",
        code(
            t,
            17,
            &[
                ("Automatic", "0"),
                ("Managed", "1"),
                ("AutomaticAndManaged", "2"),
            ],
        )?,
    ));
    for element in binary_data.drain(..) {
        push(element);
    }
    push(leaf(
        "ObjectAutonumerationMode",
        code(t, 19, &[("AutoFree", "0"), ("NotAutoFree", "1")])?,
    ));
    push(leaf("ModalityUseMode", code(t, 36, &modes)?));
    push(leaf(
        "SynchronousPlatformExtensionAndAddInCallUseMode",
        code(t, 41, &modes)?,
    ));
    push(leaf("InterfaceCompatibilityMode", interface_compatibility));
    if xml_2_21 {
        // Field 68 is `Version85InterfaceMigrationMode`: `0` Use, `1` DontUse.
        let migration = if t.len() > 68 {
            atom(item(t, 68)?)? == "0"
        } else {
            tuple_8_5_1
        };
        push(leaf(
            "Version85InterfaceMigrationMode",
            if migration { "Use" } else { "DontUse" },
        ));
    }
    // Field 58 is `DatabaseTablespacesUseMode` (`0` Use, `1` DontUse) while
    // the compatibility is 8.3.22 or older; from 8.3.23 the platform ignores
    // the stored value and prints `DontUse` (measured on 8.3.27 and 8.5.1).
    let tablespaces_use = compat_26 <= 80322 && t.len() > 58 && atom(item(t, 58)?)? == "0";
    push(leaf(
        "DatabaseTablespacesUseMode",
        if tablespaces_use { "Use" } else { "DontUse" },
    ));
    push(leaf("CompatibilityMode", compatibility));
    // `DefaultConstantsForm` is stored in the CommonForm section header, not
    // in the properties tuple; the platform prints it back when set.
    let default_constants_form = match parsed.default_constants_form.as_deref() {
        Some(uuid) => reference_name(uuid, &context.names)?,
        None => String::new(),
    };
    push(leaf("DefaultConstantsForm", default_constants_form));

    let mut internal = el("InternalInfo");
    for (class_id, object_id) in &parsed.contained {
        internal.children.push(
            el("xr:ContainedObject")
                .child(leaf("xr:ClassId", *class_id))
                .child(leaf("xr:ObjectId", object_id.clone())),
        );
    }
    let children = child_objects(&parsed, context)?;
    Ok(el("Configuration")
        .attr("uuid", parsed.uuid)
        .child(internal)
        .child(p)
        .child(children))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::super::brace::{Brace, parse_row};
    use super::super::super::export::{ExportContext, NameIndex, export_descriptor, object_names};
    use super::super::super::objects::parts::compatibility;
    use super::super::super::{DescriptorContext, compile_descriptor};
    use super::super::{FUNCTIONALITIES, SECTIONS};
    use super::{
        ConfigurationShape, configuration_service_facts, replace_child_roster, stored_shape,
        top_level_objects,
    };

    const NAMESPACES: &str = r#"xmlns="http://v8.1c.ru/8.3/MDClasses" xmlns:app="http://v8.1c.ru/8.2/managed-application/core" xmlns:cfg="http://v8.1c.ru/8.1/data/enterprise/current-config" xmlns:cmi="http://v8.1c.ru/8.2/managed-application/cmi" xmlns:ent="http://v8.1c.ru/8.1/data/enterprise" xmlns:lf="http://v8.1c.ru/8.2/managed-application/logform" xmlns:style="http://v8.1c.ru/8.1/data/ui/style" xmlns:sys="http://v8.1c.ru/8.1/data/ui/fonts/system" xmlns:v8="http://v8.1c.ru/8.1/data/core" xmlns:v8ui="http://v8.1c.ru/8.1/data/ui" xmlns:web="http://v8.1c.ru/8.1/data/ui/colors/web" xmlns:win="http://v8.1c.ru/8.1/data/ui/colors/windows" xmlns:xen="http://v8.1c.ru/8.3/xcf/enums" xmlns:xpr="http://v8.1c.ru/8.3/xcf/predef" xmlns:xr="http://v8.1c.ru/8.3/xcf/readable" xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance""#;

    fn file(lines: &[String]) -> String {
        let mut text = format!(
            "\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<MetaDataObject {NAMESPACES} version=\"2.20\">\r\n"
        );
        for line in lines {
            text.push_str(line);
            text.push_str("\r\n");
        }
        text.push_str("</MetaDataObject>");
        text
    }

    /// A configuration goes XML -> row -> XML and comes back byte for byte,
    /// and its row lists the objects it names.
    #[test]
    fn a_configuration_round_trips_through_its_row() {
        let root = std::env::temp_dir().join(format!(
            "ibcmd-export-configuration-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or_default()
        ));
        let _scratch = crate::test_scratch::TestScratch::adopt(&root);
        fs::create_dir_all(root.join("Languages")).unwrap();
        let language_uuid = "22222222-2222-2222-2222-222222222222";
        fs::write(
            root.join("Languages").join("Русский.xml"),
            file(&[
                format!("\t<Language uuid=\"{language_uuid}\">"),
                "\t\t<Properties>".into(),
                "\t\t\t<Name>Русский</Name>".into(),
                "\t\t\t<Synonym/>".into(),
                "\t\t\t<Comment/>".into(),
                "\t\t\t<LanguageCode>ru</LanguageCode>".into(),
                "\t\t</Properties>".into(),
                "\t</Language>".into(),
            ]),
        )
        .unwrap();

        let mut lines = vec![
            "\t<Configuration uuid=\"11111111-1111-1111-1111-111111111111\">".to_string(),
            "\t\t<InternalInfo>".into(),
        ];
        for (index, section) in SECTIONS.iter().enumerate() {
            lines.push("\t\t\t<xr:ContainedObject>".into());
            lines.push(format!(
                "\t\t\t\t<xr:ClassId>{}</xr:ClassId>",
                section.class_id
            ));
            lines.push(format!(
                "\t\t\t\t<xr:ObjectId>00000000-0000-0000-0000-00000000000{}</xr:ObjectId>",
                index + 2
            ));
            lines.push("\t\t\t</xr:ContainedObject>".into());
        }
        lines.push("\t\t</InternalInfo>".into());
        for line in [
            "<Properties>",
            "\t<Name>C</Name>",
            "\t<Synonym>",
            "\t\t<v8:item>",
            "\t\t\t<v8:lang>ru</v8:lang>",
            "\t\t\t<v8:content>Конфигурация \"C\"</v8:content>",
            "\t\t</v8:item>",
            "\t</Synonym>",
            "\t<Comment/>",
            "\t<NamePrefix/>",
            "\t<ConfigurationExtensionCompatibilityMode>Version8_3_27</ConfigurationExtensionCompatibilityMode>",
            "\t<DefaultRunMode>ManagedApplication</DefaultRunMode>",
            "\t<UsePurposes>",
            "\t\t<v8:Value xsi:type=\"app:ApplicationUsePurpose\">PlatformApplication</v8:Value>",
            "\t</UsePurposes>",
            "\t<ScriptVariant>Russian</ScriptVariant>",
            "\t<DefaultRoles/>",
            "\t<Vendor>Фирма</Vendor>",
            "\t<Version>1.0.0.1</Version>",
            "\t<UpdateCatalogAddress/>",
            "\t<IncludeHelpInContents>true</IncludeHelpInContents>",
            "\t<UseManagedFormInOrdinaryApplication>true</UseManagedFormInOrdinaryApplication>",
            "\t<UseOrdinaryFormInManagedApplication>false</UseOrdinaryFormInManagedApplication>",
            "\t<AdditionalFullTextSearchDictionaries/>",
            "\t<CommonSettingsStorage/>",
            "\t<ReportsUserSettingsStorage/>",
            "\t<ReportsVariantsStorage/>",
            "\t<FormDataSettingsStorage/>",
            "\t<DynamicListsUserSettingsStorage/>",
            "\t<URLExternalDataStorage/>",
            "\t<Content/>",
            "\t<DefaultReportForm/>",
            "\t<DefaultReportVariantForm/>",
            "\t<DefaultReportSettingsForm/>",
            "\t<DefaultReportAppearanceTemplate/>",
            "\t<DefaultDynamicListSettingsForm/>",
            "\t<DefaultSearchForm/>",
            "\t<DefaultDataHistoryChangeHistoryForm/>",
            "\t<DefaultDataHistoryVersionDataForm/>",
            "\t<DefaultDataHistoryVersionDifferencesForm/>",
            "\t<DefaultCollaborationSystemUsersChoiceForm/>",
            "\t<RequiredMobileApplicationPermissions/>",
            "\t<UsedMobileApplicationFunctionalities>",
        ] {
            lines.push(format!("\t\t{line}"));
        }
        for (id, name) in FUNCTIONALITIES {
            let used = matches!(id, 0 | 18 | 25);
            lines.push("\t\t\t\t<app:functionality>".into());
            lines.push(format!(
                "\t\t\t\t\t<app:functionality>{name}</app:functionality>"
            ));
            lines.push(format!("\t\t\t\t\t<app:use>{used}</app:use>"));
            lines.push("\t\t\t\t</app:functionality>".into());
        }
        for line in [
            "\t</UsedMobileApplicationFunctionalities>",
            "\t<StandaloneConfigurationRestrictionRoles/>",
            "\t<MobileApplicationURLs/>",
            "\t<AllowedIncomingShareRequestTypes/>",
            "\t<MainClientApplicationWindowMode>Normal</MainClientApplicationWindowMode>",
            "\t<DefaultInterface/>",
            "\t<DefaultStyle/>",
            "\t<DefaultLanguage>Language.Русский</DefaultLanguage>",
            "\t<BriefInformation/>",
            "\t<DetailedInformation/>",
            "\t<Copyright/>",
            "\t<VendorInformationAddress/>",
            "\t<ConfigurationInformationAddress/>",
            "\t<DataLockControlMode>Managed</DataLockControlMode>",
            "\t<ObjectAutonumerationMode>NotAutoFree</ObjectAutonumerationMode>",
            "\t<ModalityUseMode>UseWithWarnings</ModalityUseMode>",
            "\t<SynchronousPlatformExtensionAndAddInCallUseMode>Use</SynchronousPlatformExtensionAndAddInCallUseMode>",
            "\t<InterfaceCompatibilityMode>TaxiEnableVersion8_2</InterfaceCompatibilityMode>",
            "\t<DatabaseTablespacesUseMode>DontUse</DatabaseTablespacesUseMode>",
            "\t<CompatibilityMode>Version8_3_27</CompatibilityMode>",
            "\t<DefaultConstantsForm/>",
            "</Properties>",
            "<ChildObjects>",
            "\t<Language>Русский</Language>",
            "</ChildObjects>",
        ] {
            lines.push(format!("\t\t{line}"));
        }
        lines.push("\t</Configuration>".into());
        let xml = file(&lines);
        let path = root.join("Configuration.xml");
        fs::write(&path, &xml).unwrap();

        let descriptor_context = DescriptorContext::new(&root, "2.20").unwrap();
        let row = compile_descriptor("Configuration", &path, xml.as_bytes(), &descriptor_context)
            .unwrap();
        let context = ExportContext {
            names: NameIndex::from_config_index(&descriptor_context.index),
            version: "2.20".to_string(),
            compat: compatibility(&descriptor_context),
        };
        assert_eq!(
            export_descriptor("Configuration", &row, &context).unwrap(),
            xml
        );
        // The row a native import stages: the compatibility in field 26 is the
        // configuration's own (8.3.24), the extension compatibility in field 43
        // is the platform's edition.
        let text = String::from_utf8(row.clone()).unwrap();
        let staged = text.replacen("80327", "80324", 1);
        assert_ne!(staged, text);
        let exported = export_descriptor("Configuration", staged.as_bytes(), &context).unwrap();
        assert!(exported.contains("<CompatibilityMode>Version8_3_24</CompatibilityMode>"));
        assert!(exported.contains(
            "<ConfigurationExtensionCompatibilityMode>Version8_3_27</ConfigurationExtensionCompatibilityMode>"
        ));
        assert_eq!(exported.replace("Version8_3_24", "Version8_3_27"), xml);
        // A non-staged V68 row storing an older compatibility in both fields 26
        // and 43 still prints the reading platform's edition for
        // ConfigurationExtensionCompatibilityMode (matching native 8.3.27.2214).
        let older_v68 = text.replace("80327", "80321");
        assert_ne!(older_v68, text);
        let exported_older =
            export_descriptor("Configuration", older_v68.as_bytes(), &context).unwrap();
        assert!(exported_older.contains("<CompatibilityMode>Version8_3_21</CompatibilityMode>"));
        assert!(exported_older.contains(
            "<ConfigurationExtensionCompatibilityMode>Version8_3_27</ConfigurationExtensionCompatibilityMode>"
        ));
        // Legacy `Version8_1` stores `1` in field 26 while field 43 keeps the
        // platform's extension compatibility mode.
        let staged_v81 = text.replacen("80327", "1", 1);
        assert_ne!(staged_v81, text);
        let exported_v81 =
            export_descriptor("Configuration", staged_v81.as_bytes(), &context).unwrap();
        assert!(exported_v81.contains("<CompatibilityMode>Version8_1</CompatibilityMode>"));
        assert!(exported_v81.contains(
            "<ConfigurationExtensionCompatibilityMode>Version8_3_27</ConfigurationExtensionCompatibilityMode>"
        ));
        let service_v81 =
            configuration_service_facts(&parse_row(staged_v81.as_bytes()).unwrap()).unwrap();
        assert_eq!(service_v81.compatibility, 1);
        let tree = parse_row(&row).unwrap();
        let service = configuration_service_facts(&tree).unwrap();
        assert_eq!(service.uuid, "11111111-1111-1111-1111-111111111111");
        assert_eq!(service.name, "C");
        assert!(service.include_help_in_contents);
        assert_eq!(service.compatibility, 80327);
        assert_eq!(
            service.children,
            [("Language".into(), vec![language_uuid.into()])]
        );
        assert_eq!(
            service.synonym,
            Brace::List(vec![
                Brace::num(1),
                Brace::str("ru"),
                Brace::str("Конфигурация \"C\""),
            ])
        );
        assert!(configuration_service_facts(&Brace::List(vec![])).is_err());
        let names = object_names("Configuration", &tree).unwrap();
        assert_eq!(names.uuid, "11111111-1111-1111-1111-111111111111");
        assert_eq!(names.full_name, "Configuration");
        assert_eq!(
            top_level_objects(&tree).unwrap(),
            vec![("Language".to_string(), language_uuid.to_string())]
        );

        // Simulate removing the language from a CF-loaded configuration. Its
        // extension compatibility and opaque footer belong to the stored row.
        let staged = staged.replace("{0,\"\",\"\"}", "{1,\"\",\"\"},\r\n{42}");
        let removed = xml.replace("<Language>Русский</Language>", "").replace(
            "<CompatibilityMode>Version8_3_27",
            "<CompatibilityMode>Version8_3_24",
        );
        let compiled = compile_descriptor(
            "Configuration",
            &path,
            removed.as_bytes(),
            &descriptor_context,
        )
        .unwrap();
        let grafted = replace_child_roster(staged.as_bytes(), &compiled).unwrap();
        let expected = staged.replace(&format!(",1,{language_uuid}}}"), ",0}");
        assert_ne!(expected, staged);
        assert_eq!(grafted, expected.as_bytes());

        // Round-trip DataLockControlMode (`Automatic`, `AutomaticAndManaged`),
        // ObjectAutonumerationMode (`AutoFree`), and non-empty `<Content>`.
        for (lock_mode, autonum, content) in [
            (
                "Automatic",
                "AutoFree",
                "\t\t\t<Content>\r\n\t\t\t\t<xr:Item xsi:type=\"xr:MDObjectRef\">Language.Русский</xr:Item>\r\n\t\t\t</Content>",
            ),
            ("AutomaticAndManaged", "NotAutoFree", "\t\t\t<Content/>"),
        ] {
            let variant = xml
                .replace(
                    "<DataLockControlMode>Managed</DataLockControlMode>",
                    &format!("<DataLockControlMode>{lock_mode}</DataLockControlMode>"),
                )
                .replace(
                    "<ObjectAutonumerationMode>NotAutoFree</ObjectAutonumerationMode>",
                    &format!("<ObjectAutonumerationMode>{autonum}</ObjectAutonumerationMode>"),
                )
                .replace("\t\t\t<Content/>", content);
            assert_ne!(variant, xml);
            let compiled = compile_descriptor(
                "Configuration",
                &path,
                variant.as_bytes(),
                &descriptor_context,
            )
            .unwrap();
            assert_eq!(
                export_descriptor("Configuration", &compiled, &context).unwrap(),
                variant
            );
        }
    }

    #[test]
    fn a_roster_edit_preserves_the_properties_and_footer_of_other_stored_shapes() {
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/file-infobase");
        for (dir, dialect, shape) in [
            ("empty-xml-8.3.27", "2.20", ConfigurationShape::V67),
            ("empty-xml-8.5.1", "2.21", ConfigurationShape::V76),
        ] {
            let root = fixtures.join(dir);
            let path = root.join("Configuration.xml");
            let context = DescriptorContext::new(&root, dialect).unwrap();
            let xml = fs::read_to_string(&path).unwrap();
            let xml = if shape == ConfigurationShape::V67 {
                xml.replace("Version8_3_27", "Version8_3_24")
            } else {
                xml
            };
            let without_language = xml.replace("<Language>Русский</Language>", "");
            assert_ne!(without_language, xml);
            let compile = |xml: &str| {
                let bytes =
                    compile_descriptor("Configuration", &path, xml.as_bytes(), &context).unwrap();
                assert_eq!(stored_shape(&parse_row(&bytes).unwrap()).unwrap(), shape);
                bytes
            };
            let with_cf_footer = |bytes| {
                let text = String::from_utf8(bytes).unwrap();
                let text_with_footer = text.replace("{0,\"\",\"\"}", "{1,\"\",\"\"},\r\n{42}");
                assert_ne!(text_with_footer, text);
                text_with_footer.into_bytes()
            };
            let original = with_cf_footer(compile(&xml));
            let compiled = compile(&without_language);
            let grafted = replace_child_roster(&original, &compiled).unwrap();
            assert_eq!(grafted, with_cf_footer(compiled), "{shape:?}");
        }
    }
}
