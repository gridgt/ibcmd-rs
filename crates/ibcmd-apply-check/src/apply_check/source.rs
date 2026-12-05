//! The one loading seam of the comparison: an XML tree, a `.cf` or the
//! active configuration of a database, all brought to [`ConfigurationObjects`].
//!
//! Nothing here writes a temporary file. A `.cf` is decoded from its packed
//! storage image in memory; a database is read from `Config`; an XML tree is
//! only read. The comparison and the report never see which of the three
//! produced the objects.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use ibcmd_cf::archive::{PackedCfArchive, decode_packed_archive};
use ibcmd_core::artifact::StorageProfileId;
use ibcmd_core::limits::ResourceLimits;
use ibcmd_module_blob::inflate_raw;

use crate::metadata_model::brace::parse_row;
use crate::sql::{SqlExec, SqlOptions};

use super::plan::{self, Decoder};
use super::roles::{RowName, parse_row_name};
use super::trees::{ConfigurationObjects, read_tree_objects};

/// A source named the way the platform's `/CompareCfg` names it: a file
/// (`File`, `.cf` or an XML tree) or the active configuration of a database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Tree(PathBuf),
    Cf(PathBuf),
    Database { database: String },
}

/// The connection options a `Database` source needs. They are borrowed so
/// the caller keeps the password out of the source name.
#[derive(Debug, Clone, Copy)]
pub struct DatabaseOptions<'a> {
    pub server: &'a str,
    pub sql_user: Option<&'a str>,
    pub sql_pwd: Option<&'a str>,
    pub sql_pwd_env: &'a str,
    pub xml_version: Option<&'a str>,
}

impl<'a> DatabaseOptions<'a> {
    pub fn new(server: &'a str) -> Self {
        Self {
            server,
            sql_user: None,
            sql_pwd: None,
            sql_pwd_env: "IBCMD_DB_PSW",
            xml_version: None,
        }
    }
}

/// A path is an XML tree when it is a directory, a `.cf` when it is a file.
/// A database source has no path and is built by the command.
pub fn source_from_path(path: &Path) -> Result<Source> {
    if path.is_dir() {
        return Ok(Source::Tree(path.to_path_buf()));
    }
    if path.is_file() {
        return Ok(Source::Cf(path.to_path_buf()));
    }
    bail!(
        "source `{}` is neither an XML tree nor a CF file",
        path.display()
    )
}

/// The only function that branches on the source kind.
pub fn load_source(
    source: &Source,
    database: Option<&DatabaseOptions<'_>>,
) -> Result<ConfigurationObjects> {
    match source {
        Source::Tree(root) => read_tree_objects(root),
        Source::Cf(path) => read_cf_objects(path, database.and_then(|options| options.xml_version)),
        Source::Database { database: name } => {
            let options = database.ok_or_else(|| {
                anyhow::anyhow!("a database source needs --server and --database")
            })?;
            read_database_objects(name, options)
        }
    }
}

/// A `.cf` read straight from its packed archive: descriptors are inflated,
/// the plan names them, and the decoder produces the same [`Element`] an XML
/// export would hold. No `cf export`, no temporary tree.
pub fn read_cf_objects(path: &Path, xml_version: Option<&str>) -> Result<ConfigurationObjects> {
    let input = fs::metadata(path)
        .with_context(|| format!("failed to read the size of `{}`", path.display()))?;
    let limits = ResourceLimits::for_input_bytes(input.len());
    let profile = StorageProfileId::parse("storage:cf-cli")
        .map_err(|error| anyhow::anyhow!("invalid CF storage profile: {error}"))?;
    let file = File::open(path).with_context(|| format!("failed to open `{}`", path.display()))?;
    let archive = decode_packed_archive(file, limits, profile)
        .with_context(|| format!("failed to read packed CF archive `{}`", path.display()))?;
    objects_from_archive(archive, xml_version)
}

fn objects_from_archive(
    archive: PackedCfArchive,
    xml_version: Option<&str>,
) -> Result<ConfigurationObjects> {
    let (_, _, entries) = archive.into_parts();
    let mut descriptors = BTreeMap::<String, Vec<u8>>::new();
    let mut root = None::<Vec<u8>>;
    for entry in entries {
        let (name, packed) = entry.into_parts();
        let row = inflate_raw(&packed).unwrap_or(packed);
        match parse_row_name(&name) {
            RowName::Service("root") => root = Some(row),
            RowName::Descriptor(uuid) => {
                descriptors.insert(uuid.to_string(), row);
            }
            _ => {}
        }
    }
    let mut objects = objects_from_rows(&descriptors, root.as_deref(), xml_version, "cf");
    if root.is_none() {
        objects.unreadable.push((
            "root".to_string(),
            "the CF archive holds no root row".to_string(),
        ));
    }
    Ok(objects)
}

/// The active `Config` of a database, read through the existing read-only
/// Config reader. No dump is written.
pub fn read_database_objects(
    database: &str,
    options: &DatabaseOptions<'_>,
) -> Result<ConfigurationObjects> {
    let password = options
        .sql_pwd
        .map(str::to_owned)
        .or_else(|| std::env::var(options.sql_pwd_env).ok());
    let sql = SqlExec::from_options(SqlOptions {
        sqlcmd: None,
        bcp: None,
        server: options.server,
        user: options.sql_user,
        password: password.as_deref(),
        password_env: options.sql_pwd_env,
        trust_server_certificate: true,
    })?;
    let inputs = super::sql::read_active_inputs(&sql, database, options.xml_version)?;
    let mut objects = objects_from_rows(
        &inputs.old_descriptors,
        inputs.old_root.as_deref(),
        inputs.xml_version.as_deref(),
        "database",
    );
    if inputs.old_root.is_none() {
        objects.unreadable.push((
            "root".to_string(),
            "the active Config holds no root row".to_string(),
        ));
    }
    Ok(objects)
}

/// Descriptors and the root row through the same plan and decoder for both
/// `.cf` and a database.
fn objects_from_rows(
    descriptors: &BTreeMap<String, Vec<u8>>,
    root: Option<&[u8]>,
    xml_version: Option<&str>,
    source: &str,
) -> ConfigurationObjects {
    let plan = plan::build(descriptors, root, xml_version, &|_| BTreeMap::new());
    let decoder = Decoder::for_comparison(plan.names.clone(), &plan.version, plan.compat, &[]);
    let mut objects = ConfigurationObjects::default();
    for error in &plan.errors {
        objects.unreadable.push((source.to_string(), error.clone()));
    }
    for (uuid, kind) in &plan.kinds {
        let Some(row) = descriptors.get(uuid) else {
            objects.unreadable.push((
                uuid.clone(),
                format!("{source}: the plan names {uuid} but the source has no row"),
            ));
            continue;
        };
        let element = match decoder.decode_stored(kind, row) {
            Ok(element) => element,
            Err(error) => {
                objects
                    .unreadable
                    .push((uuid.clone(), format!("{source}: {error:#}")));
                continue;
            }
        };
        let name = plan
            .names
            .name(uuid)
            .map(str::to_owned)
            .unwrap_or_else(|| uuid.clone());
        let object = super::trees::TreeObject::named(name.clone(), name.clone(), element);
        if let Some(first) = objects.objects.insert(name.clone(), object) {
            objects.unreadable.push((
                name,
                format!("{source}: the same object is also {}", first.rel),
            ));
        }
    }
    objects.unreadable.sort();
    objects
}

/// Inflated rows of a CF archive, for callers that already have the archive.
/// Exposed for the CLI's future `.cfe` support; the configuration path uses
/// [`read_cf_objects`].
pub fn descriptors_of_archive(archive: &PackedCfArchive) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for entry in archive.entries() {
        let name = entry.name();
        if let RowName::Descriptor(uuid) = parse_row_name(name) {
            let row = inflate_raw(entry.payload()).unwrap_or_else(|_| entry.payload().to_vec());
            if parse_row(&row).is_ok() {
                out.insert(uuid.to_string(), row);
            }
        }
    }
    out
}
