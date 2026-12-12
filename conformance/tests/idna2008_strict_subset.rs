// SPDX-License-Identifier: AGPL-3.0-only

//! Strict IDNA2008 validation against `IdnaTestV2.txt` 17.0.0, on the subset
//! of that file that its own header prescribes for an IDNA2008
//! implementation.
//!
//! `IdnaTestV2.txt` is the conformance test of UTS #46, which is more
//! lenient than IDNA2008: it maps characters, and it accepts characters
//! that IDNA2008 excludes. The header of the file says how a stricter
//! implementation is to use it:
//!
//! > an implementation conformant to IDNA2008 would skip any line in this
//! > test file that contained a character in the toUnicode field that has
//! > the IDNA2008 Status value NV8 or XV8 in IdnaMappingTable.txt.
//!
//! UTS #46 section 8.2 adds that such an implementation "would disallow the
//! input for lines marked with NV8".
//!
//! # The profile under test
//!
//! `confusable_domains::idna2008`: the rules of RFC 5891 section 4.2, the
//! categories of RFC 5892 with the CONTEXTJ and CONTEXTO rules, the Bidi
//! rule of RFC 5893 across the whole name, the DNS length limits, no empty
//! label and no root label, and no mapping.
//!
//! # The procedure
//!
//! 1. Every one of the 6,391 tests is read. A test is **skipped** if its
//!    toUnicode value has a character marked NV8 or XV8, and **kept**
//!    otherwise.
//! 2. A kept test is judged by its toAsciiN status, the column for ToASCII
//!    with every check of UTS #46 switched on.
//!    - Where that status lists an error, the **source** is validated and
//!      must be rejected. Nothing is mapped here, so the source is the only
//!      string the test gives that the error belongs to. Two sources hold an
//!      unpaired surrogate and are passed as the ill-formed bytes they stand
//!      for.
//!    - Where it lists none, the **toUnicode value** is validated: the
//!      source may need the mapping that UTS #46 applies and this module
//!      does not, and the toUnicode value is the source after that mapping.
//!      It must be accepted, its Unicode form must be itself, and its ASCII
//!      form must equal the toAsciiN value. Then the **toAsciiN value** is
//!      validated: it must be accepted, its ASCII form must be itself, and
//!      its Unicode form must equal the toUnicode value. So each form
//!      converts to the other.
//! 3. For a skipped test, the source and the toUnicode value are validated,
//!    and both must be rejected.
//!
//! # Hard assertions, all with exact counts
//!
//! - 6,391 tests; 3,025 skipped; 3,366 kept.
//! - Of the kept tests, 2,977 expect an error and all 2,977 sources are
//!   rejected; 389 expect a value and all 389 are accepted in both forms
//!   with matching A-labels.
//! - 0 differences.
//! - All 3,025 skipped tests are rejected, by their source and by their
//!   toUnicode value.
//! - None of the 9,733 marked code points has a category that a label may
//!   contain, which is why a skipped test cannot be accepted.
//! - Of the 389 sources that expect a value, 203 are valid as they are
//!   written and 186 are rejected because they need mapping. This is what
//!   "no mapping" amounts to on this file.
//!
//! The counts of the last two items were first made by a separate validator
//! written in another language, as were the counts of the subset.
//!
//! The report also says which rule rejects each of the 2,977 sources: the
//! first one it breaks, in the order the validator applies them. Those
//! numbers are recorded and not asserted. They show how thinly this file
//! exercises some rules, the CONTEXTO rules above all, which the header of
//! the file says it does not test. The unit tests of the library carry
//! those rules.

use std::collections::BTreeMap;

use conformance::idna_mapping_table::{Idna2008Marker, Idna2008Markers};
use conformance::idna_test_v2::{self, IdnaTest, TestString, IDNA_TEST_V2};
use conformance::{read_source, record};
use confusable_domains::dataset::{Dataset, Idna2008Category};
use confusable_domains::idna2008::{self, Idna2008Error, ValidName};

/// Validates a string of the test file. A string with an unpaired surrogate
/// has no `str` form and goes in as bytes; every other string goes in both
/// ways, and the two entry points must agree on it.
fn validate(value: &TestString, entry_point_mismatches: &mut Vec<String>) -> Outcome {
    let bytes = value.to_bytes();
    let from_bytes = idna2008::validate_bytes(&bytes);
    if let Ok(text) = std::str::from_utf8(&bytes) {
        if idna2008::validate(text) != from_bytes {
            entry_point_mismatches.push(format!("{value:?}"));
        }
    }
    from_bytes
}

type Outcome = Result<ValidName, Idna2008Error>;

/// The name of the rule an error stands for, for the report.
fn rule(error: &Idna2008Error) -> &'static str {
    use Idna2008Error::*;
    match error {
        IllFormedUtf8 { .. } => "ill_formed_utf8",
        EmptyName => "empty_name",
        EmptyLabel { .. } => "empty_label",
        RootLabel => "root_label",
        InvalidPunycode { .. } => "invalid_punycode",
        ALabelAsciiOnly { .. } => "a_label_ascii_only",
        NotNfc { .. } => "not_nfc",
        Disallowed { .. } => "disallowed",
        Unassigned { .. } => "unassigned",
        HyphensInThirdAndFourth { .. } => "hyphens_in_third_and_fourth",
        LeadingHyphen { .. } => "leading_hyphen",
        TrailingHyphen { .. } => "trailing_hyphen",
        LeadingCombiningMark { .. } => "leading_combining_mark",
        NoContextRule { .. } => "no_context_rule",
        ZeroWidthNonJoiner { .. } | ZeroWidthJoiner { .. } => "contextj_rule",
        MiddleDot { .. }
        | GreekKeraia { .. }
        | HebrewGeresh { .. }
        | HebrewGershayim { .. }
        | KatakanaMiddleDot { .. }
        | ArabicIndicDigit { .. }
        | ExtendedArabicIndicDigit { .. } => "contexto_rule",
        LabelTooLong { .. } => "label_too_long",
        ALabelNotCanonical { .. } => "a_label_not_canonical",
        Bidi { .. } => "bidi_rule",
        NameTooLong => "name_too_long",
        other => panic!("an error this suite does not know: {other:?}"),
    }
}

/// Whether the toUnicode value of `test` has a character marked NV8 or XV8.
fn is_skipped(test: &IdnaTest, markers: &Idna2008Markers) -> bool {
    test.to_unicode
        .code_points()
        .iter()
        .any(|&code_point| markers.is_marked(code_point))
}

// On a positive row the two expected forms give every spelling allowed
// without mapping. A source may mix them label by label (e.g. ü.xn--tda),
// but even the separators must match: only U+002E separates strict labels.
fn source_is_canonical(test: &IdnaTest) -> bool {
    fn labels(value: &TestString) -> impl Iterator<Item = &[u32]> {
        value.code_points().split(|&cp| cp == u32::from('.'))
    }

    let mut unicode = labels(&test.to_unicode);
    let mut ascii = labels(&test.to_ascii_n);
    for label in labels(&test.source) {
        let (Some(u), Some(a)) = (unicode.next(), ascii.next()) else {
            return false;
        };
        if label != u && label != a {
            return false;
        }
    }
    unicode.next().is_none() && ascii.next().is_none()
}

#[test]
fn idna2008_strict_subset() {
    let text = read_source(IDNA_TEST_V2);
    assert!(text.starts_with("# IdnaTestV2.txt\n"), "not the test file");
    assert_eq!(
        text.lines()
            .filter(|line| line.starts_with("# Version: "))
            .collect::<Vec<_>>(),
        ["# Version: 17.0.0"],
        "the Unicode version of the test file"
    );
    let tests = idna_test_v2::parse(&text).expect("the test file follows its format");
    let markers = Idna2008Markers::read_pinned();
    let dataset = Dataset::embedded();
    assert_eq!(dataset.unicode_version(), "17.0.0");

    // What the markers mean for this validator: no marked code point has a
    // category that lets it into a label, so a string that holds one is
    // rejected for that code point if for nothing else.
    let mut marked = 0;
    let mut marked_by_category: BTreeMap<&str, usize> = BTreeMap::new();
    for code_point in 0..=0x10FFFF_u32 {
        if markers.is_marked(code_point) {
            marked += 1;
            *marked_by_category
                .entry(dataset.idna2008_category(code_point).name())
                .or_default() += 1;
        }
    }
    assert_eq!(marked, 9733, "code points marked NV8 or XV8");
    assert_eq!(
        markers.count(Idna2008Marker::Nv8) + markers.count(Idna2008Marker::Xv8),
        9733
    );
    let expected_categories: BTreeMap<&str, usize> = [(Idna2008Category::Disallowed.name(), 9733)]
        .into_iter()
        .collect();
    assert_eq!(
        marked_by_category, expected_categories,
        "the IDNA2008 categories of the marked code points"
    );

    // 1. The subset.
    assert_eq!(tests.len(), 6391, "tests in IdnaTestV2.txt");
    let (skipped, kept): (Vec<&IdnaTest>, Vec<&IdnaTest>) =
        tests.iter().partition(|test| is_skipped(test, &markers));
    assert_eq!(skipped.len(), 3025, "skipped tests");
    assert_eq!(kept.len(), 3366, "kept tests");
    let (expect_error, expect_valid): (Vec<&IdnaTest>, Vec<&IdnaTest>) = kept
        .iter()
        .partition(|test| test.to_ascii_n_expects_error());
    assert_eq!(expect_error.len(), 2977, "kept tests that expect an error");
    assert_eq!(expect_valid.len(), 389, "kept tests that expect a value");

    let mut differences: Vec<String> = Vec::new();
    let mut entry_point_mismatches: Vec<String> = Vec::new();

    // 2. Kept tests that expect an error: the source is rejected.
    let mut rejected = 0;
    let mut rejected_by_rule: BTreeMap<&str, usize> = BTreeMap::new();
    let mut ill_formed_lines = Vec::new();
    for test in &expect_error {
        match validate(&test.source, &mut entry_point_mismatches) {
            Err(error) => {
                rejected += 1;
                *rejected_by_rule.entry(rule(&error)).or_default() += 1;
                if matches!(error, Idna2008Error::IllFormedUtf8 { .. }) {
                    ill_formed_lines.push(test.line);
                }
            }
            Ok(name) => differences.push(format!(
                "line {}: expected {:?}, but the source {:?} was accepted as {:?}",
                test.line,
                test.to_ascii_n_status,
                test.source,
                name.ascii()
            )),
        }
    }

    // 2. Kept tests that expect a value: both forms are accepted, and each
    // converts to the other.
    let mut accepted = 0;
    let mut a_labels_match = 0;
    let mut sources_valid_as_written = 0;
    let mut sources_that_need_mapping = 0;
    for test in &expect_valid {
        let line = test.line;
        let (Some(unicode), Some(ascii)) = (test.to_unicode.to_text(), test.to_ascii_n.to_text())
        else {
            differences.push(format!("line {line}: an expected value is ill-formed"));
            continue;
        };
        let from_unicode = validate(&test.to_unicode, &mut entry_point_mismatches);
        let from_ascii = validate(&test.to_ascii_n, &mut entry_point_mismatches);
        match (&from_unicode, &from_ascii) {
            (Ok(from_unicode), Ok(from_ascii)) => {
                accepted += 1;
                let forms = (unicode.as_str(), ascii.as_str());
                if (from_unicode.unicode(), from_unicode.ascii()) == forms
                    && (from_ascii.unicode(), from_ascii.ascii()) == forms
                {
                    a_labels_match += 1;
                } else {
                    differences.push(format!(
                        "line {line}: expected {unicode:?} and {ascii:?}; \
                         the toUnicode value gave {from_unicode:?}, \
                         the toAsciiN value gave {from_ascii:?}"
                    ));
                }
            }
            _ => differences.push(format!(
                "line {line}: expected to be valid; the toUnicode value {:?} gave \
                 {from_unicode:?}, the toAsciiN value {:?} gave {from_ascii:?}",
                test.to_unicode, test.to_ascii_n
            )),
        }

        let canonical = source_is_canonical(test);
        match (
            canonical,
            validate(&test.source, &mut entry_point_mismatches),
        ) {
            (true, Ok(name)) => {
                sources_valid_as_written += 1;
                if (name.unicode(), name.ascii()) != (unicode.as_str(), ascii.as_str()) {
                    differences.push(format!(
                        "line {line}: the source {:?} is valid and gave {name:?}, \
                         expected {unicode:?} and {ascii:?}",
                        test.source
                    ));
                }
            }
            (false, Err(_)) => sources_that_need_mapping += 1,
            (true, Err(error)) => differences.push(format!(
                "line {line}: the source {:?} needs no mapping but was rejected: {error}",
                test.source
            )),
            (false, Ok(name)) => differences.push(format!(
                "line {line}: the source {:?} needs mapping but was accepted as {name:?}",
                test.source
            )),
        }
    }

    // 3. Skipped tests: the source and the toUnicode value are rejected.
    let mut skipped_rejected = 0;
    for test in &skipped {
        let source = validate(&test.source, &mut entry_point_mismatches);
        let to_unicode = validate(&test.to_unicode, &mut entry_point_mismatches);
        match (source, to_unicode) {
            (Err(_), Err(_)) => skipped_rejected += 1,
            (source, to_unicode) => differences.push(format!(
                "line {}: a skipped test was accepted; the source {:?} gave {source:?}, \
                 the toUnicode value {:?} gave {to_unicode:?}",
                test.line, test.source, test.to_unicode
            )),
        }
    }

    // The differences first: they say what is wrong, the counts only that
    // something is.
    assert!(
        differences.is_empty(),
        "{} differences: {differences:#?}",
        differences.len()
    );
    assert_eq!(rejected, 2977, "expect-error sources rejected");
    assert_eq!(accepted, 389, "expect-valid tests accepted in both forms");
    assert_eq!(
        a_labels_match, 389,
        "expect-valid tests with matching forms"
    );
    assert_eq!(skipped_rejected, 3025, "skipped tests rejected");

    // The two sources with an unpaired surrogate are kept tests that expect
    // an error, and they are rejected as ill-formed.
    assert_eq!(ill_formed_lines, [548, 549]);
    assert!(
        entry_point_mismatches.is_empty(),
        "validate and validate_bytes differ on {entry_point_mismatches:#?}"
    );

    // No mapping, measured.
    assert_eq!(sources_valid_as_written, 203);
    assert_eq!(sources_that_need_mapping, 186);

    // The first rule each of the 2,977 rejected sources breaks goes into the
    // report. No number is written here rule by rule: which of several
    // broken rules comes first is this validator's own order, and the test
    // file does not state it. `record` still holds each of them to the
    // block in docs/conformance.md, so a change of that order fails here.
    assert_eq!(rejected_by_rule.values().sum::<usize>(), 2977);

    let by_rule = |name: &str| rejected_by_rule.get(name).copied().unwrap_or(0);
    record(
        "idna2008_strict_subset",
        &[
            ("unicode_version", &"17.0.0"),
            ("lines", &tests.len()),
            ("skipped", &skipped.len()),
            ("kept", &kept.len()),
            ("kept_expect_error", &expect_error.len()),
            ("kept_expect_error_rejected", &rejected),
            ("kept_expect_valid", &expect_valid.len()),
            ("kept_expect_valid_accepted", &accepted),
            ("kept_expect_valid_a_labels_match", &a_labels_match),
            ("differences", &differences.len()),
            ("skipped_rejected", &skipped_rejected),
            ("marked_code_points", &marked),
            ("ill_formed_sources_rejected", &ill_formed_lines.len()),
            ("entry_point_mismatches", &entry_point_mismatches.len()),
            (
                "expect_valid_sources_valid_as_written",
                &sources_valid_as_written,
            ),
            (
                "expect_valid_sources_that_need_mapping",
                &sources_that_need_mapping,
            ),
            ("rejected_by_disallowed", &by_rule("disallowed")),
            ("rejected_by_unassigned", &by_rule("unassigned")),
            ("rejected_by_not_nfc", &by_rule("not_nfc")),
            (
                "rejected_by_leading_combining_mark",
                &by_rule("leading_combining_mark"),
            ),
            ("rejected_by_leading_hyphen", &by_rule("leading_hyphen")),
            ("rejected_by_trailing_hyphen", &by_rule("trailing_hyphen")),
            (
                "rejected_by_hyphens_in_third_and_fourth",
                &by_rule("hyphens_in_third_and_fourth"),
            ),
            ("rejected_by_contextj_rule", &by_rule("contextj_rule")),
            ("rejected_by_contexto_rule", &by_rule("contexto_rule")),
            ("rejected_by_bidi_rule", &by_rule("bidi_rule")),
            ("rejected_by_empty_name", &by_rule("empty_name")),
            ("rejected_by_empty_label", &by_rule("empty_label")),
            ("rejected_by_root_label", &by_rule("root_label")),
            ("rejected_by_label_too_long", &by_rule("label_too_long")),
            ("rejected_by_name_too_long", &by_rule("name_too_long")),
            ("rejected_by_invalid_punycode", &by_rule("invalid_punycode")),
            (
                "rejected_by_a_label_ascii_only",
                &by_rule("a_label_ascii_only"),
            ),
            (
                "rejected_by_a_label_not_canonical",
                &by_rule("a_label_not_canonical"),
            ),
            ("rejected_by_ill_formed_utf8", &by_rule("ill_formed_utf8")),
        ],
    );
}
