// SPDX-License-Identifier: AGPL-3.0-only

//! Shared helpers for the conformance suites.
//!
//! The suites live in `tests/`. Each one reads pinned source files from
//! `data/sources/` at the workspace root and is a hard pass/fail assertion
//! with exact counts. `docs/conformance.md` defines every suite.
//!
//! [`idna_test_v2`] reads the UTS #46 test file and [`idna_mapping_table`]
//! reads the markers that define which of its tests a strict IDNA2008
//! implementation skips. More than one suite uses each. [`record`] is how
//! every suite reports its counts.

use std::fmt::{Display, Write as _};
use std::path::PathBuf;

pub mod idna_mapping_table;
pub mod idna_test_v2;

/// The `data/sources` directory at the workspace root.
pub fn sources_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../data/sources")
}

/// Reads a pinned source file as UTF-8 text.
///
/// `rel` is relative to `data/sources`, for example
/// `unicode/17.0.0/idna/IdnaTestV2.txt`.
pub fn read_source(rel: &str) -> String {
    let path = sources_dir().join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// The directory the suites write their results to: `target/conformance` at
/// the workspace root.
pub fn report_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/conformance")
}

/// Records the results of a suite.
///
/// A suite calls this once, as its last step, after every assertion has
/// passed. It prints one line,
///
/// ```text
/// CONFORMANCE <suite> key=value key=value …
/// ```
///
/// and writes the same pairs to `<suite>.tsv` in [`report_dir`], one
/// `key<TAB>value` line per pair in the order given, so that a report can be
/// put together from the files afterwards. A file from an earlier run is
/// replaced.
///
/// The suite name becomes a file name: it may contain only ASCII letters,
/// digits, `_` and `-`. Keys and values must not be empty and must not
/// contain white space; keys must not contain `=`.
///
/// # Panics
///
/// Panics if a name, key or value breaks those rules, or if the file cannot
/// be written.
pub fn record(suite: &str, values: &[(&str, &dyn Display)]) {
    let (line, tsv) = render_record(suite, values);
    println!("{line}");
    let dir = report_dir();
    std::fs::create_dir_all(&dir)
        .unwrap_or_else(|e| panic!("cannot create {}: {e}", dir.display()));
    let path = dir.join(format!("{suite}.tsv"));
    std::fs::write(&path, tsv).unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
}

/// The printed line and the file contents for [`record`].
fn render_record(suite: &str, values: &[(&str, &dyn Display)]) -> (String, String) {
    let is_file_stem = !suite.is_empty()
        && suite
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    assert!(is_file_stem, "bad suite name {suite:?}");
    let mut line = format!("CONFORMANCE {suite}");
    let mut tsv = String::new();
    for (key, value) in values {
        let value = value.to_string();
        assert!(
            is_word(key) && !key.contains('='),
            "{suite}: bad key {key:?}"
        );
        assert!(is_word(&value), "{suite}: bad value for {key}: {value:?}");
        write!(line, " {key}={value}").expect("writing to a String cannot fail");
        writeln!(tsv, "{key}\t{value}").expect("writing to a String cannot fail");
    }
    (line, tsv)
}

/// Whether `text` is one or more characters with no white space or control
/// characters.
fn is_word(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(|c| c.is_whitespace() || c.is_control())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_is_one_line_and_one_tsv_row_per_pair() {
        let (line, tsv) = render_record(
            "example_suite",
            &[("lines", &6391), ("failures", &0), ("unicode", &"17.0.0")],
        );
        assert_eq!(
            line,
            "CONFORMANCE example_suite lines=6391 failures=0 unicode=17.0.0"
        );
        assert_eq!(tsv, "lines\t6391\nfailures\t0\nunicode\t17.0.0\n");
    }

    #[test]
    fn a_record_without_pairs_is_just_the_suite() {
        let (line, tsv) = render_record("empty", &[]);
        assert_eq!(line, "CONFORMANCE empty");
        assert_eq!(tsv, "");
    }

    #[test]
    #[should_panic(expected = "bad value")]
    fn a_value_with_a_space_is_refused() {
        render_record("suite", &[("key", &"two words")]);
    }

    #[test]
    #[should_panic(expected = "bad key")]
    fn a_key_with_an_equals_sign_is_refused() {
        render_record("suite", &[("a=b", &1)]);
    }

    #[test]
    #[should_panic(expected = "bad suite name")]
    fn an_empty_suite_name_is_refused() {
        render_record("", &[]);
    }

    #[test]
    #[should_panic(expected = "bad suite name")]
    fn a_suite_name_that_is_a_path_is_refused() {
        render_record("../elsewhere", &[]);
    }

    /// The two readers together give the subset the header of
    /// `IdnaTestV2.txt` prescribes for an IDNA2008 implementation: skip a
    /// test whose toUnicode value has a character marked NV8 or XV8. The
    /// numbers were first counted by a separate script that shares no code
    /// with the readers.
    #[test]
    fn the_readers_together_give_the_prescribed_subset() {
        let tests = idna_test_v2::read_pinned();
        let markers = idna_mapping_table::Idna2008Markers::read_pinned();
        let (skipped, kept): (Vec<_>, Vec<_>) = tests.iter().partition(|test| {
            test.to_unicode
                .code_points()
                .iter()
                .any(|&code_point| markers.is_marked(code_point))
        });
        assert_eq!(skipped.len(), 3025);
        assert_eq!(kept.len(), 3366);
        let kept_errors = kept
            .iter()
            .filter(|test| test.to_ascii_n_expects_error())
            .count();
        assert_eq!(kept_errors, 2977);
        assert_eq!(kept.len() - kept_errors, 389);
        // The two ill-formed sources have no marked character, so they stay
        // in the subset.
        assert!(kept.iter().any(|test| test.line == 548));
        assert!(kept.iter().any(|test| test.line == 549));
    }
}
