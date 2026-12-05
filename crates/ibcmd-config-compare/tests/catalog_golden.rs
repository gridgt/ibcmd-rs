//! The platform's catalog pair matrix against our report.
//!
//! Not hermetic: it reads the generated pair and the platform's report from
//! `XDTO_generator`. Run explicitly:
//!
//! ```text
//! cargo test -p ibcmd-config-compare --test catalog_golden -- --ignored --nocapture
//! ```
//!
//! While the presentation vocabulary is not measured, the test prints the
//! difference by category instead of asserting; the parity assertion comes
//! with the vocabulary.

use std::path::PathBuf;

use ibcmd_apply_check::apply_check::diff_trees;
use ibcmd_config_compare::text::ReportType;
use ibcmd_config_compare::{RUSSIAN_TEXTS, Russian, build_report, render_text};

fn utf16le(bytes: &[u8]) -> String {
    let start = usize::from(bytes.starts_with(&[0xFF, 0xFE])) * 2;
    let units = bytes[start..]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect::<Vec<_>>();
    String::from_utf16_lossy(&units)
}

fn env_path(name: &str, fallback: &str) -> PathBuf {
    PathBuf::from(std::env::var(name).unwrap_or_else(|_| fallback.to_owned()))
}

fn count(lines: &[String], predicate: impl Fn(&str) -> bool) -> usize {
    lines.iter().filter(|line| predicate(line)).count()
}

#[test]
#[ignore = "reads the generated XDTO_generator pair and the platform report"]
fn catalog_matrix_measures_the_report_gap() {
    let pair = env_path(
        "XGEN_CATALOG_PAIR",
        r"H:\MyProject\XDTO_generator\out\pairs\catalog",
    );
    let report_path = env_path(
        "XGEN_CATALOG_REPORT",
        r"H:\MyProject\XDTO_generator\scratch\pairs-catalog-full\compare.report.txt",
    );
    let diff = diff_trees(&pair.join("left"), &pair.join("right")).expect("diff");
    let report = build_report(&diff, &Russian);
    let ours = render_text(&report, ReportType::Full, &RUSSIAN_TEXTS);
    let platform = utf16le(&std::fs::read(&report_path).expect("platform report"));
    if let Ok(path) = std::env::var("XGEN_OURS_OUT") {
        let _ = std::fs::write(path, ours.replace('\n', "\r\n"));
    }

    let ours_lines = ours.lines().map(str::to_owned).collect::<Vec<_>>();
    let platform_lines = platform.lines().map(str::to_owned).collect::<Vec<_>>();
    println!(
        "objects: {} (with changes {}), platform lines {}, ours {}",
        diff.objects.len(),
        diff.objects
            .iter()
            .filter(|object| !object.changes.is_empty())
            .count(),
        platform_lines.len(),
        ours_lines.len()
    );
    println!(
        "ours: StandardAttribute lines {}, @attribute lines {}, quoted values {}, \
         group lines {}",
        count(&ours_lines, |line| line.contains("StandardAttribute")),
        count(&ours_lines, |line| line.contains("- @")),
        count(&ours_lines, |line| line.contains("Значение: \"")),
        count(&ours_lines, |line| line.trim_start().starts_with("- ")
            && !line.contains(" - ")),
    );
    println!(
        "platform: bare presentation lines {}, quoted values {}",
        count(&platform_lines, |line| {
            let t = line.trim();
            !t.is_empty()
                && !t.starts_with('-')
                && !t.contains(':')
                && !t.contains('"')
                && !t.starts_with("Первая")
                && !t.starts_with("Основная")
                && !t.starts_with("Файл")
                && !t.starts_with("***")
                && !t.starts_with("-->")
                && !t.starts_with("<--")
                && !t.starts_with('^')
        }),
        count(&platform_lines, |line| line.contains("Значение: \"")),
    );
    let missing = platform_lines
        .iter()
        .filter(|line| !ours_lines.contains(line))
        .take(6)
        .cloned()
        .collect::<Vec<_>>();
    let extra = ours_lines
        .iter()
        .filter(|line| !platform_lines.contains(line))
        .take(6)
        .cloned()
        .collect::<Vec<_>>();
    println!("platform-only sample:\n{}", missing.join("\n"));
    println!("ours-only sample:\n{}", extra.join("\n"));
}
