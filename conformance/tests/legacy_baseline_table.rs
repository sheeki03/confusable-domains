// SPDX-License-Identifier: AGPL-3.0-only

//! The baseline's table of look-alikes against the Unicode data that
//! replaces it.
//!
//! At the baseline, tirith v0.5.0, the confusable check replaced single
//! characters through a hand-picked table of 89 pairs, kept here unchanged
//! in `baseline/`. The library does not carry that table. Its `legacy`
//! module compares names by the skeleton of UTS #39, with the prototypes of
//! the dataset. `BASELINE.md` says what that changes, in numbers, and this
//! test is where the numbers come from.
//!
//! Each line of the table is a source character and the ASCII character the
//! baseline replaced it with. Hard assertions, all with exact counts:
//!
//! 1. The table has 89 pairs, each source once, and every target is ASCII.
//! 2. For 59 pairs the source and the target have equal skeletons, so the
//!    dataset knows the pair.
//! 3. For 24 more, the source is a character that UTS #46 maps to the
//!    target in lower case: 21 full-width letters and three kinds of full
//!    stop. They have no place in a mapped name, so a caller that passes a
//!    name through `uts46::to_unicode` first loses nothing.
//! 4. The other 6 are an asserted list. The Unicode data does not pair them
//!    with the baseline's target.
//!
//! The baseline lower-cased a name before it used the table, and the
//! library lower-cases ASCII only. So the table's pairs with an upper-case
//! source are compared here as they are written, capital against capital.

use std::collections::BTreeSet;
use std::path::PathBuf;

use conformance::record;
use confusable_domains::dataset::Dataset;
use confusable_domains::skeleton::skeleton;
use confusable_domains::uts46;

/// The baseline's table, relative to the workspace root.
const BASELINE_TABLE: &str =
    "baseline/tirith-v0.5.0/crates/tirith-core/assets/data/confusables.txt";

/// The pairs the Unicode data does not have: the source, the baseline's
/// target, and the prototype the dataset gives the source.
const NOT_IN_UNICODE_DATA: [(char, char, Option<&str>); 6] = [
    // GREEK SMALL LETTER EPSILON: the data pairs it with U+A793 LATIN SMALL
    // LETTER C WITH BAR.
    ('\u{3B5}', 'e', Some("\u{A793}")),
    // GREEK SMALL LETTER CHI.
    ('\u{3C7}', 'x', None),
    // LATIN SMALL LETTER DOTLESS I: the data pairs it with i, the baseline
    // with l.
    ('\u{131}', 'l', Some("i")),
    // LATIN LETTER SMALL CAPITAL A, L and R.
    ('\u{1D00}', 'A', None),
    ('\u{29F}', 'L', None),
    ('\u{280}', 'R', None),
];

/// Reads the baseline's format: on each data line a source code point and a
/// target code point in hexadecimal, separated by white space. A hash mark
/// starts a comment.
fn read_table(text: &str) -> Vec<(char, char)> {
    let scalar = |field: &str| {
        u32::from_str_radix(field, 16)
            .ok()
            .and_then(char::from_u32)
            .unwrap_or_else(|| panic!("not a scalar value: {field:?}"))
    };
    let mut pairs = Vec::new();
    for line in text.lines() {
        let data = line.split('#').next().unwrap_or("").trim();
        if data.is_empty() {
            continue;
        }
        let fields: Vec<&str> = data.split_whitespace().collect();
        let &[source, target] = fields.as_slice() else {
            panic!("not two fields: {line:?}");
        };
        pairs.push((scalar(source), scalar(target)));
    }
    pairs
}

#[test]
fn legacy_baseline_table() {
    let dataset = Dataset::embedded();
    assert_eq!(dataset.unicode_version(), "17.0.0");

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(BASELINE_TABLE);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let pairs = read_table(&text);

    // 1. The size of the table.
    assert_eq!(pairs.len(), 89, "pairs in the baseline's table");
    let sources: BTreeSet<char> = pairs.iter().map(|&(source, _)| source).collect();
    assert_eq!(sources.len(), 89, "distinct sources");
    assert!(pairs.iter().all(|&(_, target)| target.is_ascii()));
    assert!(pairs.iter().all(|&(source, _)| !source.is_ascii()));

    let mut equal_skeletons = 0;
    let mut mapped_by_uts46 = Vec::new();
    let mut neither = Vec::new();
    for &(source, target) in &pairs {
        // 2. The pair as the dataset has it.
        let source_text = source.to_string();
        let target_text = target.to_string();
        if skeleton(dataset, &source_text) == skeleton(dataset, &target_text) {
            equal_skeletons += 1;
            continue;
        }
        // 3. The source inside a name, through the mapping of UTS #46. The
        // letters around it keep a mapped full stop from making an empty
        // label.
        let (mapped, result) = uts46::to_unicode(&format!("a{source}b"));
        if result.is_ok() && mapped == format!("a{}b", target.to_ascii_lowercase()) {
            mapped_by_uts46.push(source);
            continue;
        }
        neither.push((source, target, dataset.prototype(source)));
    }

    assert_eq!(equal_skeletons, 59, "pairs with equal skeletons");

    assert_eq!(mapped_by_uts46.len(), 24, "pairs that UTS #46 maps");
    let full_width_letters = mapped_by_uts46
        .iter()
        .filter(|&&source| {
            ('\u{FF21}'..='\u{FF3A}').contains(&source)
                || ('\u{FF41}'..='\u{FF5A}').contains(&source)
        })
        .count();
    assert_eq!(full_width_letters, 21);
    // FULLWIDTH FULL STOP, IDEOGRAPHIC FULL STOP and HALFWIDTH IDEOGRAPHIC
    // FULL STOP.
    let full_stops: Vec<char> = mapped_by_uts46
        .iter()
        .copied()
        .filter(|source| ['\u{FF0E}', '\u{3002}', '\u{FF61}'].contains(source))
        .collect();
    assert_eq!(full_stops.len(), 3);
    assert_eq!(full_width_letters + full_stops.len(), mapped_by_uts46.len());

    // 4. The rest, in the order of the table.
    assert_eq!(neither, NOT_IN_UNICODE_DATA);
    assert_eq!(
        equal_skeletons + mapped_by_uts46.len() + neither.len(),
        pairs.len()
    );

    record(
        "legacy_baseline_table",
        &[
            ("unicode_version", &dataset.unicode_version()),
            ("pairs", &pairs.len()),
            ("equal_skeletons", &equal_skeletons),
            ("mapped_by_uts46", &mapped_by_uts46.len()),
            ("mapped_full_width_letters", &full_width_letters),
            ("mapped_full_stops", &full_stops.len()),
            ("not_in_unicode_data", &neither.len()),
        ],
    );
}
