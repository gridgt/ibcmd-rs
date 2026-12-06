//! `config-compare`: the platform's `/CompareCfg` over the three sources this
//! program can read without a temporary XML tree.
//!
//! The command syntax follows the platform's `/CompareCfg` parameters. The
//! only extensions are an XML tree as a `File` path and JSON as a report
//! format; everything else keeps the platform's names and values.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use clap::{Args, ValueEnum};
use ibcmd_apply_check::apply_check::source::{
    DatabaseOptions, Source, load_source, read_cf_objects, source_from_path,
};
use ibcmd_apply_check::apply_check::{
    CommandModule, ConfigurationObjects, MappingRule, ObjectDiff, ObjectOp, TreeDiff, TreeObject,
    child_kinds, diff_objects_by, read_tree_objects_with,
};
use ibcmd_cf::archive::decode_packed_archive;
use ibcmd_config_compare::body_text;
use ibcmd_config_compare::text::{ReportType, Texts};
use ibcmd_config_compare::{
    BodyFileNode, BodyNode, BodyTextInfo, ENGLISH_MAIN_VS_FILE_TEXTS, ENGLISH_TEXTS, English,
    Inline, Labels, Language, MAIN_VS_FILE_TEXTS, Property, PropertyNode, RUSSIAN_TEXTS, Report,
    ReportVocabulary, Russian, Status, add_mapping_reference_changes, attach_body_property,
    build_report, configuration_name, configuration_right_label, content_group, diff_bodies,
    expand_inline_children, kinds_are_english, render_text, rights_text,
    sort_configuration_properties,
};
use ibcmd_core::artifact::StorageProfileId;
use ibcmd_core::limits::ResourceLimits;
use ibcmd_schema::configuration_rights::CONFIGURATION_RIGHT_ORDER;
use ibcmd_xml::{XmlElement, XmlNode};

use crate::legacy_version::InfobaseConfigSourceVersion;

/// The platform's `/FirstConfigurationType` and `/SecondConfigurationType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ConfigurationType {
    #[value(name = "MainConfiguration")]
    MainConfiguration,
    #[value(name = "DBConfiguration")]
    DbConfiguration,
    #[value(name = "VendorConfiguration")]
    VendorConfiguration,
    #[value(name = "ExtensionConfiguration")]
    ExtensionConfiguration,
    #[value(name = "ExtensionDBConfiguration")]
    ExtensionDbConfiguration,
    #[value(name = "ConfigurationRepository")]
    ConfigurationRepository,
    #[value(name = "ExtensionConfigurationRepository")]
    ExtensionConfigurationRepository,
    #[value(name = "File")]
    File,
}

/// The platform's `/MappingRule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum MappingRuleArg {
    #[value(name = "ByObjectName")]
    ByObjectName,
    #[value(name = "ByObjectIDs")]
    ByObjectIds,
}

/// The platform's `/ReportType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ReportTypeArg {
    #[value(name = "Brief")]
    Brief,
    #[value(name = "Full")]
    Full,
}

/// Which side names the text report prints. `MainFile` is the platform's
/// main-configuration-versus-file pairing; `FirstSecond` is its File-versus-File
/// pairing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SidesArg {
    #[value(name = "main-file")]
    MainFile,
    #[value(name = "first-second")]
    FirstSecond,
}

/// The platform's `/ReportFormat`, plus this program's JSON extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ReportFormatArg {
    #[value(name = "txt")]
    Txt,
    #[value(name = "mxl")]
    Mxl,
    #[value(name = "json")]
    Json,
}

/// The arguments of `config-compare`, named after `/CompareCfg`.
#[derive(Debug, Args)]
pub struct ConfigCompareArgs {
    /// First configuration type: File, DBConfiguration, ...
    #[arg(long = "FirstConfigurationType", value_name = "TYPE")]
    pub first_configuration_type: ConfigurationType,
    /// Additional identifier of the first configuration.
    #[arg(long = "FirstName", value_name = "NAME")]
    pub first_name: Option<String>,
    /// A `.cf` file or an XML tree for the first configuration.
    #[arg(long = "FirstFile", value_name = "PATH")]
    pub first_file: Option<PathBuf>,
    /// Configuration-repository version of the first configuration.
    #[arg(long = "FirstVersion", value_name = "VERSION")]
    pub first_version: Option<String>,

    /// Second configuration type: File, DBConfiguration, ...
    #[arg(long = "SecondConfigurationType", value_name = "TYPE")]
    pub second_configuration_type: ConfigurationType,
    /// Additional identifier of the second configuration.
    #[arg(long = "SecondName", value_name = "NAME")]
    pub second_name: Option<String>,
    /// A `.cf` file or an XML tree for the second configuration.
    #[arg(long = "SecondFile", value_name = "PATH")]
    pub second_file: Option<PathBuf>,
    /// Configuration-repository version of the second configuration.
    #[arg(long = "SecondVersion", value_name = "VERSION")]
    pub second_version: Option<String>,

    /// Object pairing: by names (platform default) or by internal ids.
    #[arg(
        long = "MappingRule",
        value_name = "RULE",
        default_value = "ByObjectName"
    )]
    pub mapping_rule: MappingRuleArg,
    /// A file with the list of objects to compare (`<Objects>` XML, as the
    /// platform's `/CompareCfg -Objects` takes).
    #[arg(long = "Objects", value_name = "FILE")]
    pub objects: Option<PathBuf>,
    /// Include changed subordinate objects in the report.
    #[arg(long = "IncludeChangedObjects")]
    pub include_changed_objects: bool,
    /// Include deleted subordinate objects in the report.
    #[arg(long = "IncludeDeletedObjects")]
    pub include_deleted_objects: bool,
    /// Include added subordinate objects in the report.
    #[arg(long = "IncludeAddedObjects")]
    pub include_added_objects: bool,

    /// Report type: Brief or Full.
    #[arg(long = "ReportType", value_name = "TYPE")]
    pub report_type: ReportTypeArg,
    /// Report format: txt, mxl (not implemented) or json (extension).
    #[arg(long = "ReportFormat", value_name = "FORMAT")]
    pub report_format: ReportFormatArg,
    /// Report file. With no file the report goes to stdout.
    #[arg(long = "ReportFile", value_name = "FILE")]
    pub report_file: Option<PathBuf>,
    /// Side names: `main-file` (default) or `first-second` for two files.
    #[arg(long = "Sides", value_name = "SIDES")]
    pub sides: Option<SidesArg>,
    /// Report language: `ru` (default) or `en`.
    #[arg(long = "Language", value_name = "CODE")]
    pub language: Option<String>,
    /// The platform's `/Len`: shorthand for `--Language en`.
    #[arg(long = "Len")]
    pub len: bool,
    /// Write the Russian and English reports next to each other.
    #[arg(long = "BothLanguages")]
    pub both_languages: bool,

    /// SQL Server name for a DBConfiguration source.
    #[arg(long, default_value = "localhost")]
    pub server: String,
    /// Database for a DBConfiguration source.
    #[arg(long)]
    pub database: Option<String>,
    /// SQL Server login; Windows authentication when omitted.
    #[arg(long)]
    pub sql_user: Option<String>,
    /// SQL Server password. Prefer --sql-pwd-env for shell history.
    #[arg(long)]
    pub sql_pwd: Option<String>,
    /// Environment variable containing the SQL Server password.
    #[arg(long, default_value = "IBCMD_DB_PSW")]
    pub sql_pwd_env: String,
    /// XML dialect to decode with: 2.20 or 2.21.
    #[arg(long)]
    pub xml_version: Option<String>,
    /// Also read and compare the objects' `Ext` files (modules, help,
    /// additional indexes, rights, pictures, templates, ...). The text report
    /// gains the implemented body sections and JSON gains a `bodies` list.
    #[arg(long)]
    pub bodies: bool,
}

fn source_of(
    kind: ConfigurationType,
    file: Option<&Path>,
    database: Option<&str>,
    name: Option<&str>,
    version: Option<&str>,
) -> Result<Source> {
    match kind {
        ConfigurationType::File => {
            let file = file.ok_or_else(|| anyhow::anyhow!("`File` needs --FirstFile/--SecondFile"))?;
            source_from_path(file)
        }
        ConfigurationType::DbConfiguration => {
            let database = database
                .ok_or_else(|| anyhow::anyhow!("`DBConfiguration` needs --database"))?;
            Ok(Source::Database {
                database: database.to_owned(),
            })
        }
        ConfigurationType::MainConfiguration => bail!(
            "MainConfiguration is not implemented yet; use DBConfiguration for the active configuration"
        ),
        ConfigurationType::VendorConfiguration
        | ConfigurationType::ExtensionConfiguration
        | ConfigurationType::ExtensionDbConfiguration
        | ConfigurationType::ConfigurationRepository
        | ConfigurationType::ExtensionConfigurationRepository => bail!(
            "`{:?}` is not implemented; supported sources are File and DBConfiguration",
            kind
        ),
    }
    .map(|source| {
        let _ = (name, version);
        source
    })
}

/// A temporary export directory removed when the body read finishes, even on
/// an error. The comparison itself still writes nothing; this is the bridge
/// to the existing family decoders until they expose body rows directly.
struct ScratchDir(PathBuf);

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The files under the exported tree's root `Ext`, by `Ext`-relative path.
///
/// The configuration's own assets (`Ext/ManagedApplicationModule.bsl`, ...)
/// live there. They are read directly because an older CF may fail to export
/// `Configuration.xml`: the tree then has no `Configuration` object to hang
/// those files on, and they would be dropped.
fn root_ext_files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else if let Ok(relative) = path.strip_prefix(base) {
                if let Ok(bytes) = std::fs::read(&path) {
                    out.insert(relative.to_string_lossy().replace('\\', "/"), bytes);
                }
            }
        }
    }
    let ext = dir.join("Ext");
    let mut out = BTreeMap::new();
    if ext.is_dir() {
        walk(&ext, &ext, &mut out);
    }
    out
}

/// The `Ext` files of a `.cf`, by object uuid and path relative to `Ext`, plus
/// the exported tree's root `Ext` files.
fn cf_ext_files(
    path: &Path,
) -> Result<(
    BTreeMap<String, BTreeMap<String, Vec<u8>>>,
    BTreeMap<String, Vec<u8>>,
    BTreeMap<String, CommandModule>,
)> {
    let input = std::fs::metadata(path)
        .with_context(|| format!("failed to read the size of `{}`", path.display()))?;
    let limits = ResourceLimits::for_input_bytes(input.len());
    let profile = StorageProfileId::parse("storage:cf-cli")
        .map_err(|error| anyhow::anyhow!("invalid CF storage profile: {error}"))?;
    let file = std::fs::File::open(path)
        .with_context(|| format!("failed to open `{}`", path.display()))?;
    let archive = decode_packed_archive(file, limits, profile)
        .with_context(|| format!("failed to read packed CF archive `{}`", path.display()))?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("ibcmd-rs-bodies-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let _scratch = ScratchDir(dir.clone());
    // The Interface body is a `.0` record the source exporter does not decode;
    // keep its packed bytes keyed by object, for the Interface object below.
    let mut interface_bodies = BTreeMap::new();
    for entry in archive.entries() {
        if let Some(base) = entry.name().strip_suffix(".0") {
            interface_bodies.insert(base.to_string(), entry.payload().to_vec());
        }
    }
    crate::extension::export_packed_cf_archive_to_source(
        archive,
        &dir,
        true,
        InfobaseConfigSourceVersion::V2_20,
    )
    .with_context(|| format!("failed to export the bodies of {}", path.display()))?;
    let exported = read_tree_objects_with(&dir, true)?;
    let mut out = BTreeMap::new();
    for object in exported.objects.values() {
        let mut files = object.ext.clone();
        // A form stores its module inside the binary `Form.bin` container; the
        // platform compares the module source, not the container.
        if matches!(object.kind.as_str(), "Form" | "CommonForm") {
            if let Some(module) = form_module_text(&files) {
                files.insert("Module.bsl".to_owned(), module);
            }
            // The form layout is the other half of a stored form; the module
            // is compared separately. TODO: an ordinary form's `{27,...}`
            // layout can differ only in its record version while the form is
            // the same; the platform decodes it, this comparison does not.
            if let Some(layout) = form_layout_text(&files) {
                files.insert("FormLayout.bin".to_owned(), layout);
            }
        }
        // An Interface's body is a `.0` row the source exporter leaves
        // undecoded; compare the native bytes as the platform does.
        if object.kind == "Interface"
            && let Some(packed) = interface_bodies.get(&object.uuid)
        {
            let bytes = ibcmd_module_blob::inflate_raw(packed).unwrap_or_else(|_| packed.clone());
            files.insert("Interface.bin".to_owned(), bytes);
        }
        if files.is_empty() {
            continue;
        }
        out.insert(object.uuid.clone(), files);
    }
    // A command has no descriptor row of its own: its module lives under the
    // owner's `Commands/<name>/Ext` folder. The owner's descriptor XML names
    // the command and holds its uuid.
    let mut commands = BTreeMap::new();
    for object in exported.objects.values() {
        let Some(owner_dir) = object.rel.strip_suffix(".xml") else {
            continue;
        };
        let commands_dir = dir.join(owner_dir).join("Commands");
        let Ok(entries) = std::fs::read_dir(&commands_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let module_path = entry.path().join("Ext").join("CommandModule.bsl");
            let Ok(module) = std::fs::read(&module_path) else {
                continue;
            };
            let element = object
                .element
                .child("ChildObjects")
                .and_then(|children| {
                    children.children.iter().find(|child| {
                        child.name == "Command"
                            && child
                                .path(&["Properties", "Name"])
                                .map(|node| node.text.trim() == name)
                                .unwrap_or(false)
                    })
                })
                .cloned();
            let Some(element) = element else {
                continue;
            };
            let uuid = element
                .attr("uuid")
                .unwrap_or_default()
                .to_ascii_lowercase();
            commands.insert(
                uuid,
                CommandModule {
                    object: format!("{}.Command.{name}", object.name),
                    element,
                    module,
                },
            );
        }
    }
    Ok((out, root_ext_files(&dir), commands))
}

/// The module source of a form: its `Form/Module.bsl` when the tree already
/// holds it, else the `module` element of the binary `Form.bin` container.
fn form_module_text(files: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
    if let Some(text) = files.get("Form/Module.bsl") {
        return Some(text.clone());
    }
    let blob = files.get("Form.bin")?;
    ibcmd_module_blob::v8_container::parse_v8_container(blob)
        .ok()?
        .into_iter()
        .find(|element| element.name == "module")
        .map(|element| element.data)
}

/// The layout half of a form: the `form` element of a binary `Form.bin`
/// container, or a managed `Form.xml`; the module is compared separately.
fn form_layout_text(files: &BTreeMap<String, Vec<u8>>) -> Option<Vec<u8>> {
    if let Some(xml) = files.get("Form.xml") {
        let mut xml = xml.clone();
        drop_usual_form_behavior(&mut xml);
        return Some(xml);
    }
    let blob = files.get("Form.bin")?;
    // The `form` member is the layout itself (`{27,...}`); the module is a
    // sibling member, compared separately.
    let mut data = ibcmd_module_blob::v8_container::parse_v8_container(blob)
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

/// Loads a source; with `bodies` an XML tree reads its `Ext` folders and a
/// `.cf` exports them through the existing family decoders. A database keeps
/// descriptors only for now.
fn load_with_bodies(
    source: &Source,
    options: &DatabaseOptions<'_>,
    bodies: bool,
) -> Result<ConfigurationObjects> {
    if !bodies {
        return load_source(source, Some(options));
    }
    match source {
        Source::Tree(root) => read_tree_objects_with(root, true),
        Source::Cf(path) => {
            let mut objects = read_cf_objects(path, options.xml_version)?;
            let (ext, root_ext, commands) = cf_ext_files(path)?;
            objects.commands = commands;
            for object in objects.objects.values_mut() {
                if let Some(files) = ext.get(&object.uuid) {
                    object.ext = files.clone();
                }
            }
            // The root `Ext` belongs to the configuration. A tree that could
            // not write `Configuration.xml` has no object carrying those
            // files, so attach them to the Configuration descriptor here.
            if !root_ext.is_empty() {
                for object in objects.objects.values_mut() {
                    if object.kind == "Configuration" {
                        for (path, bytes) in &root_ext {
                            object
                                .ext
                                .entry(path.clone())
                                .or_insert_with(|| bytes.clone());
                        }
                    }
                }
            }
            Ok(objects)
        }
        Source::Database { .. } => load_source(source, Some(options)),
    }
}

fn by_uuid(objects: &ConfigurationObjects) -> BTreeMap<&str, &TreeObject> {
    objects
        .objects
        .values()
        .map(|object| (object.uuid.as_str(), object))
        .collect()
}

/// A body-only object is absent from the descriptor diff; add it so the
/// report prints its `***` header at the sorted position.
fn add_body_only_objects(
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
fn add_missing_ancestors(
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

/// The platform's `-Objects` list: the full names it compares, each with the
/// `includeChildObjects` flag that brings its subordinates in too.
struct Selection {
    entries: Vec<(String, bool)>,
}

impl Selection {
    fn read(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path)
            .with_context(|| format!("failed to read the object list {}", path.display()))?;
        let document = ibcmd_xml::XmlReader::from_slice(&bytes)
            .with_context(|| format!("failed to parse the object list {}", path.display()))?;
        let attribute = |element: &XmlElement, local: &str| -> Option<String> {
            element
                .attributes()
                .iter()
                .find_map(|attribute| match attribute.kind() {
                    ibcmd_xml::AttributeKind::Ordinary(name) if name.local() == local => {
                        Some(attribute.value().to_owned())
                    }
                    _ => None,
                })
        };
        let mut entries = Vec::new();
        for node in document.root().children().iter() {
            let XmlNode::Element(element) = node else {
                continue;
            };
            let local = element.name().local();
            if local != "Object" && local != "Configuration" {
                continue;
            }
            let full = if local == "Configuration" {
                <Russian as Labels>::kind(&Russian, "Configuration").to_owned()
            } else {
                attribute(element, "fullName").unwrap_or_default()
            };
            if full.is_empty() {
                continue;
            }
            let children = attribute(element, "includeChildObjects").as_deref() == Some("true");
            entries.push((full, children));
        }
        Ok(Self { entries })
    }

    fn contains(&self, localized: &str) -> bool {
        self.entries.iter().any(|(full, children)| {
            localized == full || (*children && localized.starts_with(&format!("{full}.")))
        })
    }

    /// Whether the list names the configuration itself: only then does the
    /// platform print its header above the listed objects.
    fn includes_configuration(&self, kinds: &dyn Labels) -> bool {
        let configuration = kinds.kind("Configuration");
        self.entries.iter().any(|(full, _)| full == configuration)
    }
}

/// The full name as the `-Objects` list spells it: the kind names in the
/// configuration's language (`Справочник.X`, not `Catalog.X`).
fn localized_name(canonical: &str, labels: &dyn Labels) -> String {
    let segments = canonical.split('.').collect::<Vec<_>>();
    let mut out = Vec::new();
    let mut index = 0;
    while index + 1 < segments.len() {
        out.push(labels.kind(segments[index]).to_owned());
        out.push(segments[index + 1].to_owned());
        index += 2;
    }
    if index < segments.len() {
        out.push(labels.kind(segments[index]).to_owned());
    }
    out.join(".")
}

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
fn render_body(
    body: &BodyNode,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    texts: &Texts,
    brief: bool,
) -> Option<PropertyNode> {
    if body.role == "HomePageWorkArea" {
        return render_home_page_work_area(body, old, new, texts, brief);
    }
    if body.role == "Rights" && !brief {
        if let Some(node) = render_rights(body, old, new, texts) {
            return Some(node);
        }
    }
    if body.role == "ClientApplicationInterface" && !brief {
        if let Some(node) = render_client_interface(body, old, new, texts) {
            return Some(node);
        }
    }
    if body.role == "StandaloneConfigurationContent" {
        return render_standalone_content(body, old, new, texts, brief);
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
    ) {
        return body_node(
            body,
            BodyTextInfo {
                lines: Vec::new(),
                always_brief: true,
                marker: None,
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
                },
                texts,
                brief,
            )
        });
    }
    if body.role == "Flowchart" {
        return render_flowchart(body, old, new, texts);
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

/// The home page's columns of item references. The 8.5 layout names the
/// columns (`LeftColumn`, `RightColumn`); the 8.3 layout repeats `Column`.
fn work_area_columns(bytes: Option<Vec<u8>>, texts: &Texts) -> Vec<Vec<String>> {
    let Some(bytes) = bytes else {
        return Vec::new();
    };
    let Ok(document) = ibcmd_xml::XmlReader::from_slice(&bytes) else {
        return Vec::new();
    };
    let root = document.root();
    let left = xml_child(root, "LeftColumn");
    let right = xml_child(root, "RightColumn");
    if left.is_some() || right.is_some() {
        return vec![column_items(left, texts), column_items(right, texts)];
    }
    xml_children(root, "Column")
        .into_iter()
        .map(|column| column_items(Some(column), texts))
        .collect()
}

fn column_items(column: Option<&XmlElement>, texts: &Texts) -> Vec<String> {
    let Some(column) = column else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in xml_children(column, "Item") {
        let Some(form) = xml_child(item, "Form") else {
            continue;
        };
        let text = xml_text(form);
        let Some((kind, name)) = text.trim().split_once('.') else {
            continue;
        };
        let (_, prefix) = content_group(kind, texts.language);
        out.push(format!("{prefix}.{name}"));
    }
    out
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
    let mut objects = Vec::new();
    for name in names {
        // The rights tree measured here is the configuration's own; another
        // object's right list is not modelled, so the plain one-line body is
        // printed instead.
        let short = name.strip_prefix("Configuration.")?;
        let mut right_nodes = Vec::new();
        for right in CONFIGURATION_RIGHT_ORDER {
            let old_value = effective_right(&old_data, &name, right);
            let new_value = effective_right(&new_data, &name, right);
            if old_value == new_value {
                continue;
            }
            let label = configuration_right_label(right, texts.language).unwrap_or(right);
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
        if !right_nodes.is_empty() {
            objects.push(rights_group(
                short,
                vec![rights_group(words.rights, right_nodes, &body.role)],
                &body.role,
            ));
        }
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

/// One role's `Rights.xml`.
struct RightsData {
    set_for_new_objects: bool,
    objects: BTreeMap<String, BTreeMap<String, bool>>,
}

fn parse_rights(bytes: Option<Vec<u8>>) -> Option<RightsData> {
    let bytes = bytes?;
    let document = ibcmd_xml::XmlReader::from_slice(&bytes).ok()?;
    let root = document.root();
    let set_for_new_objects = xml_child(root, "setForNewObjects")
        .map(|element| xml_text(element).trim() == "true")
        .unwrap_or(false);
    let mut objects = BTreeMap::new();
    for object in xml_children(root, "object") {
        let name = xml_child(object, "name")
            .map(|element| xml_text(element).trim().to_owned())
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        let mut rights = BTreeMap::new();
        for right in xml_children(object, "right") {
            let right_name = xml_child(right, "name")
                .map(|element| xml_text(element).trim().to_owned())
                .unwrap_or_default();
            if right_name.is_empty() {
                continue;
            }
            let value = xml_child(right, "value")
                .map(|element| xml_text(element).trim() == "true")
                .unwrap_or(false);
            rights.insert(right_name, value);
        }
        objects.insert(name, rights);
    }
    Some(RightsData {
        set_for_new_objects,
        objects,
    })
}

fn effective_right(data: &RightsData, object: &str, right: &str) -> bool {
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

/// The platform's default interface: the section and functions panels on
/// top, nothing on the left. Measured on the 8.3.27 chart pair and the 8.5.1
/// default/non-default pair, each against an absent body.
const DEFAULT_TOP_PANELS: [&str; 2] = [
    "b553047f-c9aa-4157-978d-448ecad24248",
    "b2735bd3-d822-4430-ba59-c9e869693b24",
];

struct InterfacePanels {
    top: Vec<String>,
    left: Vec<String>,
}

/// The top and left panels of a client interface by their definition uuid.
/// An absent body is the platform's default interface.
fn interface_panels(bytes: Option<Vec<u8>>) -> InterfacePanels {
    let Some(bytes) = bytes else {
        return InterfacePanels {
            top: DEFAULT_TOP_PANELS
                .iter()
                .map(|id| (*id).to_owned())
                .collect(),
            left: Vec::new(),
        };
    };
    let Ok(document) = ibcmd_xml::XmlReader::from_slice(&bytes) else {
        return InterfacePanels {
            top: DEFAULT_TOP_PANELS
                .iter()
                .map(|id| (*id).to_owned())
                .collect(),
            left: Vec::new(),
        };
    };
    let root = document.root();
    let part = |name: &str| {
        xml_child(root, name)
            .map(|element| {
                xml_children(element, "panel")
                    .into_iter()
                    .filter_map(|panel| {
                        xml_child(panel, "uuid").map(|uuid| xml_text(uuid).trim().to_owned())
                    })
                    .filter(|uuid| !uuid.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    InterfacePanels {
        top: part("top"),
        left: part("left"),
    }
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
    let Ok(document) = ibcmd_xml::XmlReader::from_slice(&bytes) else {
        return groups;
    };
    for item in xml_children(document.root(), "UsedItem") {
        let Some(metadata) = xml_child(item, "Metadata") else {
            continue;
        };
        let text = xml_text(metadata);
        let Some((kind, name)) = text.trim().split_once('.') else {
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
fn xml_child<'a>(element: &'a XmlElement, local: &str) -> Option<&'a XmlElement> {
    element.children().iter().find_map(|node| match node {
        XmlNode::Element(child) if child.name().local() == local => Some(child),
        _ => None,
    })
}

/// The element children with the local name `local`.
fn xml_children<'a>(element: &'a XmlElement, local: &str) -> Vec<&'a XmlElement> {
    element
        .children()
        .iter()
        .filter_map(|node| match node {
            XmlNode::Element(child) if child.name().local() == local => Some(child),
            _ => None,
        })
        .collect()
}

/// The direct text of an element.
fn xml_text(element: &XmlElement) -> String {
    let mut out = String::new();
    for node in element.children() {
        match node {
            XmlNode::Text(text) => out.push_str(text.value()),
            XmlNode::CData(text) => out.push_str(text.value()),
            _ => {}
        }
    }
    out
}

fn body_file_path(body: &BodyNode, preferred: &str) -> String {
    body.files
        .iter()
        .map(|file| file.path.as_str())
        .find(|path| *path == preferred)
        .or_else(|| body.files.first().map(|file| file.path.as_str()))
        .unwrap_or(preferred)
        .to_owned()
}

/// The widths of a spreadsheet template's columns, by column index. A column
/// takes the width of the format its `formatIndex` names.
fn template_widths(bytes: Option<&[u8]>) -> Vec<i64> {
    let Some(bytes) = bytes else {
        return Vec::new();
    };
    let Ok(document) = ibcmd_xml::XmlReader::from_slice(bytes) else {
        return Vec::new();
    };
    let root = document.root();
    let formats = xml_children(root, "format")
        .into_iter()
        .map(|format| {
            xml_child(format, "width")
                .map(xml_text)
                .and_then(|width| width.trim().parse::<i64>().ok())
                .unwrap_or(0)
        })
        .collect::<Vec<_>>();
    let Some(columns) = xml_child(root, "columns") else {
        return Vec::new();
    };
    let size = xml_child(columns, "size")
        .map(xml_text)
        .and_then(|size| size.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let mut widths = vec![0i64; size];
    for item in xml_children(columns, "columnsItem") {
        let index = xml_child(item, "index")
            .map(xml_text)
            .and_then(|index| index.trim().parse::<usize>().ok());
        let format_index = xml_child(item, "column")
            .and_then(|column| xml_child(column, "formatIndex"))
            .map(xml_text)
            .and_then(|index| index.trim().parse::<usize>().ok());
        let (Some(index), Some(format_index)) = (index, format_index) else {
            continue;
        };
        if index >= widths.len() {
            widths.resize(index + 1, 0);
        }
        widths[index] = formats
            .get(format_index.saturating_sub(1))
            .copied()
            .unwrap_or(0);
    }
    widths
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

struct Flowchart {
    grid_enabled: bool,
    points: Vec<String>,
}

fn parse_flowchart(bytes: Option<&[u8]>) -> Flowchart {
    let default = Flowchart {
        grid_enabled: true,
        points: Vec::new(),
    };
    let Some(bytes) = bytes else {
        return default;
    };
    let Ok(document) = ibcmd_xml::XmlReader::from_slice(bytes) else {
        return default;
    };
    let root = document.root();
    let grid_enabled = xml_child(root, "GridEnabled")
        .map(|element| xml_text(element).trim() != "false")
        .unwrap_or(true);
    let mut points = Vec::new();
    if let Some(items) = xml_child(root, "Items") {
        for item in items.children().iter().filter_map(|node| match node {
            XmlNode::Element(element) => Some(element),
            _ => None,
        }) {
            let Some(properties) = xml_child(item, "Properties") else {
                continue;
            };
            let Some(name) = xml_child(properties, "Name") else {
                continue;
            };
            let name = xml_text(name).trim().to_owned();
            if !name.is_empty() {
                points.push(name);
            }
        }
    }
    Flowchart {
        grid_enabled,
        points,
    }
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
fn attach_body_text(report: &mut Report, bodies: &[(BodyNode, PropertyNode)]) {
    // The configuration's own assets are printed under the root header
    // `Конфигурация.<name>`, but the body diff keys them by the descriptor's
    // canonical kind `Configuration`. Resolve that one key to the root node.
    let configuration_full = report
        .objects
        .iter()
        .map(|node| node.full.clone())
        .find(|full| full.starts_with("Configuration."));
    for (body, property) in bodies {
        let full = if body.object == "Configuration" {
            configuration_full
                .clone()
                .unwrap_or_else(|| body.object.clone())
        } else {
            body.object.clone()
        };
        attach_body_property(report, &full, property.clone(), body.role == "Module");
    }
}

/// Runs `config-compare`; the process exit code.
pub fn run(args: &ConfigCompareArgs) -> Result<()> {
    if args.report_format == ReportFormatArg::Mxl {
        bail!("`-ReportFormat mxl` is not implemented yet; use txt or json");
    }
    let database_options = DatabaseOptions {
        server: &args.server,
        sql_user: args.sql_user.as_deref(),
        sql_pwd: args.sql_pwd.as_deref(),
        sql_pwd_env: &args.sql_pwd_env,
        xml_version: args.xml_version.as_deref(),
    };
    let old_source = source_of(
        args.first_configuration_type,
        args.first_file.as_deref(),
        args.database.as_deref(),
        args.first_name.as_deref(),
        args.first_version.as_deref(),
    )?;
    let new_source = source_of(
        args.second_configuration_type,
        args.second_file.as_deref(),
        args.database.as_deref(),
        args.second_name.as_deref(),
        args.second_version.as_deref(),
    )?;
    let old = load_with_bodies(&old_source, &database_options, args.bodies)?;
    let new = load_with_bodies(&new_source, &database_options, args.bodies)?;
    let rule = match args.mapping_rule {
        MappingRuleArg::ByObjectName => MappingRule::ByObjectName,
        MappingRuleArg::ByObjectIds => MappingRule::ByObjectIds,
    };
    let language = if args.len {
        "en".to_owned()
    } else {
        args.language.clone().unwrap_or_else(|| "ru".to_owned())
    };
    if !matches!(language.as_str(), "ru" | "en") {
        bail!("`--Language` supports `ru` and `en`");
    }
    if args.both_languages && args.report_format == ReportFormatArg::Json {
        bail!("`--BothLanguages` writes two text reports; use `--ReportFormat txt`");
    }
    // The pair report always has the main configuration on the left
    // and a file on the right, whatever the left source is (a tree,
    // a `.cf` or a database). The report labels are the same for
    // all three, so every source pairing renders byte-identically.
    let (russian, english) = if args.sides == Some(SidesArg::FirstSecond) {
        (&RUSSIAN_TEXTS, &ENGLISH_TEXTS)
    } else if args.first_configuration_type == ConfigurationType::MainConfiguration
        && args.second_configuration_type == ConfigurationType::File
    {
        (&MAIN_VS_FILE_TEXTS, &ENGLISH_MAIN_VS_FILE_TEXTS)
    } else {
        (&RUSSIAN_TEXTS, &ENGLISH_TEXTS)
    };
    match args.report_format {
        ReportFormatArg::Txt => {
            let report_type = match args.report_type {
                ReportTypeArg::Brief => ReportType::Brief,
                ReportTypeArg::Full => ReportType::Full,
            };
            if args.both_languages {
                let Some(path) = args.report_file.as_deref() else {
                    bail!("`--BothLanguages` needs `--ReportFile`");
                };
                for (code, texts) in [("ru", russian), ("en", english)] {
                    let report = build_for_texts(args, &old, &new, rule, texts)?;
                    let text = render_text(&report, report_type, texts).replace('\n', "\r\n");
                    write_report_file(Some(&language_report_path(path, code)), &utf16le(&text))?;
                }
            } else {
                let texts = if language == "en" { english } else { russian };
                let report = build_for_texts(args, &old, &new, rule, texts)?;
                let text = render_text(&report, report_type, texts).replace('\n', "\r\n");
                write_report_file(args.report_file.as_deref(), &utf16le(&text))?;
            }
        }
        ReportFormatArg::Json => {
            let report = build_for_texts(args, &old, &new, rule, russian)?;
            let text = serde_json::to_string_pretty(&report)?;
            write_report_file(args.report_file.as_deref(), text.as_bytes())?;
        }
        ReportFormatArg::Mxl => unreachable!("refused above"),
    }
    Ok(())
}

/// The report with one language's body lines: the descriptor tree is the same
/// for every language, while modules and help pages render their own words.
fn build_for_texts(
    args: &ConfigCompareArgs,
    old: &ConfigurationObjects,
    new: &ConfigurationObjects,
    rule: MappingRule,
    texts: &Texts,
) -> Result<Report> {
    let selection = match args.objects.as_deref() {
        Some(path) => Some(Selection::read(path)?),
        None => None,
    };
    let report_code = if texts.language == Language::English {
        "en"
    } else {
        "ru"
    };
    // Metadata kind names follow the configuration's language; property
    // names follow the report's.
    let kinds: &dyn Labels = if kinds_are_english(old, report_code) {
        &English
    } else {
        &Russian
    };
    let properties: &dyn Labels = if texts.language == Language::English {
        &English
    } else {
        &Russian
    };
    let vocabulary = ReportVocabulary { kinds, properties };
    let keep = |name: &str| {
        selection
            .as_ref()
            .is_none_or(|selection| selection.contains(&localized_name(name, kinds)))
    };
    let brief = args.report_type == ReportTypeArg::Brief;
    let bodies = if args.bodies {
        diff_bodies(old, new)
            .into_iter()
            .filter(|body| keep(&body.object))
            .filter_map(|body| render_body(&body, old, new, texts, brief).map(|text| (body, text)))
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    // In `Brief` the platform names a form's change once: `Форма` stands for
    // the module, the layout, or both. Keep the layout body (a single line)
    // and drop the module one when the same form has both.
    let bodies = if brief {
        merge_brief_form_bodies(bodies)
    } else {
        bodies
    };
    let mut bodies = bodies;
    // A command has no descriptor row of its own: its module lives under the
    // owner's `Commands/<name>/Ext` folder and is compared by bytes.
    let mut command_diffs = Vec::new();
    for (uuid, before) in &old.commands {
        let Some(after) = new.commands.get(uuid) else {
            continue;
        };
        if before.module == after.module {
            continue;
        }
        let body = BodyNode {
            object: before.object.clone(),
            uuid: uuid.clone(),
            role: "CommandModule".to_owned(),
            status: Status::Changed,
            files: vec![BodyFileNode {
                path: "CommandModule.bsl".to_owned(),
                status: Status::Changed,
                first_len: Some(before.module.len()),
                second_len: Some(after.module.len()),
            }],
        };
        let text_diff = body_text::diff(Some(&before.module), Some(&after.module));
        let info = BodyTextInfo {
            lines: body_text::render(&text_diff, texts),
            always_brief: false,
            marker: None,
        };
        if let Some(text) = body_node(&body, info, texts, brief) {
            bodies.push((body, text));
        }
        command_diffs.push(ObjectDiff {
            kind: "Command".to_owned(),
            name: before.object.clone(),
            id: uuid.clone(),
            file_name: String::new(),
            op: ObjectOp::Changed,
            changes: Vec::new(),
            before_element: Some(before.element.clone()),
            after_element: Some(after.element.clone()),
            order_changed: false,
            placeholder: false,
            expanded: false,
        });
    }
    let body_nodes = bodies
        .iter()
        .map(|(body, _)| body.clone())
        .collect::<Vec<_>>();
    let mut diff = diff_objects_by(old, new, rule);
    if rule == MappingRule::ByObjectIds {
        add_mapping_reference_changes(old, new, &mut diff);
    }
    expand_inline_children(&mut diff);
    // A command's descriptor is inline in its owner and already expanded; the
    // module body alone needs an object node of its own.
    let present = diff
        .objects
        .iter()
        .map(|object| object.name.clone())
        .collect::<BTreeSet<_>>();
    for object in command_diffs {
        if !present.contains(&object.name) {
            diff.objects.push(object);
        }
    }
    diff.objects.retain(|object| keep(&object.name));
    if args.bodies {
        add_body_only_objects(&mut diff, old, new, &body_nodes);
    }
    add_missing_ancestors(&mut diff, old, new);
    add_order_changes(&mut diff, old, new, &body_nodes);
    // The order pass adds unchanged objects of the first configuration and
    // knows nothing of the object list: keep only what the list names and the
    // ancestor headers a selected child needs.
    if selection.is_some() {
        retain_selected(&mut diff, &keep);
    }
    // The platform prints objects of one kind in the configuration's own
    // order, not alphabetically. Sort last: a parent added for a changed
    // child takes its ranked place too.
    sort_by_configuration_order(&mut diff, old, new);
    let mut report = build_report(&diff, &vocabulary);
    // The platform prints the configuration's own name even when its root
    // descriptor did not change; the diff alone does not carry it.
    if let Some(name) = configuration_name(old) {
        report.root = Some((vocabulary.kind("Configuration").to_owned(), name));
    }
    report.nested = selection.is_none();
    // A list that leaves the configuration itself out has no header above
    // the listed objects; one that names it keeps the header, as the
    // platform does.
    report.root_header = selection
        .as_ref()
        .is_none_or(|selection| selection.includes_configuration(kinds));
    if args.bodies {
        report.bodies = body_nodes;
        attach_body_text(&mut report, &bodies);
        // A body's root property belongs at the place its tag has in the
        // configuration element, not after the properties it was appended to.
        sort_configuration_properties(&mut report, &diff, &vocabulary);
    }
    Ok(report)
}

/// Drops the objects an object list did not select. The order pass adds the
/// unchanged objects of the first configuration, so it is filtered here; a
/// `placeholder` added as a selected child's ancestor stays.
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

/// Drops a form's module body in `Brief` when the same form also has a
/// layout body: the platform prints both as one `Форма` line.
fn merge_brief_form_bodies(bodies: Vec<(BodyNode, PropertyNode)>) -> Vec<(BodyNode, PropertyNode)> {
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

/// Orders the diff by the configuration's own order: the platform reports
/// the objects of one kind in the order the configuration lists them, not
/// alphabetically. Objects the first configuration lacks take their place
/// from the second one, after the first one's objects.
fn sort_by_configuration_order(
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
fn add_order_changes(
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

/// `report.txt` becomes `report.ru.txt` and `report.en.txt`.
fn language_report_path(path: &Path, language: &str) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("report");
    match path.extension().and_then(|extension| extension.to_str()) {
        Some(extension) => path.with_file_name(format!("{stem}.{language}.{extension}")),
        None => path.with_file_name(format!("{stem}.{language}")),
    }
}

fn write_report_file(path: Option<&Path>, bytes: &[u8]) -> Result<()> {
    match path {
        Some(path) => std::fs::write(path, bytes)
            .with_context(|| format!("failed to write the report to {}", path.display())),
        None => {
            // The platform always names a file; this program also allows a
            // report on stdout, which is not an intermediate file.
            use std::io::Write;
            std::io::stdout().write_all(bytes)?;
            Ok(())
        }
    }
}

fn utf16le(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(2 + text.len() * 2);
    out.extend_from_slice(&[0xFF, 0xFE]);
    for unit in text.encode_utf16() {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ibcmd_apply_check::apply_check::Element;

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
        add_order_changes(&mut diff, &old, &new, &[]);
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
        let configuration = Selection {
            entries: vec![("Конфигурация".to_owned(), false)],
        };
        assert!(configuration.includes_configuration(&Russian));
        let catalog = Selection {
            entries: vec![("Справочник.A".to_owned(), true)],
        };
        assert!(!catalog.includes_configuration(&Russian));
    }
}
