//! A line diff for body texts (modules, help pages).
//!
//! The portable implementation aligns lines with the Myers middle-snake
//! refinement over normalised lines; a reordered region stays one replaced
//! block instead of an insert plus a delete. The report prints a hunk as a
//! side-by-side row range, with all left lines first and the right lines
//! keeping `>` only for as many rows as the left side has.
//!

use crate::text::Texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HunkKind {
    Changed,
    OnlyFirst,
    OnlySecond,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunk {
    pub kind: HunkKind,
    /// First row of the hunk in the merged line numbering, 1-based.
    pub first: usize,
    /// Last row of the hunk in the merged line numbering, 1-based.
    pub last: usize,
    pub left: Vec<String>,
    pub right: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextDiff {
    pub hunks: Vec<Hunk>,
}

/// Rendered body lines a property node carries into the text report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BodyTextInfo {
    /// Lines without indentation: `Изменено: 2 - 3`, `< "..."`, ...
    pub lines: Vec<String>,
    /// The report prints the property as `- Имя - Изменено`, without the
    /// value block (`Дополнительные индексы`).
    pub always_brief: bool,
    /// Print only `- <--Язык` / `- -->Язык` (a help page on one side only).
    pub marker: Option<crate::report::Status>,
    /// Print `- Имя` with no status and every line exactly as stored. The
    /// platform's aggregate block names its collection on an unindented line
    /// and lists the elements below it.
    pub verbatim: bool,
    /// Print nothing at all: the platform keeps the object header and omits
    /// the body line (a rights body the file side alone carries).
    pub silent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    left: Option<String>,
    right: Option<String>,
    /// A row inside a changed block: the side-by-side pairing may put equal
    /// text on both sides, which must not split the block.
    changed: bool,
}

impl Row {
    fn equal(&self) -> bool {
        !self.changed
    }

    fn one_sided(&self) -> bool {
        self.left.is_some() != self.right.is_some()
    }
}

/// The lines of a body text: a UTF-8 BOM is transport, CRLF and CR are
/// normalised to LF, and each line keeps its terminating LF. The final line
/// therefore differs when one side has a final line break and the other does
/// not, which the report prints as the same visible text on both sides. A
/// missing body is no lines at all.
pub fn lines(bytes: Option<&[u8]>) -> Vec<String> {
    let Some(bytes) = bytes else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if text.is_empty() {
        return Vec::new();
    }
    text.split_inclusive('\n').map(str::to_owned).collect()
}

/// The middle snake of the shortest edit script: the point where the forward
/// and backward searches meet. Coordinates are absolute line indices in
/// `left` and `right`, so a diagonal is `x - y` and the far end of a range is
/// reachable without rebasing the arrays. The tie prefers the `k + 1`
/// frontier on both sides, which keeps replacements together.
fn middle_snake(
    left: &[String],
    right: &[String],
    a0: usize,
    a1: usize,
    b0: usize,
    b1: usize,
) -> Option<(usize, usize)> {
    let n = a1 - a0;
    let m = b1 - b0;
    let total = (n + m) as i64;
    let diagonal_a = a0 as i64 - b0 as i64;
    let diagonal_b = a1 as i64 - b1 as i64;
    let odd = (n + m) & 1 == 1;
    let base_a = total + 1 - diagonal_a;
    let base_b = total + 1 - diagonal_b;
    let size = (2 * total + 2) as usize;
    let mut forward = vec![-1i64; size];
    let mut backward = vec![-1i64; size];
    forward[(base_a + diagonal_a + 1) as usize] = a0 as i64;
    backward[(base_b + diagonal_b - 1) as usize] = a1 as i64;
    for d in 0..=(total / 2 + 1) {
        let first = diagonal_a - d;
        let last = diagonal_a + d;
        let mut diagonal = first;
        while diagonal <= last {
            let mut x = if diagonal == first {
                forward[(base_a + diagonal + 1) as usize]
            } else {
                let mut candidate = forward[(base_a + diagonal - 1) as usize] + 1;
                if diagonal < last && candidate <= forward[(base_a + diagonal + 1) as usize] {
                    candidate = forward[(base_a + diagonal + 1) as usize];
                }
                candidate
            };
            let mut y = x - diagonal;
            while (x as usize) < a1 && (y as usize) < b1 && left[x as usize] == right[y as usize] {
                x += 1;
                y += 1;
            }
            forward[(base_a + diagonal) as usize] = x;
            if odd && diagonal > diagonal_b - d && diagonal < diagonal_b + d {
                let meet = backward[(base_b + diagonal) as usize];
                if meet >= 0 && meet <= x {
                    return Some((x as usize, y as usize));
                }
            }
            diagonal += 2;
        }
        let first = diagonal_b - d;
        let last = diagonal_b + d;
        let mut diagonal = first;
        while diagonal <= last {
            let mut x = if diagonal == last {
                backward[(base_b + diagonal - 1) as usize]
            } else {
                let mut candidate = backward[(base_b + diagonal + 1) as usize] - 1;
                if diagonal > first {
                    let other = backward[(base_b + diagonal - 1) as usize];
                    if other < candidate {
                        candidate = other;
                    }
                }
                candidate
            };
            let mut y = x - diagonal;
            while x > a0 as i64
                && y > b0 as i64
                && left[(x - 1) as usize] == right[(y - 1) as usize]
            {
                x -= 1;
                y -= 1;
            }
            backward[(base_b + diagonal) as usize] = x;
            if !odd && diagonal >= diagonal_a - d && diagonal <= diagonal_a + d {
                let meet = forward[(base_a + diagonal) as usize];
                if meet >= 0 && x <= meet {
                    return Some((meet as usize, (meet - diagonal) as usize));
                }
            }
            diagonal += 2;
        }
    }
    None
}

/// Marks the lines of both sides that the edit script changes. A common
/// prefix and suffix are consumed first; the remaining range is split at the
/// middle snake and the two halves are queued. A range with no common line
/// left, or a split at one of its ends, is one replaced block.
fn mark_changes(
    left: &[String],
    right: &[String],
    ranges: &mut Vec<(usize, usize, usize, usize)>,
    left_changed: &mut [bool],
    right_changed: &mut [bool],
) {
    while let Some((mut a0, mut a1, mut b0, mut b1)) = ranges.pop() {
        while a0 < a1 && b0 < b1 && left[a0] == right[b0] {
            a0 += 1;
            b0 += 1;
        }
        while a0 < a1 && b0 < b1 && left[a1 - 1] == right[b1 - 1] {
            a1 -= 1;
            b1 -= 1;
        }
        if a0 == a1 {
            for slot in &mut right_changed[b0..b1] {
                *slot = true;
            }
            continue;
        }
        if b0 == b1 {
            for slot in &mut left_changed[a0..a1] {
                *slot = true;
            }
            continue;
        }
        match middle_snake(left, right, a0, a1, b0, b1) {
            Some((x, y)) if (x, y) != (a0, b0) && (x, y) != (a1, b1) => {
                ranges.push((x, a1, y, b1));
                ranges.push((a0, x, b0, y));
            }
            _ => {
                for slot in &mut left_changed[a0..a1] {
                    *slot = true;
                }
                for slot in &mut right_changed[b0..b1] {
                    *slot = true;
                }
            }
        }
    }
}

/// The change ranges of an alignment: consecutive changed lines of each side,
/// with the same grouping the edit script uses.
fn change_ranges(left: &[String], right: &[String]) -> Vec<(usize, usize, usize, usize)> {
    let mut left_changed = vec![false; left.len()];
    let mut right_changed = vec![false; right.len()];
    let mut ranges = vec![(0, left.len(), 0, right.len())];
    mark_changes(
        left,
        right,
        &mut ranges,
        &mut left_changed,
        &mut right_changed,
    );
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < left.len() || j < right.len() {
        if i < left.len() && j < right.len() && !left_changed[i] && !right_changed[j] {
            i += 1;
            j += 1;
            continue;
        }
        let (old_start, new_start) = (i, j);
        while i < left.len() && left_changed[i] {
            i += 1;
        }
        while j < right.len() && right_changed[j] {
            j += 1;
        }
        if i == old_start && j == new_start {
            i += 1;
            j += 1;
            continue;
        }
        out.push((old_start, new_start, i - old_start, j - new_start));
    }
    out
}

/// Line alignment: the changed lines of both sides are paired row by row, so
/// a replaced block is `max(left_len, right_len)` rows rather than the sum of
/// both sides.
fn align(left: &[String], right: &[String]) -> Vec<Row> {
    let ranges = change_ranges(left, right);
    let mut out = Vec::with_capacity(left.len().max(right.len()));
    let (mut i, mut j) = (0usize, 0usize);
    for (old_start, new_start, old_len, new_len) in ranges {
        while i < old_start && j < new_start {
            out.push(Row {
                left: Some(left[i].clone()),
                right: Some(right[j].clone()),
                changed: false,
            });
            i += 1;
            j += 1;
        }
        let old_lines = &left[old_start..old_start + old_len];
        let new_lines = &right[new_start..new_start + new_len];
        for position in 0..old_lines.len().max(new_lines.len()) {
            out.push(Row {
                left: old_lines.get(position).cloned(),
                right: new_lines.get(position).cloned(),
                changed: true,
            });
        }
        i = old_start + old_len;
        j = new_start + new_len;
    }
    while i < left.len() && j < right.len() {
        out.push(Row {
            left: Some(left[i].clone()),
            right: Some(right[j].clone()),
            changed: false,
        });
        i += 1;
        j += 1;
    }
    while i < left.len() {
        out.push(Row {
            left: Some(left[i].clone()),
            right: None,
            changed: true,
        });
        i += 1;
    }
    while j < right.len() {
        out.push(Row {
            left: None,
            right: Some(right[j].clone()),
            changed: true,
        });
        j += 1;
    }
    out
}

/// Splits aligned rows into maximal runs of non-equal rows. A one-sided run at
/// the end of the file absorbs the previous common row: the report prints
/// it as a change with that row on both sides.
fn hunks(rows: &[Row]) -> Vec<Hunk> {
    let mut out = Vec::new();
    let mut index = 0;
    while index < rows.len() {
        if rows[index].equal() {
            index += 1;
            continue;
        }
        let start = index;
        while index < rows.len() && !rows[index].equal() {
            index += 1;
        }
        let end = index;
        let mut start = start;
        let one_sided = rows[start..end].iter().all(Row::one_sided);
        // The previous row is common (a non-equal row would be in the run).
        // The platform absorbs it only when it carries text: a blank last
        // common line stays outside the appended/deleted block.
        let previous_blank = start > 0
            && rows[start - 1]
                .left
                .as_deref()
                .is_some_and(|line| line.trim_end_matches('\n').is_empty());
        if one_sided && end == rows.len() && start > 0 && !previous_blank {
            start -= 1;
        }
        let left = rows[start..end]
            .iter()
            .filter_map(|row| row.left.clone())
            .collect::<Vec<_>>();
        let right = rows[start..end]
            .iter()
            .filter_map(|row| row.right.clone())
            .collect::<Vec<_>>();
        let kind = if left.is_empty() {
            HunkKind::OnlySecond
        } else if right.is_empty() {
            HunkKind::OnlyFirst
        } else {
            HunkKind::Changed
        };
        out.push(Hunk {
            kind,
            first: start + 1,
            last: end,
            left,
            right,
        });
    }
    out
}

/// The line diff of two body texts.
pub fn diff(left: Option<&[u8]>, right: Option<&[u8]>) -> TextDiff {
    diff_lines(lines(left), lines(right))
}

/// The line diff of two already normalised line arrays.
pub fn diff_lines(left: Vec<String>, right: Vec<String>) -> TextDiff {
    TextDiff {
        hunks: hunks(&align(&left, &right)),
    }
}

fn is_block_tag(line: &str) -> bool {
    let text = line.trim_start().to_ascii_lowercase();
    [
        "<address",
        "<article",
        "<aside",
        "<blockquote",
        "<div",
        "<dl",
        "<fieldset",
        "<figure",
        "<footer",
        "<form",
        "<h1",
        "<h2",
        "<h3",
        "<h4",
        "<h5",
        "<h6",
        "<header",
        "<hr",
        "<main",
        "<nav",
        "<ol",
        "<p",
        "<pre",
        "<section",
        "<table",
        "<ul",
    ]
    .iter()
    .any(|tag| text.starts_with(tag))
}

/// The opening tag `name` at the start of `text` (after whitespace), together
/// with the rest of the text after it.
fn cut_tag<'a>(text: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
    let start = text.len() - text.trim_start_matches(char::is_whitespace).len();
    let rest = &text[start..];
    let after_open = rest.strip_prefix('<')?;
    if after_open.len() < name.len() || !after_open[..name.len()].eq_ignore_ascii_case(name) {
        return None;
    }
    let boundary = after_open[name.len()..].chars().next();
    if !boundary.is_some_and(|c| c == '>' || c.is_whitespace()) {
        return None;
    }
    let end = rest.find('>')?;
    Some((&rest[..=end], &rest[end + 1..]))
}

/// The document without a leading `<!DOCTYPE …>` declaration.
fn strip_doctype(text: &str) -> &str {
    let lower = text.get(..9).unwrap_or_default().to_ascii_lowercase();
    if lower != "<!doctype" {
        return text;
    }
    match text.find('>') {
        Some(end) => &text[end + 1..],
        None => text,
    }
}

/// An existing HTML document as the compared lines: `<html>` and `<body>` are
/// their own lines, then the body is split at the source line breaks and
/// before every block-level opening tag — the platform's help comparison
/// gives `<p>` and `<div>` a line each (all21 help pages).
fn html_document(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    if let Some((tag, after)) = cut_tag(rest, "html") {
        out.push(tag.to_owned());
        rest = after;
    }
    if let Some((tag, after)) = cut_tag(rest, "body") {
        out.push(tag.to_owned());
        rest = after;
    }
    let rest = rest.strip_prefix('\n').unwrap_or(rest);
    out.extend(split_html_lines(rest));
    if out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

/// Splits HTML body text into the platform's lines: at every newline and
/// before each block-level opening tag.
fn split_html_lines(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut index = 0;
    while index < text.len() {
        let rest = &text[index..];
        if rest.starts_with('\n') {
            out.push(std::mem::take(&mut current));
            index += 1;
            continue;
        }
        if rest.starts_with('<') && !current.is_empty() && is_block_tag(rest) {
            out.push(std::mem::take(&mut current));
            continue;
        }
        let mut chars = rest.chars();
        let Some(ch) = chars.next() else {
            break;
        };
        current.push(ch);
        index += ch.len_utf8();
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

/// The lines compared for a help page: an existing HTML document keeps its
/// tags, while plain text is wrapped into the document form with the first
/// text block in a `<p>`, a block element closing that paragraph, and the
/// document closed on the last line.
pub fn help_lines(bytes: Option<&[u8]>) -> Vec<String> {
    let mut source = lines(bytes)
        .into_iter()
        .map(|line| line.trim_end_matches('\n').to_owned())
        .collect::<Vec<_>>();
    if source.is_empty() {
        return Vec::new();
    }
    let document = source.join("\n");
    // A saved help page starts with a `<!DOCTYPE …>` declaration; the
    // document the platform compares does not (measured on the all21 help
    // pages, whose first compared line is the `<p>` after `<body>`).
    let trimmed = strip_doctype(document.trim_start());
    if cut_tag(trimmed, "html").is_some() {
        return html_document(trimmed);
    }
    let mut out = vec!["<html>".to_owned(), "<body>".to_owned()];
    if source.len() == 1 {
        out.push(format!("<p>{}</p></body></html>", source[0]));
        return out;
    }
    out.push(format!("<p>{}", source[0]));
    let last = source.pop().expect("at least two lines");
    for line in source.iter().skip(1) {
        out.push(line.clone());
    }
    if is_block_tag(&last) {
        out.push("</p>".to_owned());
        out.push(format!("{last}</body></html>"));
    } else {
        out.push(format!("{last}</p></body></html>"));
    }
    out
}

fn quote(line: &str) -> String {
    // The platform prints a tab as the middle dot, so indentation survives a
    // text report without depending on tab stops.
    format!(
        "\"{}\"",
        line.trim_end_matches('\n').replace('\t', "\u{00b7}")
    )
}

/// The report lines of a diff, without indentation.
pub fn render(diff: &TextDiff, texts: &Texts) -> Vec<String> {
    let mut out = Vec::new();
    for hunk in &diff.hunks {
        match hunk.kind {
            HunkKind::Changed => {
                out.push(format!("{}: {} - {}", texts.changed, hunk.first, hunk.last));
                for line in &hunk.left {
                    out.push(format!("< {}", quote(line)));
                }
                for (position, line) in hunk.right.iter().enumerate() {
                    let marker = if position < hunk.left.len() { '>' } else { '<' };
                    out.push(format!("{marker} {}", quote(line)));
                }
            }
            HunkKind::OnlyFirst => {
                out.push(format!(
                    "{}{}: {} - {}",
                    texts.only_first_prefix, texts.first_side_legend, hunk.first, hunk.last
                ));
                for line in &hunk.left {
                    out.push(quote(line));
                }
            }
            HunkKind::OnlySecond => {
                out.push(format!(
                    "{}{}: {} - {}",
                    texts.only_second_prefix, texts.second_side_legend, hunk.first, hunk.last
                ));
                for line in &hunk.right {
                    out.push(quote(line));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{MAIN_VS_FILE_TEXTS, Texts};
    use crate::values::Language;

    fn text(lines: &[&str]) -> Vec<u8> {
        format!("\u{feff}{}", lines.join("\r\n")).into_bytes()
    }

    fn rendered(left: &[&str], right: &[&str]) -> Vec<String> {
        let diff = diff(Some(&text(left)), Some(&text(right)));
        render(&diff, &MAIN_VS_FILE_TEXTS)
    }

    #[test]
    fn one_line_replacement() {
        assert_eq!(
            rendered(&["A"], &["B"]),
            vec!["Изменено: 1 - 1", "< \"A\"", "> \"B\""]
        );
    }

    #[test]
    fn one_to_three() {
        assert_eq!(
            rendered(&["A"], &["B", "C", "D"]),
            vec![
                "Изменено: 1 - 3",
                "< \"A\"",
                "> \"B\"",
                "< \"C\"",
                "< \"D\""
            ]
        );
    }

    #[test]
    fn three_to_one() {
        assert_eq!(
            rendered(&["A", "B", "C"], &["Z"]),
            vec![
                "Изменено: 1 - 3",
                "< \"A\"",
                "< \"B\"",
                "< \"C\"",
                "> \"Z\""
            ]
        );
    }

    #[test]
    fn two_to_two() {
        assert_eq!(
            rendered(&["A", "B"], &["X", "Y"]),
            vec![
                "Изменено: 1 - 2",
                "< \"A\"",
                "< \"B\"",
                "> \"X\"",
                "> \"Y\""
            ]
        );
    }

    #[test]
    fn append_absorbs_the_last_common_line() {
        assert_eq!(
            rendered(&["A", "B"], &["A", "B", "C"]),
            vec!["Изменено: 2 - 3", "< \"B\"", "> \"B\"", "< \"C\""]
        );
    }

    #[test]
    fn prepend_is_one_sided() {
        assert_eq!(
            rendered(&["A", "B", "C"], &["X", "A", "B", "C"]),
            vec!["Объект присутствует только в файле: 1 - 1", "\"X\""]
        );
    }

    #[test]
    fn middle_insert_is_one_sided() {
        assert_eq!(
            rendered(&["A", "B"], &["A", "X", "Y", "B"]),
            vec![
                "Объект присутствует только в файле: 2 - 3",
                "\"X\"",
                "\"Y\""
            ]
        );
    }

    #[test]
    fn middle_delete_is_one_sided() {
        assert_eq!(
            rendered(&["A", "B", "C", "D"], &["A", "D"]),
            vec![
                "Объект присутствует только в основной конфигурации: 2 - 3",
                "\"B\"",
                "\"C\""
            ]
        );
    }

    #[test]
    fn delete_at_end_absorbs_the_last_common_line() {
        assert_eq!(
            rendered(&["A", "B", "C"], &["A"]),
            vec![
                "Изменено: 1 - 3",
                "< \"A\"",
                "< \"B\"",
                "< \"C\"",
                "> \"A\""
            ]
        );
    }

    #[test]
    fn repeated_lines_stay_one_replacement() {
        assert_eq!(
            rendered(&["A", "B", "A"], &["A", "A", "B"]),
            vec![
                "Изменено: 2 - 3",
                "< \"B\"",
                "< \"A\"",
                "> \"A\"",
                "> \"B\""
            ]
        );
    }

    #[test]
    fn swap_stays_one_replacement() {
        assert_eq!(
            rendered(&["A", "B"], &["B", "A"]),
            vec![
                "Изменено: 1 - 2",
                "< \"A\"",
                "< \"B\"",
                "> \"B\"",
                "> \"A\""
            ]
        );
    }

    #[test]
    fn move_first_to_last() {
        assert_eq!(
            rendered(&["A", "B", "C"], &["B", "C", "A"]),
            vec![
                "Объект присутствует только в основной конфигурации: 1 - 1",
                "\"A\"",
                "Изменено: 3 - 4",
                "< \"C\"",
                "> \"C\"",
                "< \"A\""
            ]
        );
    }

    #[test]
    fn insert_then_last_change() {
        assert_eq!(
            rendered(&["A", "B", "C", "D"], &["A", "X", "Y", "B", "C", "Z"]),
            vec![
                "Объект присутствует только в файле: 2 - 3",
                "\"X\"",
                "\"Y\"",
                "Изменено: 6 - 6",
                "< \"D\"",
                "> \"Z\""
            ]
        );
    }

    #[test]
    fn two_unequal_hunks() {
        assert_eq!(
            rendered(
                &["A", "B", "C", "D", "E"],
                &["A", "X", "Y", "B", "C", "D", "Z"]
            ),
            vec![
                "Объект присутствует только в файле: 2 - 3",
                "\"X\"",
                "\"Y\"",
                "Изменено: 7 - 7",
                "< \"E\"",
                "> \"Z\""
            ]
        );
    }

    #[test]
    fn replace_middle_with_two_lines() {
        assert_eq!(
            rendered(&["A", "B", "C"], &["A", "X", "Y", "C"]),
            vec!["Изменено: 2 - 3", "< \"B\"", "> \"X\"", "< \"Y\""]
        );
    }

    #[test]
    fn an_absent_body_is_a_one_sided_block() {
        let diff = diff(None, Some(&text(&["A"])));
        assert_eq!(
            render(&diff, &MAIN_VS_FILE_TEXTS),
            vec!["Объект присутствует только в файле: 1 - 1", "\"A\""]
        );
    }

    #[test]
    fn an_empty_body_is_absent() {
        let empty = "\u{feff}".as_bytes();
        let diff = diff(None, Some(empty));
        assert!(diff.hunks.is_empty());
    }

    #[test]
    fn crlf_is_normalised_and_the_break_stays_in_the_line() {
        assert_eq!(lines(Some(b"A\r\nB\r\n")), vec!["A\n", "B\n"]);
        assert_eq!(lines(Some(b"A\nB")), vec!["A\n", "B"]);
    }

    #[test]
    fn a_final_break_is_a_visible_unchanged_line() {
        assert_eq!(rendered(&["A"], &["A"]), Vec::<String>::new());
        let with_break = diff(Some(b"A\n"), Some(b"A"));
        assert_eq!(
            render(&with_break, &MAIN_VS_FILE_TEXTS),
            vec!["Изменено: 1 - 1", "< \"A\"", "> \"A\""]
        );
    }

    #[test]
    fn help_one_line_is_one_paragraph() {
        assert_eq!(
            help_lines(Some(b"A")),
            vec!["<html>", "<body>", "<p>A</p></body></html>"]
        );
    }

    #[test]
    fn help_text_lines_share_one_paragraph() {
        assert_eq!(
            help_lines(Some(b"A\nB\nC")),
            vec!["<html>", "<body>", "<p>A", "B", "C</p></body></html>"]
        );
    }

    #[test]
    fn help_block_closes_the_paragraph() {
        assert_eq!(
            help_lines(Some(b"line1\nline2\n<div>x</div>")),
            vec![
                "<html>",
                "<body>",
                "<p>line1",
                "line2",
                "</p>",
                "<div>x</div></body></html>"
            ]
        );
    }

    #[test]
    fn help_does_not_decode_entities() {
        assert_eq!(
            help_lines(Some("A &amp; B".as_bytes())),
            vec!["<html>", "<body>", "<p>A &amp; B</p></body></html>"]
        );
    }

    #[test]
    fn texts_without_side_names_still_render() {
        let static_texts = Texts {
            language: Language::Russian,
            platform_compatibility: None,
            configuration: "",
            object_changed: "",
            order_changed: "",
            values_differ: "",
            set_values_differ: "",
            values_prefix: "",
            changed: "",
            value: "",
            yes: "",
            no: "",
            only_first_prefix: "",
            only_second_prefix: "",
            first_side: "",
            second_side: "",
            first_side_legend: "",
            second_side_legend: "",
            object_module: "",
            manager_module: "",
            record_set_module: "",
            value_manager_module: "",
            command_module: "",
            ordinary_application_module: "",
            managed_application_module: "",
            external_connection_module: "",
            session_module: "",
            module: "",
            schedule: "",
            logo: "",
            form: "",
            additional_indexes: "",
            picture: "",
            help_topic: "",
            template: "",
            style: "",
            rights: "",
            interface: "",
            client_application_interface: "",
            home_page_work_area: "",
            home_page_template: "",
            home_page_column: "",
            interface_top: "",
            interface_left: "",
            standard_panel: "",
            standalone_configuration_content: "",
            table: "",
            row_formats: "",
            row_format_default: "",
            column: "",
            width: "",
            graphical_schema_field: "",
            properties: "",
            use_grid: "",
            business_process_flowchart_points: "",
            package: "",
            ws_definition: "",
            command_interface: "",
            commands_visibility: "",
            aggregates: "",
            aggregate_elements: "",
            elements_differ: "",
            by_default: "",
            command: "",
        };
        let diff = diff(Some(&text(&["A"])), Some(&text(&["B"])));
        assert_eq!(
            render(&diff, &static_texts),
            vec![": 1 - 1", "< \"A\"", "> \"B\""]
        );
    }
}
