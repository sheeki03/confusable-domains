// SPDX-License-Identifier: AGPL-3.0-only

//! UTS #39 skeletons against `confusables.txt` 17.0.0, the examples of
//! UTS #39 section 4, and ICU's vectors for the bidirectional skeleton.
//!
//! Sources:
//!
//! - `confusables.txt` for Unicode 17.0.0, pinned under `data/sources`.
//! - Unicode Technical Standard #39, "Unicode Security Mechanisms",
//!   revision 32 (Unicode 17.0.0), section 4, "Confusable Detection", and
//!   section 4.1, "Whole-Script Confusables".
//!   <https://www.unicode.org/reports/tr39/tr39-32.html>
//! - ICU's own tests of the skeleton, `IntlTestSpoof::testConfData` and
//!   `IntlTestSpoof::testBidiSkeleton` in
//!   `icu4c/source/test/intltest/itspoof.cpp`.
//!
//! Five hard assertions, all with exact counts:
//!
//! 1. **Every mapping, by ICU's method.** `confusables.txt` has 6,565
//!    mappings. `testConfData` skips a mapping whose source is not in
//!    Normalization Form D, because the skeleton decomposes its input first
//!    and so never looks that source up, and a mapping whose source is
//!    default ignorable, because the skeleton removes it. That skips 1,065
//!    and then 1. For each of the other 5,499,
//!    `internal_skeleton(source)` equals the target in Normalization Form
//!    D. No failure. The skips are needed: 28 of the skipped mappings do
//!    not satisfy the equation, and they are counted.
//! 2. **The same 5,499 through `skeleton`.** A single character is
//!    displayed as it is stored, so the plain skeleton of each source is
//!    its internal skeleton. 1,006 of the sources have a Bidi_Class that
//!    makes `skeleton` run the reordering.
//! 3. **The examples of UTS #39 section 4.** The prototype of U+0153; the
//!    worked example of the bidirectional skeleton with each of its
//!    intermediate sequences R, R′ and R″; the four pairs of confusable
//!    strings, as equal skeletons; and the two lines of data the section
//!    quotes. With them, the definition the section gives for the plain
//!    skeleton, skeleton(X) = bidiSkeleton(LTR, X), on a string of this
//!    suite's own for which the direction matters.
//! 4. **ICU's four vectors** for the bidirectional skeleton, which are the
//!    two strings of the worked example in a left-to-right and in a
//!    right-to-left context.
//! 5. **The internal skeleton is not idempotent for exactly 13 code
//!    points.** UTS #39 says that the skeleton of a skeleton is the
//!    skeleton. With the 17.0.0 data it is not, for the 13 code points
//!    listed below and for no other, among the mapped code points and among
//!    all 1,112,064 scalar values.
//!
//! `confusables.txt` is parsed here by code written for this test, which
//! shares nothing with the dataset writer or the library's reader.
//! Normalization Form D and Default_Ignorable_Code_Point, which decide the
//! skips and the expected values in 1, come from ICU4X, as they come from
//! ICU's own normaliser and properties in ICU's test.

use std::collections::BTreeSet;

use conformance::{read_source, record};
use confusable_domains::dataset::Dataset;
use confusable_domains::skeleton::{
    bidi_skeleton, bidi_skeleton_full_path, bidi_skeleton_steps, internal_skeleton, skeleton,
    Direction,
};
use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::props::{BidiClass, DefaultIgnorableCodePoint};
use icu_properties::{CodePointMapData, CodePointSetData};

const CONFUSABLES: &str = "unicode/17.0.0/security/confusables.txt";

/// The worked example of UTS #39 section 4, first string: LATIN CAPITAL
/// LETTER A, DIGIT ONE, LESS-THAN SIGN, HEBREW LETTER SHIN, HEBREW POINT SIN
/// DOT.
const S1: &str = "A1<\u{5E9}\u{5C2}";

/// The worked example, second string: GREEK CAPITAL LETTER ALPHA, HEBREW
/// LETTER SHIN, HEBREW POINT HOLAM HASER FOR VAV, GREATER-THAN SIGN, DIGIT
/// ONE.
const S2: &str = "\u{391}\u{5E9}\u{5BA}>1";

/// The code points whose internal skeleton changes when the internal
/// skeleton is taken again.
const NOT_IDEMPOTENT: [u32; 13] = [
    0x01C4, 0x01C5, 0x01C6, 0x048B, 0x321D, 0xFBA4, 0xFBA5, 0xFBB0, 0xFBB1, 0xFE81, 0xFE82, 0xFEF5,
    0xFEF6,
];

/// One data line of `confusables.txt`.
struct Mapping {
    /// The line number in the file, from 1.
    line: usize,
    source: char,
    target: String,
}

/// Reads `confusables.txt`: on each data line, a source code point, a
/// target sequence and the type `MA`, separated by semicolons. A hash mark
/// starts a comment.
fn read_confusables(text: &str) -> Vec<Mapping> {
    let scalar = |field: &str| {
        u32::from_str_radix(field, 16)
            .ok()
            .and_then(char::from_u32)
            .unwrap_or_else(|| panic!("not a scalar value: {field:?}"))
    };
    let mut mappings = Vec::new();
    for (index, line) in text.lines().enumerate() {
        // The file starts with a byte order mark.
        let line = line.trim_start_matches('\u{FEFF}');
        let data = line.split('#').next().unwrap_or("").trim();
        if data.is_empty() {
            continue;
        }
        let fields: Vec<&str> = data.split(';').map(str::trim).collect();
        let &[source, target, kind] = fields.as_slice() else {
            panic!("line {}: not three fields: {line:?}", index + 1);
        };
        // UTS #39: the third field is obsolete and always `MA`.
        assert_eq!(kind, "MA", "line {}", index + 1);
        let target: String = target.split_whitespace().map(scalar).collect();
        assert!(!target.is_empty(), "line {}: empty target", index + 1);
        mappings.push(Mapping {
            line: index + 1,
            source: scalar(source),
            target,
        });
    }
    mappings
}

/// The code points of `text`, for a failure message.
fn hex(text: &str) -> String {
    let code_points: Vec<String> = text.chars().map(|c| format!("{:04X}", c as u32)).collect();
    code_points.join(" ")
}

#[test]
fn uts39_skeleton() {
    let dataset = Dataset::embedded();
    assert_eq!(dataset.unicode_version(), "17.0.0");

    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let default_ignorable = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    let bidi_class = CodePointMapData::<BidiClass>::new();

    let text = read_source(CONFUSABLES);
    assert!(
        text.contains("\n# Version: 17.0.0\n"),
        "not confusables.txt 17.0.0"
    );
    let mappings = read_confusables(&text);
    assert_eq!(mappings.len(), 6565, "mappings in confusables.txt");
    let sources: BTreeSet<char> = mappings.iter().map(|mapping| mapping.source).collect();
    assert_eq!(sources.len(), 6565, "distinct sources in confusables.txt");

    // 1 and 2. Every mapping, by ICU's method.
    let mut skipped_not_nfd = 0;
    let mut skipped_default_ignorable = 0;
    let mut skipped_that_would_fail = 0;
    let mut checked = 0;
    let mut sources_reordered = 0;
    let mut failures = Vec::new();
    let mut plain_skeleton_differences = Vec::new();
    for mapping in &mappings {
        let source = mapping.source.to_string();
        let expected = nfd.normalize(&mapping.target);
        let actual = internal_skeleton(dataset, &source);

        // The two skips of ICU's testConfData, in its order.
        if !nfd.is_normalized(&source) {
            skipped_not_nfd += 1;
            skipped_that_would_fail += usize::from(actual != expected);
            continue;
        }
        if default_ignorable.contains(mapping.source) {
            skipped_default_ignorable += 1;
            skipped_that_would_fail += usize::from(actual != expected);
            continue;
        }

        checked += 1;
        if actual != expected {
            failures.push(format!(
                "line {}: internal_skeleton({}) is [{}], and the target in NFD is [{}]",
                mapping.line,
                hex(&source),
                hex(&actual),
                hex(&expected)
            ));
        }

        // 2. The plain skeleton of one character, with and without the
        // shortcut that skips the reordering.
        if skeleton(dataset, &source) != actual
            || bidi_skeleton_full_path(dataset, Direction::LeftToRight, &source) != actual
        {
            plain_skeleton_differences.push(mapping.line);
        }
        sources_reordered += usize::from(matches!(
            bidi_class.get(mapping.source),
            BidiClass::RightToLeft
                | BidiClass::ArabicLetter
                | BidiClass::ArabicNumber
                | BidiClass::RightToLeftEmbedding
                | BidiClass::RightToLeftOverride
                | BidiClass::RightToLeftIsolate
        ));
    }
    assert!(
        failures.is_empty(),
        "{} mappings fail: {failures:#?}",
        failures.len()
    );
    assert_eq!(skipped_not_nfd, 1065, "skipped: the source is not in NFD");
    assert_eq!(
        skipped_default_ignorable, 1,
        "skipped: the source is default ignorable"
    );
    assert_eq!(checked, 5499, "mappings checked");
    assert_eq!(
        skipped_not_nfd + skipped_default_ignorable + checked,
        mappings.len()
    );
    // What the skips are for.
    assert_eq!(skipped_that_would_fail, 28);
    assert!(
        plain_skeleton_differences.is_empty(),
        "skeleton() is not internal_skeleton() for the source on lines {plain_skeleton_differences:?}"
    );
    assert_eq!(sources_reordered, 1006);

    // 3. The examples of UTS #39 section 4.

    // The prototype of U+0153 LATIN SMALL LIGATURE OE is o, e. A character
    // without a prototype in the data is its own prototype, and o and e
    // have none.
    assert_eq!(dataset.prototype('\u{153}'), Some("oe"));
    assert_eq!(dataset.prototype('o'), None);
    assert_eq!(dataset.prototype('e'), None);
    assert_eq!(internal_skeleton(dataset, "\u{153}"), "oe");
    assert_eq!(internal_skeleton(dataset, "oe"), "oe");
    let prototype_examples = 1;

    // The worked example: the reordered sequence R, R′ after rule L3, R″
    // after rule L4, and the bidiSkeleton, for S1 and for S2 in a
    // left-to-right context. Both skeletons are LATIN CAPITAL LETTER A,
    // LATIN SMALL LETTER L, LESS-THAN SIGN, HEBREW LETTER SHIN, COMBINING
    // DOT ABOVE.
    let mut worked_example_sequences = 0;
    for (input, reordered, marks_after_bases, mirrored) in [
        (
            S1,
            "A1<\u{5C2}\u{5E9}",
            "A1<\u{5E9}\u{5C2}",
            "A1<\u{5E9}\u{5C2}",
        ),
        (
            S2,
            "\u{391}1>\u{5BA}\u{5E9}",
            "\u{391}1>\u{5E9}\u{5BA}",
            "\u{391}1<\u{5E9}\u{5BA}",
        ),
    ] {
        let steps = bidi_skeleton_steps(Direction::LeftToRight, input);
        assert_eq!(steps.reordered, reordered, "R of [{}]", hex(input));
        assert_eq!(
            steps.marks_after_bases,
            marks_after_bases,
            "R′ of [{}]",
            hex(input)
        );
        assert_eq!(steps.mirrored, mirrored, "R″ of [{}]", hex(input));
        // The bidiSkeleton is the internal skeleton of R″.
        assert_eq!(
            internal_skeleton(dataset, &steps.mirrored),
            "Al<\u{5E9}\u{307}"
        );
        assert_eq!(
            bidi_skeleton(dataset, Direction::LeftToRight, input),
            "Al<\u{5E9}\u{307}"
        );
        worked_example_sequences += 4;
    }
    // S1 and S2 are confusable in a left-to-right context and not in a
    // right-to-left one.
    assert_eq!(skeleton(dataset, S1), skeleton(dataset, S2));
    assert_ne!(
        bidi_skeleton(dataset, Direction::RightToLeft, S1),
        bidi_skeleton(dataset, Direction::RightToLeft, S2)
    );

    // The definition: skeleton(X) = bidiSkeleton(LTR, X). Every string of
    // the section begins with a left-to-right letter, so on them a skeleton
    // that took its direction from the first strong character would give
    // the same results. This string is not from the section: HEBREW LETTER
    // ALEF, LEFT PARENTHESIS. In a left-to-right context the parenthesis
    // takes the direction of the paragraph and the string is displayed as
    // it is stored. In a right-to-left context, which is also what the
    // first strong character gives, the two change places and the
    // parenthesis is mirrored.
    let definition_strings = [("\u{5D0}(", "\u{5D0}(", ")\u{5D0}")];
    for (input, left_to_right, right_to_left) in definition_strings {
        assert_eq!(skeleton(dataset, input), left_to_right, "[{}]", hex(input));
        for (direction, expected) in [
            (Direction::LeftToRight, left_to_right),
            (Direction::RightToLeft, right_to_left),
            (Direction::FirstStrong, right_to_left),
        ] {
            assert_eq!(
                bidi_skeleton(dataset, direction, input),
                expected,
                "{direction:?} [{}]",
                hex(input)
            );
            assert_eq!(
                bidi_skeleton_full_path(dataset, direction, input),
                expected,
                "{direction:?} [{}], reordering always run",
                hex(input)
            );
        }
        assert_ne!(left_to_right, right_to_left);
    }

    // The four pairs of confusable strings: X and Y are confusable if and
    // only if skeleton(X) = skeleton(Y).
    let pairs = [
        // LATIN SMALL LETTER LJ, then "eto"; the single-script example.
        ("\u{1C9}eto", "ljeto"),
        // With CYRILLIC SMALL LETTER A twice; the mixed-script example.
        ("paypal", "p\u{430}yp\u{430}l"),
        // In Cyrillic letters; the whole-script example.
        ("scope", "\u{455}\u{441}\u{43E}\u{440}\u{435}"),
        // In Cyrillic letters; the example of section 4.1.
        ("circle", "\u{441}\u{456}\u{433}\u{441}\u{4C0}\u{435}"),
    ];
    for (left, right) in pairs {
        assert_ne!(left, right);
        assert_eq!(
            skeleton(dataset, left),
            skeleton(dataset, right),
            "[{}] and [{}]",
            hex(left),
            hex(right)
        );
        assert_eq!(
            internal_skeleton(dataset, left),
            internal_skeleton(dataset, right)
        );
    }

    // The two data lines the section quotes: CYRILLIC SMALL LETTER ES and
    // COPTIC SMALL LETTER SIMA, both with the target LATIN SMALL LETTER C.
    let data_lines = [('\u{441}', "c"), ('\u{2CA5}', "c")];
    for (source, target) in data_lines {
        assert!(
            mappings
                .iter()
                .any(|mapping| mapping.source == source && mapping.target == target),
            "confusables.txt has no line for U+{:04X}",
            source as u32
        );
        assert_eq!(dataset.prototype(source), Some(target));
        assert_eq!(skeleton(dataset, &source.to_string()), target);
    }

    // 4. ICU's vectors for the bidirectional skeleton.
    let icu_vectors = [
        (S1, Direction::LeftToRight, "Al<\u{5E9}\u{307}"),
        (S2, Direction::LeftToRight, "Al<\u{5E9}\u{307}"),
        (S1, Direction::RightToLeft, "\u{5E9}\u{307}>Al"),
        (S2, Direction::RightToLeft, "l<\u{5E9}\u{307}A"),
    ];
    for (input, direction, expected) in icu_vectors {
        assert_eq!(
            bidi_skeleton(dataset, direction, input),
            expected,
            "{direction:?} [{}]",
            hex(input)
        );
        assert_eq!(
            bidi_skeleton_full_path(dataset, direction, input),
            expected,
            "{direction:?} [{}], reordering always run",
            hex(input)
        );
    }

    // 5. Where the internal skeleton is not idempotent.
    let changes_when_repeated = |character: char| {
        let once = internal_skeleton(dataset, character.encode_utf8(&mut [0; 4]));
        internal_skeleton(dataset, &once) != once
    };
    let expected: Vec<char> = NOT_IDEMPOTENT
        .iter()
        .map(|&code_point| char::from_u32(code_point).expect("a scalar value"))
        .collect();
    // Over every mapped code point.
    let among_mapped: Vec<char> = sources
        .iter()
        .copied()
        .filter(|&source| changes_when_repeated(source))
        .collect();
    assert_eq!(
        among_mapped, expected,
        "mapped code points whose internal skeleton is not idempotent"
    );
    // Over every scalar value: the same 13, so no unmapped code point is
    // affected either.
    let mut scalar_values = 0;
    let mut among_all = Vec::new();
    for character in '\0'..=char::MAX {
        scalar_values += 1;
        if changes_when_repeated(character) {
            among_all.push(character);
        }
    }
    assert_eq!(scalar_values, 0x110000 - 0x800, "scalar values");
    assert_eq!(
        among_all, expected,
        "scalar values whose internal skeleton is not idempotent"
    );

    record(
        "uts39_skeleton",
        &[
            ("unicode_version", &dataset.unicode_version()),
            ("mappings", &mappings.len()),
            ("skipped_source_not_nfd", &skipped_not_nfd),
            (
                "skipped_source_default_ignorable",
                &skipped_default_ignorable,
            ),
            ("checked", &checked),
            ("failures", &failures.len()),
            ("skipped_mappings_that_would_fail", &skipped_that_would_fail),
            (
                "plain_skeleton_differences",
                &plain_skeleton_differences.len(),
            ),
            ("sources_that_are_reordered", &sources_reordered),
            ("prototype_examples", &prototype_examples),
            ("worked_example_sequences", &worked_example_sequences),
            (
                "left_to_right_definition_strings",
                &definition_strings.len(),
            ),
            ("confusable_pairs", &pairs.len()),
            ("data_lines", &data_lines.len()),
            ("icu_bidi_vectors", &icu_vectors.len()),
            ("non_idempotent_code_points", &among_all.len()),
            ("scalar_values_checked_for_idempotence", &scalar_values),
        ],
    );
}
