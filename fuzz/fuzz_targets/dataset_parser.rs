// SPDX-License-Identifier: AGPL-3.0-only

//! Fuzz target for the dataset parser.
//!
//! The input is a data file as bytes, given to `Dataset::from_unverified`.
//!
//! Properties, each of which holds for every input:
//!
//! - the parser does not panic;
//! - a file the parser accepts is the one valid spelling of its content. It
//!   is read a second time here, by a reader that shares no code with the
//!   parser and takes each line apart in the plainest way; every rule of
//!   `docs/dataset-format.md` is checked again on what that reader finds,
//!   and every line must be exactly what the format writes for the values
//!   on it;
//! - the lookups of the accepted dataset return what the lines of the file
//!   say: each source has the prototype on its line, the dataset has no
//!   other mapping, and each range has the category on its line;
//! - the functions that take a dataset do not panic with a dataset the
//!   parser accepted, whatever its content, and the skeleton properties that
//!   do not depend on the content of the data still hold;
//! - a name that `validate_with` accepts with such a dataset has an ASCII
//!   form of lower-case letters, digits, hyphens and dots, whatever
//!   categories the dataset gives to ASCII.

#![no_main]

use confusable_domains::dataset::{
    Dataset, Idna2008Category, FORMAT_VERSION, MAX_PROTOTYPE_CODE_POINTS,
};
use confusable_domains::idna2008::validate_with;
use confusable_domains::punycode;
use confusable_domains::skeleton::{
    bidi_skeleton, bidi_skeleton_full_path, internal_skeleton, Direction,
};
use libfuzzer_sys::fuzz_target;

/// How many characters of the file's mappings are tried as text.
const PROBE_CHARACTERS: usize = 48;

fuzz_target!(|data: &[u8]| {
    let dataset = match Dataset::from_unverified(data) {
        Ok(dataset) => dataset,
        Err(error) => {
            // An error can be displayed.
            let _ = error.to_string();
            return;
        }
    };
    let probe = check_against_the_text(&dataset, data);
    use_the_dataset(&dataset, &probe);
});

/// Reads an accepted file again and holds the dataset to it.
///
/// Returns some of the characters the file's mappings name, as text to try
/// the dataset on.
fn check_against_the_text(dataset: &Dataset, data: &[u8]) -> String {
    let text = std::str::from_utf8(data).expect("an accepted file is UTF-8");
    assert!(text.is_ascii(), "an accepted file is ASCII");
    let lines = text
        .strip_suffix('\n')
        .expect("an accepted file ends with a line feed");
    let mut lines = lines.split('\n');

    // The header.
    assert_eq!(lines.next(), Some("confusable-domains-data"));
    assert_eq!(dataset.format_version(), FORMAT_VERSION);
    assert_eq!(lines.next(), Some("format-version 1"));
    assert!(dataset.dataset_version() >= 1);
    assert_eq!(
        lines.next(),
        Some(format!("dataset-version {}", dataset.dataset_version()).as_str())
    );
    assert_eq!(
        lines.next(),
        Some(format!("unicode-version {}", dataset.unicode_version()).as_str())
    );
    let components: Vec<&str> = dataset.unicode_version().split('.').collect();
    assert_eq!(components.len(), 3, "{:?}", dataset.unicode_version());
    for component in components {
        let value: u16 = component.parse().expect("a version component is a number");
        assert!(value <= 999, "{component}");
        assert_eq!(value.to_string(), component);
    }

    // The confusables section.
    assert_eq!(lines.next(), Some("[confusables]"));
    let mut probe = String::new();
    let mut probe_characters = 0;
    let mut mappings = 0;
    let mut previous_source: Option<u32> = None;
    loop {
        let line = lines.next().expect("the confusables section ends");
        if line == "[idna2008]" {
            break;
        }
        let (source, _) = line.split_once(';').expect("a mapping has a semicolon");
        let source = code_point(source);
        assert!(previous_source < Some(source), "{line}: out of order");
        let source_character = char::from_u32(source).expect("a source is a scalar value");
        let prototype = dataset
            .prototype(source_character)
            .expect("a source has a prototype");

        let targets: Vec<String> = prototype
            .chars()
            .map(|target| format!("{:04X}", u32::from(target)))
            .collect();
        assert!(
            (1..=MAX_PROTOTYPE_CODE_POINTS).contains(&targets.len()),
            "{line}"
        );
        assert_eq!(format!("{source:04X};{}", targets.join(" ")), line);
        assert!(
            !prototype.chars().eq([source_character]),
            "{line}: a mapping to the source alone"
        );

        // The code point before a source has no line of its own unless it is
        // the source before, so it has no prototype.
        if let Some(before) = source.checked_sub(1) {
            if previous_source != Some(before) {
                if let Some(before) = char::from_u32(before) {
                    assert_eq!(dataset.prototype(before), None, "before {line}");
                }
            }
        }

        if probe_characters < PROBE_CHARACTERS {
            probe.push(source_character);
            probe.push_str(prototype);
            probe_characters += 1 + targets.len();
        }
        previous_source = Some(source);
        mappings += 1;
    }
    assert_eq!(mappings, dataset.mapping_count());

    // The IDNA2008 section.
    let mut ranges = 0;
    let mut next = 0;
    let mut previous_category: Option<Idna2008Category> = None;
    for line in lines {
        let (span, _) = line.split_once(';').expect("a range has a semicolon");
        let (first, last) = span.split_once("..").expect("a range has two ends");
        let (first, last) = (code_point(first), code_point(last));
        assert_eq!(first, next, "{line}: a gap or an overlap");
        assert!(first <= last && last <= 0x10FFFF, "{line}");

        let category = dataset.idna2008_category(first);
        assert_eq!(format!("{first:04X}..{last:04X};{category}"), line);
        assert_eq!(dataset.idna2008_category(last), category, "{line}");
        assert_eq!(
            dataset.idna2008_category(first + (last - first) / 2),
            category,
            "{line}"
        );
        assert_ne!(previous_category, Some(category), "{line}: not merged");

        previous_category = Some(category);
        next = last + 1;
        ranges += 1;
    }
    assert_eq!(next, 0x110000, "the ranges stop before U+10FFFF");
    assert_eq!(ranges, dataset.range_count());

    // A value above U+10FFFF is not a code point.
    for beyond in [0x110000, u32::MAX] {
        assert_eq!(
            dataset.idna2008_category(beyond),
            Idna2008Category::Disallowed
        );
    }

    probe
}

/// A hexadecimal number, read leniently. That it is spelled the one valid
/// way is checked by writing it again and comparing the lines.
fn code_point(token: &str) -> u32 {
    u32::from_str_radix(token, 16).expect("a code point is a hexadecimal number")
}

/// Runs the functions that take a dataset, with text made of the characters
/// the dataset has mappings for.
fn use_the_dataset(dataset: &Dataset, probe: &str) {
    let characters: Vec<char> = probe.chars().collect();
    // The probe as it is, and as a name of short labels.
    let labels: Vec<String> = characters
        .chunks(4)
        .map(|label| label.iter().collect())
        .collect();
    let mut texts = vec![probe.to_string(), labels.join(".")];
    // And its first label in the `xn--` form.
    if let Some(Ok(encoded)) = labels.first().map(|label| punycode::encode(label)) {
        texts.push(format!("xn--{encoded}.example"));
    }
    texts.push("example.com".to_string());

    for text in &texts {
        let limit = text.chars().count() * 4 * MAX_PROTOTYPE_CODE_POINTS * 4;
        assert!(internal_skeleton(dataset, text).chars().count() <= limit);
        for direction in [
            Direction::LeftToRight,
            Direction::RightToLeft,
            Direction::FirstStrong,
        ] {
            let result = bidi_skeleton(dataset, direction, text);
            assert_eq!(
                result,
                bidi_skeleton_full_path(dataset, direction, text),
                "{direction:?}: {text:?}"
            );
            assert!(result.chars().count() <= limit);
        }
        match validate_with(dataset, text) {
            Ok(name) => assert!(
                name.ascii()
                    .bytes()
                    .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.')),
                "{text:?} has the ASCII form {:?}",
                name.ascii()
            ),
            Err(error) => {
                let _ = error.to_string();
            }
        }
    }
}
