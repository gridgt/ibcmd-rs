//! `config-compare`: the platform's `/CompareCfg` over the three sources this
//! program can read without a temporary XML tree.
//!
//! The command syntax follows the platform's `/CompareCfg` parameters. The
//! only extensions are an XML tree as a `File` path and JSON as a report
//! format; everything else keeps the platform's names and values.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use clap::{Args, ValueEnum};
use ibcmd_apply_check::apply_check::source::{
    DatabaseOptions, Source, load_source, read_cf_objects, source_from_path,
};
use ibcmd_apply_check::apply_check::{
    ConfigurationObjects, MappingRule, ObjectDiff, ObjectOp, TreeDiff, TreeObject,
    diff_objects_by, read_tree_objects_with,
};
use ibcmd_cf::archive::decode_packed_archive;
use ibcmd_config_compare::body_text;
use ibcmd_config_compare::text::{ReportType, Texts};
use ibcmd_config_compare::{
    BodyNode, BodyTextInfo, MAIN_VS_FILE_TEXTS, Property, PropertyNode, RUSSIAN_TEXTS, Report,
    Russian, Status, attach_body_property, build_report, diff_bodies, render_text, role_label,
};
use ibcmd_core::artifact::StorageProfileId;
use ibcmd_core::limits::ResourceLimits;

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
    /// A file with the list of objects to compare (not implemented yet).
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

/// The `Ext` files of a `.cf`, by object uuid and path relative to `Ext`.
fn cf_ext_files(path: &Path) -> Result<BTreeMap<String, BTreeMap<String, Vec<u8>>>> {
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
    let dir = std::env::temp_dir().join(format!(
        "ibcmd-rs-bodies-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir)
        .with_context(|| format!("failed to create {}", dir.display()))?;
    let _scratch = ScratchDir(dir.clone());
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
        if !object.ext.is_empty() {
            out.insert(object.uuid.clone(), object.ext.clone());
        }
    }
    Ok(out)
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
            let ext = cf_ext_files(path)?;
            for object in objects.objects.values_mut() {
                if let Some(files) = ext.get(&object.uuid) {
                    object.ext = files.clone();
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
    let present = diff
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
        });
    }
    diff.objects
        .sort_by(|left, right| left.name.cmp(&right.name));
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
fn body_node(body: &BodyNode, info: BodyTextInfo) -> Option<PropertyNode> {
    let label = role_label(&body.role)?;
    Some(PropertyNode {
        name: label.to_owned(),
        change: Some(body_property(body, label)),
        variants: Vec::new(),
        children: Vec::new(),
        body_text: Some(info),
    })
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
    let label = role_label("Help")?;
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
) -> Option<PropertyNode> {
    if matches!(body.role.as_str(), "AdditionalIndexes" | "Picture") {
        return body_node(
            body,
            BodyTextInfo {
                lines: Vec::new(),
                always_brief: true,
                marker: None,
            },
        );
    }
    if body.role == "Help" {
        return render_help(body, old, new, texts);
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
    )
}

/// Adds the rendered body properties to the report.
fn attach_body_text(report: &mut Report, bodies: &[(BodyNode, PropertyNode)]) {
    for (body, property) in bodies {
        attach_body_property(
            report,
            &body.object,
            property.clone(),
            body.role == "Module",
        );
    }
}

/// Runs `config-compare`; the process exit code.
pub fn run(args: &ConfigCompareArgs) -> Result<()> {
    if args.objects.is_some() {
        bail!("`-Objects` is not implemented yet");
    }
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
    // The pair report always has the main configuration on the left
    // and a file on the right, whatever the left source is (a tree,
    // a `.cf` or a database). The report labels are the same for
    // all three, so every source pairing renders byte-identically.
    let texts = if args.second_configuration_type == ConfigurationType::File {
        &MAIN_VS_FILE_TEXTS
    } else {
        &RUSSIAN_TEXTS
    };
    let bodies = if args.bodies {
        diff_bodies(&old, &new)
            .into_iter()
            .filter_map(|body| {
                render_body(&body, &old, &new, texts).map(|text| (body, text))
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let body_nodes = bodies
        .iter()
        .map(|(body, _)| body.clone())
        .collect::<Vec<_>>();
    let mut diff = diff_objects_by(&old, &new, rule);
    if args.bodies {
        add_body_only_objects(&mut diff, &old, &new, &body_nodes);
    }
    let mut report = build_report(&diff, &Russian);
    if args.bodies {
        report.bodies = body_nodes;
        attach_body_text(&mut report, &bodies);
    }
    match args.report_format {
        ReportFormatArg::Txt => {
            let report_type = match args.report_type {
                ReportTypeArg::Brief => ReportType::Brief,
                ReportTypeArg::Full => ReportType::Full,
            };
            let text = render_text(&report, report_type, texts).replace('\n', "\r\n");
            write_report_file(args.report_file.as_deref(), &utf16le(&text))?;
        }
        ReportFormatArg::Json => {
            let text = serde_json::to_string_pretty(&report)?;
            write_report_file(args.report_file.as_deref(), text.as_bytes())?;
        }
        ReportFormatArg::Mxl => unreachable!("refused above"),
    }
    Ok(())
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
