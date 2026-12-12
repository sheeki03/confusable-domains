// SPDX-License-Identifier: AGPL-3.0-only

//! UTS #46 non-transitional processing against `IdnaTestV2.txt` 17.0.0.
//!
//! Every one of the 6,391 tests in the file is run, none is skipped. For
//! each, the source goes through ToUnicode and through ToASCII, and each
//! result is compared with the file as its header prescribes:
//!
//! - the operation must report an error if and only if the file lists
//!   status codes;
//! - successful results must equal the expected value exactly;
//! - even on error, the ToUnicode string must match column 2, allowing
//!   U+FFFD in the actual string as the header prescribes.
//!
//! The header says an implementation need only record that there is an
//! error, not which, so status codes are not compared one by one.
//!
//! The source is passed as bytes. Two sources (lines 548 and 549) hold an
//! unpaired surrogate and so are not UTF-8; they are passed as the
//! ill-formed bytes they stand for and must be rejected. Every other source
//! is also passed as a `str` and must give the same result both ways.
//!
//! Hard assertions, all with exact counts:
//!
//! 1. The file has 6,391 tests. ToUnicode expects 5,730 errors and 661
//!    successes. ToASCII expects 5,842 errors and 549 successes.
//! 2. No test fails, in either column.
//! 3. The kind of error agrees with the status codes. ToUnicode gives
//!    `EmptyLabel` on exactly the tests whose only status code is `X4_2`
//!    and ToASCII gives `DnsLength` on exactly the tests whose only status
//!    codes are `A4_1` and `A4_2`; every other expected error is
//!    `Processing`, or `IllFormedUtf8` for the two ill-formed sources.
//! 4. What the library adds to the `idna` crate is measured. Called
//!    directly with the same settings, the crate's ToUnicode misses the
//!    expected error on exactly 50 tests, the ones whose only status code is
//!    `X4_2`. On 127 error rows the crate's ToUnicode string does not
//!    match column 2. The library corrects both differences and otherwise
//!    agrees, including ToASCII with the crate's DNS length check on.

use conformance::idna_test_v2::{self, IdnaTest, IDNA_TEST_V2};
use conformance::{read_source, record};
use confusable_domains::uts46::{self, Uts46Error};
use idna::uts46::{AsciiDenyList, DnsLength, Hyphens, Uts46};

/// Whether every code in `status` is one of `allowed`, and there is at least
/// one.
fn only(status: &[String], allowed: &[&str]) -> bool {
    !status.is_empty() && status.iter().all(|code| allowed.contains(&code.as_str()))
}

/// The error kind the status codes of ToUnicode call for.
fn expected_to_unicode_error(test: &IdnaTest) -> Option<Uts46Error> {
    if !test.to_unicode_expects_error() {
        None
    } else if let Err(error) = std::str::from_utf8(&test.source.to_bytes()) {
        Some(Uts46Error::IllFormedUtf8 {
            valid_up_to: error.valid_up_to(),
        })
    } else if only(&test.to_unicode_status, &["X4_2"]) {
        Some(Uts46Error::EmptyLabel)
    } else {
        Some(Uts46Error::Processing)
    }
}

/// The error kind the status codes of ToASCII call for.
fn expected_to_ascii_error(test: &IdnaTest) -> Option<Uts46Error> {
    if !test.to_ascii_n_expects_error() {
        None
    } else if let Err(error) = std::str::from_utf8(&test.source.to_bytes()) {
        Some(Uts46Error::IllFormedUtf8 {
            valid_up_to: error.valid_up_to(),
        })
    } else if only(&test.to_ascii_n_status, &["A4_1", "A4_2"]) {
        Some(Uts46Error::DnsLength)
    } else {
        Some(Uts46Error::Processing)
    }
}

#[derive(Default)]
struct Tally {
    processing: usize,
    empty_label: usize,
    dns_length: usize,
    ill_formed: usize,
}

impl Tally {
    fn add(&mut self, error: Uts46Error) {
        match error {
            Uts46Error::Processing => self.processing += 1,
            Uts46Error::EmptyLabel => self.empty_label += 1,
            Uts46Error::DnsLength => self.dns_length += 1,
            Uts46Error::IllFormedUtf8 { .. } => self.ill_formed += 1,
            other => panic!("an error kind this suite does not know: {other:?}"),
        }
    }
}

#[test]
fn uts46_idna_test_v2() {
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

    // 1. The size of the file.
    assert_eq!(tests.len(), 6391, "tests in IdnaTestV2.txt");
    let to_unicode_expect_error = tests
        .iter()
        .filter(|t| t.to_unicode_expects_error())
        .count();
    let to_unicode_expect_success = tests.len() - to_unicode_expect_error;
    let to_ascii_expect_error = tests
        .iter()
        .filter(|t| t.to_ascii_n_expects_error())
        .count();
    let to_ascii_expect_value = tests.len() - to_ascii_expect_error;
    assert_eq!(to_unicode_expect_error, 5730);
    assert_eq!(to_unicode_expect_success, 661);
    assert_eq!(to_ascii_expect_error, 5842);
    assert_eq!(to_ascii_expect_value, 549);

    let reference = Uts46::new();

    let mut to_unicode_failures = Vec::new();
    let mut to_ascii_failures = Vec::new();
    let mut kind_mismatches = Vec::new();
    let mut entry_point_mismatches = Vec::new();
    let mut to_unicode_errors = Tally::default();
    let mut to_ascii_errors = Tally::default();
    let mut to_unicode_values_matched = 0;
    let mut to_unicode_error_values_matched = 0;
    let mut to_ascii_values_matched = 0;
    let mut ill_formed_lines = Vec::new();
    let mut ill_formed_not_rejected = Vec::new();
    let mut checked_as_str = 0;
    // Against the idna crate called directly.
    let mut crate_alone_misses = Vec::new();
    let mut crate_value_misses = Vec::new();
    let mut differences_from_crate = Vec::new();

    for test in &tests {
        let line = test.line;
        let source = test.source.to_bytes();
        let (unicode, unicode_result) = uts46::to_unicode_bytes(&source);
        let ascii_result = uts46::to_ascii_bytes(&source);

        // 2. Check both columns even if one is wrong. Count a failing row once.
        let value_matches = test.matches_to_unicode(&unicode);
        let status_matches = unicode_result.is_err() == test.to_unicode_expects_error();
        if value_matches {
            to_unicode_values_matched += 1;
            if test.to_unicode_expects_error() {
                to_unicode_error_values_matched += 1;
            }
        }
        if let Err(error) = unicode_result {
            to_unicode_errors.add(error);
        }
        if !value_matches || !status_matches {
            to_unicode_failures.push(format!(
                "line {line}: expected {:?} with {:?}, got {unicode:?} with {unicode_result:?}",
                test.to_unicode, test.to_unicode_status
            ));
        }

        // 2. ToASCII against the file.
        match (test.to_ascii_n_expects_error(), &ascii_result) {
            (true, Err(error)) => to_ascii_errors.add(*error),
            (true, Ok(ascii)) => to_ascii_failures.push(format!(
                "line {line}: expected {:?}, got {ascii:?}",
                test.to_ascii_n_status
            )),
            (false, Ok(ascii)) if test.to_ascii_n.to_text().as_deref() == Some(ascii.as_str()) => {
                to_ascii_values_matched += 1;
            }
            (false, result) => to_ascii_failures.push(format!(
                "line {line}: expected {:?}, got {result:?}",
                test.to_ascii_n
            )),
        }

        // 3. The kind of error against the status codes.
        if unicode_result.err() != expected_to_unicode_error(test) {
            kind_mismatches.push(format!(
                "line {line}: ToUnicode gave {unicode_result:?} for {:?}",
                test.to_unicode_status
            ));
        }
        if ascii_result.clone().err() != expected_to_ascii_error(test) {
            kind_mismatches.push(format!(
                "line {line}: ToASCII gave {ascii_result:?} for {:?}",
                test.to_ascii_n_status
            ));
        }

        // The `str` entry points give what the byte ones give. A source
        // that is not UTF-8 has only the byte ones, and they reject it.
        match std::str::from_utf8(&source) {
            Ok(source_text) => {
                checked_as_str += 1;
                if uts46::to_unicode(source_text) != (unicode.clone(), unicode_result)
                    || uts46::to_ascii(source_text) != ascii_result
                {
                    entry_point_mismatches.push(line);
                }
            }
            Err(error) => {
                ill_formed_lines.push(line);
                let ill_formed = Err(Uts46Error::IllFormedUtf8 {
                    valid_up_to: error.valid_up_to(),
                });
                if unicode_result != ill_formed || ascii_result.clone().map(drop) != ill_formed {
                    ill_formed_not_rejected.push(line);
                }
            }
        }

        // 4. The idna crate called directly with the same settings.
        let (crate_unicode, crate_unicode_result) =
            reference.to_unicode(&source, AsciiDenyList::STD3, Hyphens::Check);
        let crate_ascii = reference.to_ascii(
            &source,
            AsciiDenyList::STD3,
            Hyphens::Check,
            DnsLength::Verify,
        );
        if test.to_unicode_expects_error() && crate_unicode_result.is_ok() {
            crate_alone_misses.push(line);
            // The one error the crate may miss is the empty label, and the
            // library has to report exactly that.
            if !only(&test.to_unicode_status, &["X4_2"])
                || unicode_result != Err(Uts46Error::EmptyLabel)
            {
                differences_from_crate.push(format!(
                    "line {line}: the idna crate misses {:?}, the library gave {unicode_result:?}",
                    test.to_unicode_status
                ));
            }
        } else if crate_unicode_result.is_ok() != unicode_result.is_ok() {
            differences_from_crate.push(format!("line {line}: ToUnicode error"));
        }
        if !test.matches_to_unicode(&crate_unicode) {
            crate_value_misses.push(line);
            if !test.to_unicode_expects_error() || !value_matches {
                differences_from_crate.push(format!("line {line}: uncorrected ToUnicode string"));
            }
        } else if crate_unicode != unicode {
            differences_from_crate.push(format!("line {line}: ToUnicode string"));
        }
        if crate_ascii.ok().as_deref() != ascii_result.as_deref().ok() {
            differences_from_crate.push(format!("line {line}: ToASCII"));
        }
    }

    // 2. No failures.
    assert!(
        to_unicode_failures.is_empty(),
        "{} ToUnicode failures: {to_unicode_failures:#?}",
        to_unicode_failures.len()
    );
    assert!(
        to_ascii_failures.is_empty(),
        "{} ToASCII failures: {to_ascii_failures:#?}",
        to_ascii_failures.len()
    );
    assert_eq!(to_unicode_values_matched, 6391);
    assert_eq!(to_unicode_error_values_matched, 5730);
    assert_eq!(to_ascii_values_matched, 549);

    // The two ill-formed sources, and the `str` entry points on the rest.
    assert_eq!(ill_formed_lines, [548, 549]);
    assert!(
        ill_formed_not_rejected.is_empty(),
        "ill-formed sources not rejected as ill-formed: lines {ill_formed_not_rejected:?}"
    );
    assert_eq!(checked_as_str, 6389);
    assert!(
        entry_point_mismatches.is_empty(),
        "the str and byte entry points differ on lines {entry_point_mismatches:?}"
    );

    // 3. The kind of every error. The expected numbers are the numbers of
    // tests with each kind of status code, counted from the file by a
    // separate script.
    assert!(kind_mismatches.is_empty(), "{kind_mismatches:#?}");
    assert_eq!(to_unicode_errors.processing, 5678);
    assert_eq!(to_unicode_errors.empty_label, 50);
    assert_eq!(to_unicode_errors.ill_formed, 2);
    assert_eq!(to_unicode_errors.dns_length, 0);
    assert_eq!(to_ascii_errors.processing, 5678);
    assert_eq!(to_ascii_errors.dns_length, 162);
    assert_eq!(to_ascii_errors.ill_formed, 2);
    assert_eq!(to_ascii_errors.empty_label, 0);

    // 4. What the wrapper adds to the idna crate.
    assert_eq!(
        crate_alone_misses.len(),
        50,
        "ToUnicode tests the idna crate alone misses: {crate_alone_misses:?}"
    );
    assert_eq!(
        crate_value_misses.len(),
        127,
        "ToUnicode strings the idna crate alone misses: {crate_value_misses:?}"
    );
    assert!(
        differences_from_crate.is_empty(),
        "{differences_from_crate:#?}"
    );

    record(
        "uts46_idna_test_v2",
        &[
            ("unicode_version", &"17.0.0"),
            ("lines", &tests.len()),
            ("to_unicode_expect_error", &to_unicode_expect_error),
            ("to_unicode_expect_success", &to_unicode_expect_success),
            ("to_unicode_values_matched", &to_unicode_values_matched),
            (
                "to_unicode_error_values_matched",
                &to_unicode_error_values_matched,
            ),
            ("to_unicode_failures", &to_unicode_failures.len()),
            ("to_ascii_expect_error", &to_ascii_expect_error),
            ("to_ascii_expect_value", &to_ascii_expect_value),
            ("to_ascii_failures", &to_ascii_failures.len()),
            ("ill_formed_sources_rejected", &ill_formed_lines.len()),
            ("sources_also_run_as_str", &checked_as_str),
            ("entry_point_mismatches", &entry_point_mismatches.len()),
            ("error_kind_mismatches", &kind_mismatches.len()),
            (
                "to_unicode_processing_errors",
                &to_unicode_errors.processing,
            ),
            (
                "to_unicode_empty_label_errors",
                &to_unicode_errors.empty_label,
            ),
            ("to_ascii_processing_errors", &to_ascii_errors.processing),
            ("to_ascii_dns_length_errors", &to_ascii_errors.dns_length),
            (
                "idna_crate_alone_to_unicode_misses",
                &crate_alone_misses.len(),
            ),
            (
                "idna_crate_alone_to_unicode_value_misses",
                &crate_value_misses.len(),
            ),
            (
                "other_differences_from_idna_crate",
                &differences_from_crate.len(),
            ),
        ],
    );
}
