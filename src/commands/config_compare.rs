//! `config-compare`: the platform's `/CompareCfg` over the three sources this
//! program can read without a temporary XML tree.
//!
//! The command syntax follows the platform's `/CompareCfg` parameters. The
//! only extensions are an XML tree as a `File` path and JSON as a report
//! format; everything else keeps the platform's names and values.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use clap::{Args, ValueEnum};
use ibcmd_apply_check::apply_check::bodies::{merge_exported, undecoded_body_files};
use ibcmd_apply_check::apply_check::source::{
    DatabaseOptions, Source, load_source, read_cf_objects, source_from_path,
};
use ibcmd_apply_check::apply_check::{
    ConfigurationObjects, MappingRule, read_tree_objects_from_files, read_tree_objects_with,
};
use ibcmd_cf::archive::decode_packed_archive;
use ibcmd_config_compare::build::{BuildOptions, ObjectSelection, build_report_for};
use ibcmd_config_compare::text::{ReportType, Texts};
use ibcmd_config_compare::{
    ENGLISH_MAIN_VS_FILE_TEXTS, ENGLISH_TEXTS, Labels, MAIN_VS_FILE_TEXTS, RUSSIAN_TEXTS, Report,
    Russian, render_text,
};
use ibcmd_core::artifact::StorageProfileId;
use ibcmd_core::limits::ResourceLimits;
use ibcmd_dump::mssql_dump::{FileSink, export_packed_entries_to_sink};
use ibcmd_xml::{XmlElement, XmlNode};

use crate::legacy_version::InfobaseConfigSourceVersion;

/// A [`FileSink`] that keeps every exported file in memory, keyed by the
/// `/`-separated path below the in-memory root.
#[derive(Default)]
struct MemoryFiles {
    root: PathBuf,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl MemoryFiles {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            files: Mutex::new(BTreeMap::new()),
        }
    }

    fn take(&self) -> BTreeMap<String, Vec<u8>> {
        self.files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl FileSink for MemoryFiles {
    fn accept(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        let relative = path.strip_prefix(&self.root).unwrap_or(path);
        let key = relative
            .components()
            .map(|component| component.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        self.files
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key, bytes.to_vec());
        Ok(())
    }
}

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
    /// Platform whose `/CompareCfg` the report reproduces: a release
    /// (`8.3.27`, `8.5.1`) or an exact build (`8.5.1.1150`). Given one, a
    /// configuration compatibility equal to this release prints as
    /// `Не используется` / `None`; without it every compatibility prints
    /// explicitly (`Версия 8.3.27`).
    #[arg(long)]
    pub platform: Option<String>,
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

/// The descriptors of a `.cf` with its bodies read straight from the stored
/// rows: `<uuid>.<suffix>` -> role -> `Ext` file, with no exported tree.
fn cf_with_bodies(path: &Path, xml_version: Option<&str>) -> Result<ConfigurationObjects> {
    let mut objects = read_cf_objects(path, xml_version)?;
    let input = std::fs::metadata(path)
        .with_context(|| format!("failed to read the size of `{}`", path.display()))?;
    let limits = ResourceLimits::for_input_bytes(input.len());
    let profile = StorageProfileId::parse("storage:cf-cli")
        .map_err(|error| anyhow::anyhow!("invalid CF storage profile: {error}"))?;
    let file = std::fs::File::open(path)
        .with_context(|| format!("failed to open `{}`", path.display()))?;
    let archive = decode_packed_archive(file, limits, profile)
        .with_context(|| format!("failed to read packed CF archive `{}`", path.display()))?;
    // The Interface body is a `.0` record the source exporter does not decode;
    // the bodies layer keeps it keyed by owner as `Interface.bin`.
    let undecoded = undecoded_body_files(
        &objects,
        archive
            .entries()
            .iter()
            .map(|entry| (entry.name(), entry.payload())),
    );
    // The family decoders run exactly as for a folder export, but every file
    // goes to the sink: no output directory is created or written.
    let memory_root = Path::new("ibcmd-rs-memory");
    let sink = Arc::new(MemoryFiles::new(memory_root));
    export_packed_entries_to_sink(
        archive
            .entries()
            .iter()
            .map(|entry| (entry.name().to_owned(), entry.payload().to_vec()))
            .collect(),
        memory_root,
        InfobaseConfigSourceVersion::V2_20,
        sink.clone(),
    )
    .with_context(|| format!("failed to decode the bodies of {}", path.display()))?;
    let files = sink.take();
    let exported = read_tree_objects_from_files(&files, true)?;
    let configuration_ext = exported
        .objects
        .values()
        .find(|object| object.kind == "Configuration")
        .map(|object| object.ext.clone())
        .unwrap_or_default();
    merge_exported(&mut objects, exported, memory_root);
    if let Some(configuration) = objects
        .objects
        .values_mut()
        .find(|object| object.kind == "Configuration")
    {
        for (path, bytes) in configuration_ext {
            configuration.ext.entry(path).or_insert(bytes);
        }
    }
    for object in objects.objects.values_mut() {
        if let Some(files) = undecoded.get(&object.uuid) {
            object.ext.extend(files.clone());
        }
    }
    Ok(objects)
}

/// Loads a source; with `bodies` an XML tree reads its `Ext` folders and a
/// `.cf` reads its stored body rows. A database keeps descriptors only for
/// now.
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
        Source::Cf(path) => cf_with_bodies(path, options.xml_version),
        Source::Database { .. } => load_source(source, Some(options)),
    }
}

/// The platform's `-Objects` list: the full names it compares, each with the
/// `includeChildObjects` flag that brings its subordinates in too.
/// Reads the platform's `-Objects` list: full names with the
/// `includeChildObjects` flag. The selection itself is the library's data.
fn read_selection(path: &Path) -> Result<ObjectSelection> {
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
    Ok(ObjectSelection::new(entries))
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
    let platform = args
        .platform
        .as_deref()
        .map(platform_compatibility)
        .transpose()?;
    let (mut russian, mut english) = match args.sides {
        Some(SidesArg::FirstSecond) => (*RUSSIAN_TEXTS, *ENGLISH_TEXTS),
        Some(SidesArg::MainFile) => (*MAIN_VS_FILE_TEXTS, *ENGLISH_MAIN_VS_FILE_TEXTS),
        None if args.first_configuration_type == ConfigurationType::MainConfiguration
            && args.second_configuration_type == ConfigurationType::File =>
        {
            (*MAIN_VS_FILE_TEXTS, *ENGLISH_MAIN_VS_FILE_TEXTS)
        }
        None => (*RUSSIAN_TEXTS, *ENGLISH_TEXTS),
    };
    russian.platform_compatibility = platform;
    english.platform_compatibility = platform;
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
                for (code, texts) in [("ru", &russian), ("en", &english)] {
                    let report = build_for_texts(args, &old, &new, rule, texts)?;
                    let text = render_text(&report, report_type, texts).replace('\n', "\r\n");
                    write_report_file(Some(&language_report_path(path, code)), &utf16le(&text))?;
                }
            } else {
                let texts = if language == "en" { &english } else { &russian };
                let report = build_for_texts(args, &old, &new, rule, texts)?;
                let text = render_text(&report, report_type, texts).replace('\n', "\r\n");
                write_report_file(args.report_file.as_deref(), &utf16le(&text))?;
            }
        }
        ReportFormatArg::Json => {
            let report = build_for_texts(args, &old, &new, rule, &russian)?;
            let text = serde_json::to_string_pretty(&report)?;
            write_report_file(args.report_file.as_deref(), text.as_bytes())?;
        }
        ReportFormatArg::Mxl => unreachable!("refused above"),
    }
    Ok(())
}

/// `8.3.27`, `8.5.1` or `8.5.1.1150` -> the packed release the rows store
/// (`80327`, `80501`). The bundled registry names the supported builds; a
/// plain release outside it still has an unambiguous packed form for the
/// report's compatibility wording.
fn platform_compatibility(text: &str) -> Result<u32> {
    if let Ok(platform) = ibcmd_platform::parse(text) {
        return Ok(platform.compatibility_packed());
    }
    let release = text
        .split('.')
        .take(3)
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>();
    match release.as_deref() {
        Ok([major, minor, patch]) => Ok(major * 10000 + minor * 100 + patch),
        _ => bail!("invalid `--platform {text}`: expected a version such as 8.3.27 or 8.5.1.1150"),
    }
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
        Some(path) => Some(read_selection(path)?),
        None => None,
    };
    let options = BuildOptions {
        selection: selection.as_ref(),
        report_type: match args.report_type {
            ReportTypeArg::Brief => ReportType::Brief,
            ReportTypeArg::Full => ReportType::Full,
        },
        bodies: args.bodies,
        mapping: rule,
        sides_main_file: matches!(args.sides, Some(SidesArg::MainFile))
            || (args.sides.is_none()
                && args.first_configuration_type == ConfigurationType::MainConfiguration
                && args.second_configuration_type == ConfigurationType::File),
    };
    Ok(build_report_for(old, new, texts, &options))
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
