// SPDX-License-Identifier: AGPL-3.0-only

//! The dataset against the pinned source files it was built from.
//!
//! Four hard assertions:
//!
//! 1. `confusables.txt` has exactly 6,565 mappings, and each one equals what
//!    `Dataset::prototype` returns. The dataset maps nothing else.
//! 2. For all 1,114,112 code points, surrogates included, the category from
//!    `Dataset::idna2008_category` equals `Idna2008.txt`.
//! 3. Building the dataset twice in one process gives identical bytes.
//! 4. The committed data file and manifest equal a fresh build.
//!
//! The two source files are parsed here by code written for this test. It
//! shares nothing with the dataset writer in `xtask` or the reader in the
//! library, so the comparison is between independent readings of the files.

use std::collections::BTreeMap;

use conformance::{read_source, record, sources_dir};
use confusable_domains::dataset::{Dataset, Idna2008Category};
use xtask::sources::sha256_hex;

const CONFUSABLES: &str = "unicode/17.0.0/security/confusables.txt";
const IDNA2008: &str = "unicode/17.0.0/idna/Idna2008.txt";

const CODE_POINTS: usize = 0x110000;

/// The part of a Unicode data file line before its `#` comment, trimmed.
fn data_of(line: &str) -> &str {
    line.split('#').next().unwrap_or("").trim()
}

fn hex(text: &str) -> u32 {
    u32::from_str_radix(text, 16).unwrap_or_else(|_| panic!("not a code point: {text:?}"))
}

/// Reads `confusables.txt`: one `(source, target)` per data line, in file
/// order.
fn read_confusables(text: &str) -> Vec<(char, String)> {
    let mut mappings = Vec::new();
    for line in text.lines() {
        let data = data_of(line);
        if data.is_empty() {
            continue;
        }
        let fields: Vec<&str> = data.split(';').map(str::trim).collect();
        assert_eq!(fields.len(), 3, "unexpected line: {line:?}");
        let source = char::from_u32(hex(fields[0])).expect("the source is a scalar value");
        let target: String = fields[1]
            .split_whitespace()
            .map(|code_point| char::from_u32(hex(code_point)).expect("a scalar value"))
            .collect();
        assert!(!target.is_empty(), "empty target: {line:?}");
        mappings.push((source, target));
    }
    mappings
}

/// Reads `Idna2008.txt` into one category per code point and the number of
/// data lines. Panics if a code point gets no value or two values.
fn read_idna2008(text: &str) -> (Vec<Idna2008Category>, usize) {
    let mut table: Vec<Option<Idna2008Category>> = vec![None; CODE_POINTS];
    let mut lines = 0;
    for line in text.lines() {
        let data = data_of(line);
        if data.is_empty() {
            continue;
        }
        lines += 1;
        let (span, name) = data
            .split_once(';')
            .unwrap_or_else(|| panic!("unexpected line: {line:?}"));
        let category = match name.trim() {
            "PVALID" => Idna2008Category::Pvalid,
            "CONTEXTJ" => Idna2008Category::ContextJ,
            "CONTEXTO" => Idna2008Category::ContextO,
            "DISALLOWED" => Idna2008Category::Disallowed,
            "UNASSIGNED" => Idna2008Category::Unassigned,
            other => panic!("unknown category {other:?}"),
        };
        let span = span.trim();
        let (first, last) = match span.split_once("..") {
            Some((first, last)) => (hex(first), hex(last)),
            None => (hex(span), hex(span)),
        };
        assert!(first <= last && (last as usize) < CODE_POINTS, "{line:?}");
        for code_point in first..=last {
            let slot = &mut table[code_point as usize];
            assert!(slot.is_none(), "U+{code_point:04X} has two values");
            *slot = Some(category);
        }
    }
    let table = table
        .into_iter()
        .enumerate()
        .map(|(code_point, category)| {
            category.unwrap_or_else(|| panic!("U+{code_point:04X} has no value"))
        })
        .collect();
    (table, lines)
}

#[test]
fn dataset_matches_sources() {
    let dataset = Dataset::embedded();
    assert_eq!(dataset.unicode_version(), "17.0.0");

    // 1. Every mapping in confusables.txt, and nothing else.
    let confusables_text = read_source(CONFUSABLES);
    assert!(
        confusables_text.contains("\n# Version: 17.0.0\n"),
        "not confusables.txt 17.0.0"
    );
    let mappings = read_confusables(&confusables_text);
    assert_eq!(mappings.len(), 6565, "mappings in confusables.txt");
    let by_source: BTreeMap<char, &str> = mappings
        .iter()
        .map(|(source, target)| (*source, target.as_str()))
        .collect();
    assert_eq!(by_source.len(), 6565, "distinct sources in confusables.txt");

    let mut prototype_mismatches = Vec::new();
    for (source, target) in &mappings {
        if dataset.prototype(*source) != Some(target.as_str()) {
            prototype_mismatches.push(*source);
        }
    }
    assert!(
        prototype_mismatches.is_empty(),
        "prototype() differs from confusables.txt for {prototype_mismatches:?}"
    );
    // The other direction: every character the dataset maps is in the file
    // with the same target, so the dataset has no mapping of its own.
    let mut mapped = 0;
    for c in '\0'..=char::MAX {
        if let Some(prototype) = dataset.prototype(c) {
            mapped += 1;
            assert_eq!(by_source.get(&c), Some(&prototype), "{c:?}");
        }
    }
    assert_eq!(mapped, 6565, "characters the dataset maps");
    assert_eq!(dataset.mapping_count(), 6565);

    // 2. The category of every code point, surrogates included.
    let idna2008_text = read_source(IDNA2008);
    assert!(
        idna2008_text.starts_with("# Idna2008-17.0.0.txt\n"),
        "not Idna2008.txt 17.0.0"
    );
    let (table, source_ranges) = read_idna2008(&idna2008_text);
    assert_eq!(source_ranges, 3066, "ranges in Idna2008.txt");
    assert_eq!(table.len(), 1_114_112);
    let mut compared = 0;
    let mut surrogates = 0;
    let mut category_mismatches = Vec::new();
    let mut per_category: BTreeMap<&str, u32> = BTreeMap::new();
    for (code_point, expected) in (0u32..).zip(&table) {
        let actual = dataset.idna2008_category(code_point);
        if actual != *expected {
            category_mismatches.push(code_point);
        }
        compared += 1;
        if (0xD800..=0xDFFF).contains(&code_point) {
            surrogates += 1;
        }
        *per_category.entry(expected.name()).or_default() += 1;
    }
    assert_eq!(compared, 1_114_112, "code points compared");
    assert_eq!(surrogates, 2048, "surrogates compared");
    assert!(
        category_mismatches.is_empty(),
        "idna2008_category() differs from Idna2008.txt for {} code points, first U+{:04X}",
        category_mismatches.len(),
        category_mismatches.first().copied().unwrap_or(0)
    );
    // How many code points Idna2008.txt 17.0.0 puts in each category.
    let count = |name: &str| per_category.get(name).copied().unwrap_or(0);
    assert_eq!(count("PVALID"), 143_208);
    assert_eq!(count("CONTEXTJ"), 2);
    assert_eq!(count("CONTEXTO"), 25);
    assert_eq!(count("DISALLOWED"), 156_213);
    assert_eq!(count("UNASSIGNED"), 814_664);
    assert_eq!(per_category.values().sum::<u32>(), 1_114_112);
    assert_eq!(dataset.range_count(), 3066);

    // 3. Two builds in this process give the same bytes.
    let first = xtask::dataset::build(&sources_dir()).expect("the dataset builds");
    let second = xtask::dataset::build(&sources_dir()).expect("the dataset builds again");
    assert!(first.data == second.data, "two builds, two data files");
    assert!(
        first.manifest == second.manifest,
        "two builds, two manifests"
    );
    assert_eq!(first.mappings, 6565);
    assert_eq!(first.ranges, 3066);

    // 4. The committed files are a fresh build, byte for byte.
    let committed_dir = xtask::committed_dataset_dir();
    for (name, fresh) in first.files() {
        let path = committed_dir.join(name);
        let committed =
            std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        assert!(
            committed == fresh,
            "{} is not what the pinned sources build: committed sha256 {}, fresh build sha256 {}",
            path.display(),
            sha256_hex(&committed),
            sha256_hex(fresh)
        );
    }
    // The dataset compiled into the library is that same data file.
    assert_eq!(
        *dataset,
        Dataset::from_unverified(&first.data).expect("the fresh build parses")
    );

    record(
        "dataset_matches_sources",
        &[
            ("unicode_version", &dataset.unicode_version()),
            ("dataset_version", &dataset.dataset_version()),
            ("format_version", &dataset.format_version()),
            ("confusables_mappings", &mappings.len()),
            ("prototype_mismatches", &prototype_mismatches.len()),
            ("code_points", &compared),
            ("surrogates", &surrogates),
            ("category_mismatches", &category_mismatches.len()),
            ("idna2008_ranges", &source_ranges),
            ("pvalid", &count("PVALID")),
            ("contextj", &count("CONTEXTJ")),
            ("contexto", &count("CONTEXTO")),
            ("disallowed", &count("DISALLOWED")),
            ("unassigned", &count("UNASSIGNED")),
            ("builds_compared", &2),
            ("data_file_bytes", &first.data.len()),
            ("data_file_sha256", &sha256_hex(&first.data)),
            ("manifest_sha256", &sha256_hex(&first.manifest)),
        ],
    );
}
