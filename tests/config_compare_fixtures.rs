//! The text report over the tracked `.cf` pairs: a byte fingerprint.
//!
//! Each case runs `config-compare` over two fixtures from `tests/fixtures`
//! and hashes the bytes of the report. The cases cover the shapes the report
//! has to keep:
//!
//! * `eds_small` — a whole configuration of one-sided objects of every kind,
//!   with the inline children each kind carries (the widest header coverage);
//! * `chart_small` — a property-heavy configuration diff (compatibility,
//!   language, style, mobile functionality, use purposes);
//! * `rights` — a role's rights property and its `Rights` body;
//! * `group` — a configuration compatibility change and a common form's
//!   layout body;
//! * `search_home` — a configuration reference to a form and forms added and
//!   removed.
//!
//! Every pair is reported in both forms (`Full`, `Brief`), both languages
//! (`ru`, `en`) and both mapping rules (`ByObjectName`, `ByObjectIDs`). A
//! pair from one configuration family keeps its object uuids, so
//! `ByObjectIDs` prints the same report as `ByObjectName`; the
//! cross-configuration pairs do not, and their `ByObjectIDs` reports pair
//! nothing beyond the configuration root.
//!
//! The fingerprints are the platform's: the reference reports were produced
//! by `1cv8` 8.5.1.1150 over the same fixtures and are not part of the
//! repository. A changed hash means the printed report changed. Update a hash
//! only after reading the new report: a failing case writes its actual bytes
//! under `CARGO_TARGET_TMPDIR` and prints the path.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

mod common;

/// One report to compare byte for byte.
struct Case {
    name: &'static str,
    /// Fixture paths relative to `tests/fixtures`.
    first: &'static str,
    second: &'static str,
    /// `Full` or `Brief`.
    report: &'static str,
    /// The platform's `-MappingRule`.
    mapping: &'static str,
    /// The report language (`-Lru`/`-Len`).
    language: &'static str,
    /// The SHA-256 of the report file the platform wrote.
    sha256: &'static str,
}

const fn case(
    name: &'static str,
    first: &'static str,
    second: &'static str,
    report: &'static str,
    mapping: &'static str,
    language: &'static str,
    sha256: &'static str,
) -> Case {
    Case {
        name,
        first,
        second,
        report,
        mapping,
        language,
        sha256,
    }
}

const EDS_FIRST: &str = "eds-matrix/configuration.cf";
const EDS_SECOND: &str = "external/home_page/one_column/input.cf";
const CHART_FIRST: &str = "ut-chart-policy/explicit-english-zero-series/source.cf";
const CHART_SECOND: &str = "external/default_style/input.cf";
const RIGHTS_FIRST: &str = "external/role_rights/new_false_emt_true/input.cf";
const RIGHTS_SECOND: &str = "external/role_rights/new_true_emt_false/input.cf";
// A role with object rights on a catalog: the platform prints the
// `Объекты` / kind folder / name / `Права` tree that the configuration's own
// rights do not exercise.
const OBJECT_RIGHTS_FIRST: &str = "external/role_object_rights/on/input.cf";
const OBJECT_RIGHTS_SECOND: &str = "external/role_object_rights/off/input.cf";
// The configuration's own `Ext/Logo.xml` and a scheduled job's
// `Ext/Schedule.xml`: bodies the platform prints as changed headers only
// (`Логотип - Изменено`, `Расписание - Изменено`), measured over this pair.
const LOGO_FIRST: &str = "external/logo_schedule/off/input.cf";
const LOGO_SECOND: &str = "external/logo_schedule/on/input.cf";
const GROUP_FIRST: &str = "external/group_behavior/Version8_3_19/input.cf";
const GROUP_SECOND: &str = "external/group_behavior/Version8_3_20/input.cf";
const SEARCH_FIRST: &str = "external/search_form/input.cf";
const SEARCH_SECOND: &str = "external/home_page/one_column/input.cf";

#[rustfmt::skip]
const CASES: &[Case] = &[
    // eds_small: the widest header coverage.
    case("eds_small", EDS_FIRST, EDS_SECOND, "Full", "ByObjectName", "ru", "38a3403708ddcbc1cb7de60355af5d1ecf4bd4881daecf272a1c6561c6d4ad77"),
    case("eds_small", EDS_FIRST, EDS_SECOND, "Full", "ByObjectName", "en", "7f2d7a79bc145527ed03f373a7fd210790d40b6f1cf3e9185206b2c97fa420a2"),
    case("eds_small", EDS_FIRST, EDS_SECOND, "Full", "ByObjectIDs", "ru", "a52996f51a759db52ed36be0c70bfffdb7c46ddb13724365e32acd08028e5802"),
    case("eds_small", EDS_FIRST, EDS_SECOND, "Full", "ByObjectIDs", "en", "86d66c64a44d870a6a2f446d3b9747ac166df3b5b4e1e9b2dd78c005b13ea804"),
    case("eds_small", EDS_FIRST, EDS_SECOND, "Brief", "ByObjectName", "ru", "b348383c11cc8a40bab9b18c3767e73f2ecd392b44469ee1f8edadcc862a2d0a"),
    case("eds_small", EDS_FIRST, EDS_SECOND, "Brief", "ByObjectName", "en", "08a09945262a1166f5bf8889560d9361dcfade86b25558fe3305fa107a0a1f2a"),
    case("eds_small", EDS_FIRST, EDS_SECOND, "Brief", "ByObjectIDs", "ru", "4bf6c492dcdb22651ddc083a69fb182253bdc7f2dfc066f3fdb8a378e04d697f"),
    case("eds_small", EDS_FIRST, EDS_SECOND, "Brief", "ByObjectIDs", "en", "6c5133cc7b4bebad19e5b52b1a384fcdbcd8cb07c0cd4fc38aad68996aae83fb"),

    // chart_small: a property-heavy root diff.
    case("chart_small", CHART_FIRST, CHART_SECOND, "Full", "ByObjectName", "ru", "f15b9ad4a816d7fc26a09a4fe8a25c180cccc2311c0bb16aa6eedaf528d7d473"),
    case("chart_small", CHART_FIRST, CHART_SECOND, "Full", "ByObjectName", "en", "a8e8156b313faaf0af3f472c33d30b7887d2a18bf60916df25e6161c07f8b448"),
    case("chart_small", CHART_FIRST, CHART_SECOND, "Full", "ByObjectIDs", "ru", "f15b9ad4a816d7fc26a09a4fe8a25c180cccc2311c0bb16aa6eedaf528d7d473"),
    case("chart_small", CHART_FIRST, CHART_SECOND, "Full", "ByObjectIDs", "en", "a8e8156b313faaf0af3f472c33d30b7887d2a18bf60916df25e6161c07f8b448"),
    case("chart_small", CHART_FIRST, CHART_SECOND, "Brief", "ByObjectName", "ru", "8273730a60c4cb00c586bf43445bb3343403ed9fbcd05536b328e3b23e738fd7"),
    case("chart_small", CHART_FIRST, CHART_SECOND, "Brief", "ByObjectName", "en", "d2a9ff7545739d4046f3251ac0e714a4e645d3d84c4eb71c2d02fedc33af1d72"),
    case("chart_small", CHART_FIRST, CHART_SECOND, "Brief", "ByObjectIDs", "ru", "8273730a60c4cb00c586bf43445bb3343403ed9fbcd05536b328e3b23e738fd7"),
    case("chart_small", CHART_FIRST, CHART_SECOND, "Brief", "ByObjectIDs", "en", "d2a9ff7545739d4046f3251ac0e714a4e645d3d84c4eb71c2d02fedc33af1d72"),

    // rights: a role's rights body.
    case("rights", RIGHTS_FIRST, RIGHTS_SECOND, "Full", "ByObjectName", "ru", "45d3c7df9529179afdbb986391039dbdf98293dc2d73d5188d6e7ceba583bfd3"),
    case("rights", RIGHTS_FIRST, RIGHTS_SECOND, "Full", "ByObjectName", "en", "b921367738772d18d4d1ae5b8ad0f890d9c6dcc0c247c1a087bf58102da0f308"),
    case("rights", RIGHTS_FIRST, RIGHTS_SECOND, "Full", "ByObjectIDs", "ru", "45d3c7df9529179afdbb986391039dbdf98293dc2d73d5188d6e7ceba583bfd3"),
    case("rights", RIGHTS_FIRST, RIGHTS_SECOND, "Full", "ByObjectIDs", "en", "b921367738772d18d4d1ae5b8ad0f890d9c6dcc0c247c1a087bf58102da0f308"),
    case("rights", RIGHTS_FIRST, RIGHTS_SECOND, "Brief", "ByObjectName", "ru", "fd9be97d735f2b0af915336c87eee1ee46c54d6c7fd5e88b63fb369522bb5bf5"),
    case("rights", RIGHTS_FIRST, RIGHTS_SECOND, "Brief", "ByObjectName", "en", "9649ab5f90c6e142a2b875a74361449dbc3204831c81915e299c40b590d89747"),
 case("object_rights", OBJECT_RIGHTS_FIRST, OBJECT_RIGHTS_SECOND, "Full", "ByObjectName", "ru", "11ebe4c02582db655d9d6cc1740db4578d8b480e2ef967c63454da9eee4ecd54"),
 case("object_rights", OBJECT_RIGHTS_FIRST, OBJECT_RIGHTS_SECOND, "Full", "ByObjectName", "en", "56574d592639cb7ba82e881f91340f59cb6fcc31ce4203bf0d931291799d62ed"),
    case("rights", RIGHTS_FIRST, RIGHTS_SECOND, "Brief", "ByObjectIDs", "ru", "fd9be97d735f2b0af915336c87eee1ee46c54d6c7fd5e88b63fb369522bb5bf5"),
    case("rights", RIGHTS_FIRST, RIGHTS_SECOND, "Brief", "ByObjectIDs", "en", "9649ab5f90c6e142a2b875a74361449dbc3204831c81915e299c40b590d89747"),

    // group: a compatibility property and a form layout body.
    case("group", GROUP_FIRST, GROUP_SECOND, "Full", "ByObjectName", "ru", "47ecd477264f1e00b8c3940437903cdfbdab6bb84280c5b6c2e26ddc6d800a4d"),
    case("group", GROUP_FIRST, GROUP_SECOND, "Full", "ByObjectName", "en", "29d37b156c0cde1ebb375eff3134fc5ece78bd10b0c67c8b34fc3c0cac539fe9"),
    case("group", GROUP_FIRST, GROUP_SECOND, "Full", "ByObjectIDs", "ru", "47ecd477264f1e00b8c3940437903cdfbdab6bb84280c5b6c2e26ddc6d800a4d"),
    case("group", GROUP_FIRST, GROUP_SECOND, "Full", "ByObjectIDs", "en", "29d37b156c0cde1ebb375eff3134fc5ece78bd10b0c67c8b34fc3c0cac539fe9"),
    case("group", GROUP_FIRST, GROUP_SECOND, "Brief", "ByObjectName", "ru", "cab16ce76c2706a4a813e549ae5bab44b8adf50d171b7cc9f8af2b73eccd7779"),
    case("group", GROUP_FIRST, GROUP_SECOND, "Brief", "ByObjectName", "en", "b4c52775729ebdbd9f8d5ba83dd5aa2cf72e131ef93c67e093d43bd71d916ab2"),
    case("group", GROUP_FIRST, GROUP_SECOND, "Brief", "ByObjectIDs", "ru", "cab16ce76c2706a4a813e549ae5bab44b8adf50d171b7cc9f8af2b73eccd7779"),
    case("group", GROUP_FIRST, GROUP_SECOND, "Brief", "ByObjectIDs", "en", "b4c52775729ebdbd9f8d5ba83dd5aa2cf72e131ef93c67e093d43bd71d916ab2"),

    // logo_schedule: the configuration's logo and a scheduled job's schedule
    // print as changed headers only, in `Full` and `Brief` alike.
    case("logo_schedule", LOGO_FIRST, LOGO_SECOND, "Full", "ByObjectName", "ru", "764aea83bb5dcfc3c9a9f12018db612dd302ef646f455409e9cc93dc79a8bc4d"),
    case("logo_schedule", LOGO_FIRST, LOGO_SECOND, "Full", "ByObjectName", "en", "86d97da8d9b75c953b9a9a7298247dcd723e209a67153c083382ea9db1746b06"),
    case("logo_schedule", LOGO_FIRST, LOGO_SECOND, "Full", "ByObjectIDs", "ru", "764aea83bb5dcfc3c9a9f12018db612dd302ef646f455409e9cc93dc79a8bc4d"),
    case("logo_schedule", LOGO_FIRST, LOGO_SECOND, "Full", "ByObjectIDs", "en", "86d97da8d9b75c953b9a9a7298247dcd723e209a67153c083382ea9db1746b06"),
    case("logo_schedule", LOGO_FIRST, LOGO_SECOND, "Brief", "ByObjectName", "ru", "764aea83bb5dcfc3c9a9f12018db612dd302ef646f455409e9cc93dc79a8bc4d"),
    case("logo_schedule", LOGO_FIRST, LOGO_SECOND, "Brief", "ByObjectName", "en", "86d97da8d9b75c953b9a9a7298247dcd723e209a67153c083382ea9db1746b06"),
    case("logo_schedule", LOGO_FIRST, LOGO_SECOND, "Brief", "ByObjectIDs", "ru", "764aea83bb5dcfc3c9a9f12018db612dd302ef646f455409e9cc93dc79a8bc4d"),
    case("logo_schedule", LOGO_FIRST, LOGO_SECOND, "Brief", "ByObjectIDs", "en", "86d97da8d9b75c953b9a9a7298247dcd723e209a67153c083382ea9db1746b06"),

    // search_home: a root reference and a root body.
    case("search_home", SEARCH_FIRST, SEARCH_SECOND, "Full", "ByObjectName", "ru", "085a9b64c772cd45f593dbc6033ad83a86d23b25462f10dc65d000b5e71735f2"),
    case("search_home", SEARCH_FIRST, SEARCH_SECOND, "Full", "ByObjectName", "en", "867ed72561d5d66a2825a821b14cce35333240087be20bed3c7e77fb33ad8e14"),
    case("search_home", SEARCH_FIRST, SEARCH_SECOND, "Full", "ByObjectIDs", "ru", "085a9b64c772cd45f593dbc6033ad83a86d23b25462f10dc65d000b5e71735f2"),
    case("search_home", SEARCH_FIRST, SEARCH_SECOND, "Full", "ByObjectIDs", "en", "867ed72561d5d66a2825a821b14cce35333240087be20bed3c7e77fb33ad8e14"),
    case("search_home", SEARCH_FIRST, SEARCH_SECOND, "Brief", "ByObjectName", "ru", "99d5a8339e9e87963e114e2a1e05e9c3f6cc477fcae0f399069370f1666c4d6e"),
    case("search_home", SEARCH_FIRST, SEARCH_SECOND, "Brief", "ByObjectName", "en", "3bcdb724af8aa159dff80237552fae1af8f2452f6b9922639071ef9e34a22d41"),
    case("search_home", SEARCH_FIRST, SEARCH_SECOND, "Brief", "ByObjectIDs", "ru", "99d5a8339e9e87963e114e2a1e05e9c3f6cc477fcae0f399069370f1666c4d6e"),
    case("search_home", SEARCH_FIRST, SEARCH_SECOND, "Brief", "ByObjectIDs", "en", "3bcdb724af8aa159dff80237552fae1af8f2452f6b9922639071ef9e34a22d41"),
];

fn fixture(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(relative)
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The report of one case, or the failure text when the run rejects it.
fn report(case: &Case) -> Result<Vec<u8>, String> {
    let out = common::temp_file("config-compare-fixtures", "txt");
    let mut command = Command::new(env!("CARGO_BIN_EXE_ibcmd-rs"));
    command
        .arg("config-compare")
        .args(["--FirstConfigurationType", "File"])
        .arg("--FirstFile")
        .arg(fixture(case.first))
        .args(["--SecondConfigurationType", "File"])
        .arg("--SecondFile")
        .arg(fixture(case.second))
        .args(["--MappingRule", case.mapping])
        .args(["--ReportType", case.report])
        .args(["--ReportFormat", "txt"])
        .arg("--ReportFile")
        .arg(&*out)
        .arg("--bodies");
    if case.language == "en" {
        command.arg("--Len");
    }
    let output = command
        .output()
        .map_err(|error| format!("failed to run config-compare: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "config-compare exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    fs::read(&*out).map_err(|error| format!("failed to read the report: {error}"))
}

#[test]
fn the_pair_reports_keep_their_bytes() {
    let mut failures = Vec::new();
    for case in CASES {
        let bytes = match report(case) {
            Ok(bytes) => bytes,
            Err(error) => {
                failures.push(format!(
                    "{} {} {} {}: {error}",
                    case.name, case.report, case.mapping, case.language
                ));
                continue;
            }
        };
        let actual = sha256_hex(&bytes);
        if actual == case.sha256 {
            continue;
        }
        // Keep the actual report for the developer: a hash alone says that
        // something changed, not what.
        let kept = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("config-compare-fixtures")
            .join(format!(
                "{}-{}-{}-{}.txt",
                case.name,
                case.report.to_lowercase(),
                case.mapping.to_lowercase(),
                case.language
            ));
        if let Some(parent) = kept.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let written = fs::write(&kept, &bytes);
        failures.push(format!(
            "{} {} {} {}:\n  expected {}\n  actual   {} ({} bytes)\n  {}",
            case.name,
            case.report,
            case.mapping,
            case.language,
            case.sha256,
            actual,
            bytes.len(),
            match written {
                Ok(()) => format!("actual report: {}", kept.display()),
                Err(error) => format!("the actual report could not be kept: {error}"),
            }
        ));
        if let Some(reference) = reference_path(case) {
            failures.push(diagnose(&reference, &bytes));
        }
    }
    assert!(
        failures.is_empty(),
        "the report bytes changed:\n{}",
        failures.join("\n")
    );
}

/// The platform's own report, when the developer points
/// `IBCMD_FIXTURE_REPORTS` at the directory it was written to. A hash alone
/// does not say which line moved, so a mismatch is summarised against it.
fn reference_path(case: &Case) -> Option<PathBuf> {
    let dir = std::env::var_os("IBCMD_FIXTURE_REPORTS")?;
    let mapping = if case.mapping == "ByObjectIDs" {
        "-byids"
    } else {
        ""
    };
    Some(Path::new(&dir).join(format!(
        "{}-{}-{}{}.txt",
        case.name,
        case.report.to_lowercase(),
        case.language,
        mapping
    )))
}

/// A compact `same / differ / only-ours / only-reference` summary with the
/// first differing line, like the export audit's per-kind report.
fn diagnose(reference: &Path, actual: &[u8]) -> String {
    let Ok(bytes) = fs::read(reference) else {
        return format!("  no reference report at {}", reference.display());
    };
    let text = |bytes: &[u8]| {
        let body = bytes.strip_prefix(&[0xFF, 0xFE]).unwrap_or(bytes);
        if body.len() % 2 == 0 && body.iter().skip(1).step_by(2).any(|byte| *byte == 0) {
            let units = body
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect::<Vec<_>>();
            String::from_utf16_lossy(&units)
        } else {
            String::from_utf8_lossy(body).into_owned()
        }
    };
    let expected = text(&bytes);
    let got = text(actual);
    let expected_lines = expected.split("\r\n").collect::<Vec<_>>();
    let got_lines = got.split("\r\n").collect::<Vec<_>>();
    let shared = expected_lines
        .iter()
        .filter(|line| got_lines.contains(line))
        .count();
    let mut first = None;
    for (index, (left, right)) in expected_lines.iter().zip(&got_lines).enumerate() {
        if left != right {
            first = Some((index, left, right));
            break;
        }
    }
    let mut summary = format!(
        "  summary: reference {} lines, ours {} lines, {} shared",
        expected_lines.len(),
        got_lines.len(),
        shared
    );
    if let Some((index, left, right)) = first {
        summary.push_str(&format!(
            "\n  first difference at line {}:\n    reference: {left}\n    ours:      {right}",
            index + 1
        ));
    }
    summary
}
