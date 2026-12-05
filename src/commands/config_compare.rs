//! `config-compare`: the platform's `/CompareCfg` over the three sources this
//! program can read without a temporary XML tree.
//!
//! The command syntax follows the platform's `/CompareCfg` parameters. The
//! only extensions are an XML tree as a `File` path and JSON as a report
//! format; everything else keeps the platform's names and values.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::{Args, ValueEnum};
use ibcmd_apply_check::apply_check::source::{
    DatabaseOptions, Source, load_source, source_from_path,
};
use ibcmd_apply_check::apply_check::{MappingRule, diff_objects_by};
use ibcmd_config_compare::text::ReportType;
use ibcmd_config_compare::{MAIN_VS_FILE_TEXTS, RUSSIAN_TEXTS, Russian, build_report, render_text};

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
    let old = source_of(
        args.first_configuration_type,
        args.first_file.as_deref(),
        args.database.as_deref(),
        args.first_name.as_deref(),
        args.first_version.as_deref(),
    )?;
    let new = source_of(
        args.second_configuration_type,
        args.second_file.as_deref(),
        args.database.as_deref(),
        args.second_name.as_deref(),
        args.second_version.as_deref(),
    )?;
    let old = load_source(&old, Some(&database_options))?;
    let new = load_source(&new, Some(&database_options))?;
    let rule = match args.mapping_rule {
        MappingRuleArg::ByObjectName => MappingRule::ByObjectName,
        MappingRuleArg::ByObjectIds => MappingRule::ByObjectIds,
    };
    let diff = diff_objects_by(&old, &new, rule);
    let report = build_report(&diff, &Russian);
    match args.report_format {
        ReportFormatArg::Txt => {
            let report_type = match args.report_type {
                ReportTypeArg::Brief => ReportType::Brief,
                ReportTypeArg::Full => ReportType::Full,
            };
            // The pair report always has the main configuration on the left
            // and a file on the right, whatever the left source is (a tree,
            // a `.cf` or a database). The platform labels are the same for
            // all three, so every source pairing renders byte-identically.
            let texts = if args.second_configuration_type == ConfigurationType::File {
                &MAIN_VS_FILE_TEXTS
            } else {
                &RUSSIAN_TEXTS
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
