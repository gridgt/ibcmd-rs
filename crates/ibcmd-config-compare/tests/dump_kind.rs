//! Dump our report for one matrix kind next to the platform's.
//!
//! ```text
//! $env:XGEN_KIND="SessionParameter"; cargo test -p ibcmd-config-compare --test dump_kind -- --ignored --nocapture
//! ```

use std::path::PathBuf;

use ibcmd_apply_check::apply_check::diff_trees;
use ibcmd_config_compare::text::ReportType;
use ibcmd_config_compare::{RUSSIAN_TEXTS, Russian, build_report, render_text};

#[test]
#[ignore = "reads one generated XDTO_generator matrix"]
fn dump_one_kind() {
    let kind = std::env::var("XGEN_KIND").expect("XGEN_KIND");
    let root = PathBuf::from(
        std::env::var("XGEN_ALL")
            .unwrap_or_else(|_| r"H:\MyProject\XDTO_generator\out\pairs\all".to_owned()),
    )
    .join(&kind);
    let reports = PathBuf::from(
        std::env::var("XGEN_REPORTS")
            .unwrap_or_else(|_| r"H:\MyProject\XDTO_generator\scratch\pairs-all".to_owned()),
    )
    .join(&kind);
    let diff = diff_trees(&root.join("left"), &root.join("right")).expect("diff");
    let report = build_report(&diff, &Russian);
    let ours = render_text(&report, ReportType::Full, &RUSSIAN_TEXTS);
    let out = std::env::temp_dir().join(format!("opencode/ours-{kind}.txt"));
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    std::fs::write(&out, ours.replace('\n', "\r\n")).unwrap();
    println!(
        "kind {kind}: objects {}, changes {}, output {}",
        diff.objects.len(),
        diff.objects
            .iter()
            .filter(|object| !object.changes.is_empty())
            .count(),
        out.display()
    );
    println!("platform: {}", reports.join("compare.report.txt").display());
}
