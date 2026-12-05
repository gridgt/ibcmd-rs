//! Parity of our report against the platform's on every generated pair matrix.
//!
//! ```text
//! cargo test -p ibcmd-config-compare --test matrix_golden -- --ignored --nocapture
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ibcmd_apply_check::apply_check::diff_trees;
use ibcmd_config_compare::text::ReportType;
use ibcmd_config_compare::{MAIN_VS_FILE_TEXTS, Russian, build_report, render_text};

fn utf16le(bytes: &[u8]) -> String {
    let start = usize::from(bytes.starts_with(&[0xFF, 0xFE])) * 2;
    let units = bytes[start..]
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .collect::<Vec<_>>();
    String::from_utf16_lossy(&units)
}

/// The `(object, leaf label)` pairs of a platform report.
fn platform_leaves(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut object = String::new();
    for line in text.lines() {
        let trimmed = line.trim_start_matches('\t');
        let depth = line.len() - trimmed.len();
        if depth == 2 && trimmed.starts_with("- ") {
            object = trimmed[2..]
                .trim_start_matches(['*', '-', '>', '<', '^'])
                .to_owned();
        } else if depth >= 3 && trimmed.starts_with("- ") {
            let leaf = trimmed[2..].trim_start_matches(['*', '-', '>', '<', '^']);
            if let Some((label, _)) = leaf.split_once(" - ") {
                out.push((object.clone(), label.to_owned()));
            }
        }
    }
    out
}

fn our_leaves(report: &ibcmd_config_compare::Report) -> Vec<(String, String)> {
    fn walk(
        nodes: &[ibcmd_config_compare::ObjectNode],
        path: &str,
        out: &mut Vec<(String, String)>,
    ) {
        for node in nodes {
            let current = format!("{path}{}.{}", node.kind, node.name);
            fn properties(
                nodes: &[ibcmd_config_compare::PropertyNode],
                object: &str,
                out: &mut Vec<(String, String)>,
            ) {
                for node in nodes {
                    if let Some(change) = &node.change {
                        // The writer prints the change and does not descend
                        // into its children.
                        if !change.group_only {
                            out.push((object.to_owned(), node.name.clone()));
                        }
                        continue;
                    }
                    properties(&node.children, object, out);
                }
            }
            properties(&node.properties, &current, out);
            walk(&node.children, &format!("{current}."), out);
        }
    }
    let mut out = Vec::new();
    walk(&report.objects, "", &mut out);
    out
}

fn count(lines: &[&str], needle: &str) -> usize {
    lines.iter().filter(|line| line.contains(needle)).count()
}

#[test]
#[ignore = "reads the generated XDTO_generator matrices"]
fn every_matrix_kind_measures_parity() {
    let root = PathBuf::from(
        std::env::var("XGEN_ALL")
            .unwrap_or_else(|_| r"H:\MyProject\XDTO_generator\out\pairs\all".to_owned()),
    );
    let reports = PathBuf::from(
        std::env::var("XGEN_REPORTS")
            .unwrap_or_else(|_| r"H:\MyProject\XDTO_generator\scratch\pairs-all".to_owned()),
    );
    let mut totals = BTreeMap::<&str, usize>::new();
    println!(
        "kind\tobjects\tlines ours/plat\tnames only_p/only_o\tleaves ours/plat\tquoted ours/plat"
    );
    let mut kinds = 0;
    for entry in std::fs::read_dir(&root).expect("matrices") {
        let kind_dir = entry.unwrap().path();
        if !kind_dir.is_dir() {
            continue;
        }
        let (left, right) = (kind_dir.join("left"), kind_dir.join("right"));
        let report_path = reports
            .join(kind_dir.file_name().unwrap())
            .join("compare.report.txt");
        if !left.is_dir() || !right.is_dir() || !report_path.is_file() {
            continue;
        }
        let diff = match diff_trees(&left, &right) {
            Ok(diff) => diff,
            Err(error) => {
                println!("{}\tERROR\t{error:#}", kind_dir.display());
                continue;
            }
        };
        let report = build_report(&diff, &Russian);
        let ours = render_text(&report, ReportType::Full, &MAIN_VS_FILE_TEXTS);
        let platform = utf16le(&std::fs::read(&report_path).expect("report"));
        let platform_pairs = platform_leaves(&platform);
        let our_pairs = our_leaves(&report);
        let platform_set = platform_pairs
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        let our_set = our_pairs
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        let only_platform = platform_set.difference(&our_set).count();
        let only_ours = our_set.difference(&platform_set).count();
        let kind = kind_dir.file_name().unwrap().to_string_lossy().into_owned();
        if only_platform + only_ours > 0 {
            println!(
                "DIFF {kind} platform-only {:?} ours-only {:?}",
                platform_set
                    .difference(&our_set)
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>(),
                our_set
                    .difference(&platform_set)
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>(),
            );
        }
        let ours_lines = ours.lines().collect::<Vec<_>>();
        let platform_lines = platform.replace("\r\n", "\n");
        let platform_lines = platform_lines.lines().collect::<Vec<_>>();
        let mut text_diffs = 0usize;
        let mut text_samples = Vec::new();
        for (index, (ours_line, platform_line)) in
            ours_lines.iter().zip(platform_lines.iter()).enumerate()
        {
            if ours_line != platform_line {
                text_diffs += 1;
                if text_samples.len() < 2 {
                    text_samples.push(format!(
                        "{index}: plat={platform_line:?} ours={ours_line:?}"
                    ));
                }
            }
        }
        if ours_lines.len() != platform_lines.len() {
            text_diffs += ours_lines.len().abs_diff(platform_lines.len());
        }
        if text_diffs > 0 {
            println!("DIFFTXT {kind} diffs={text_diffs} {:?}", text_samples);
        }
        println!(
            "{kind}\t{}\t{}/{}\t{only_platform}/{only_ours}\t{}/{}\t{}/{}",
            diff.objects.len(),
            ours_lines.len(),
            platform_lines.len(),
            our_pairs.len(),
            platform_pairs.len(),
            count(&ours_lines, "Значение: \""),
            count(&platform_lines, "Значение: \""),
        );
        *totals.entry("kinds").or_default() += 1;
        *totals.entry("only_platform").or_default() += only_platform;
        *totals.entry("only_ours").or_default() += only_ours;
        *totals.entry("objects").or_default() += diff.objects.len();
        kinds += 1;
    }
    println!("totals: {totals:?} kinds={kinds}");
}
