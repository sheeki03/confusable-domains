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
//! every suite reports its counts, and it holds `docs/conformance.md` to
//! them.

use std::fmt::{Display, Write as _};
use std::path::PathBuf;

pub mod idna_mapping_table;
pub mod idna_test_v2;

/// `docs/verify.md`, so that the Rust example in it is compiled and run with
/// this crate's documentation tests. It exists only while those are built.
#[cfg(doctest)]
#[doc = include_str!("../../docs/verify.md")]
pub struct VerifyDocument;

/// The `README.md` at the root of the repository, for the same reason. The
/// library compiles the example of its own `README.md` itself.
#[cfg(doctest)]
#[doc = include_str!("../../README.md")]
pub struct RepositoryReadme;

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

/// The document that defines every suite: `docs/conformance.md` at the
/// workspace root.
pub fn document_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs/conformance.md")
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
/// # The document
///
/// `docs/conformance.md` shows, for every suite, the pairs the suite
/// records: a code block whose first line is `CONFORMANCE <suite>` and whose
/// other lines are `key=value`, one pair per line. Before anything is
/// written, the pairs given here are compared with that block, and they must
/// be the same pairs in the same order. A suite whose counts are not the
/// ones the document states fails here, so the document and the suites
/// cannot drift apart.
///
/// # Panics
///
/// Panics if a name, key or value breaks those rules, if the document does
/// not show exactly these pairs for the suite, or if the file cannot be
/// written.
pub fn record(suite: &str, values: &[(&str, &dyn Display)]) {
    let (line, tsv) = render_record(suite, values);
    println!("{line}");

    let path = document_path();
    let document = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    match documented_record(&document, suite) {
        Some(documented) => assert!(
            documented == tsv,
            "{suite}: docs/conformance.md does not show what the suite records.\n\
             Recorded:\n{tsv}\nDocumented:\n{documented}"
        ),
        None => panic!(
            "{suite}: docs/conformance.md has no block that starts with \
             `CONFORMANCE {suite}`, or the block is not `key=value` lines up to \
             the end of a code block"
        ),
    }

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

/// What `document` shows for `suite`, in the form of the file [`record`]
/// writes: one `key<TAB>value` line per pair.
///
/// The block starts at a line that is exactly `CONFORMANCE <suite>` and ends
/// at the next line that starts or ends a code block. Every line between
/// the two must be `key=value`. `None` if there is no such block or it has
/// another shape.
fn documented_record(document: &str, suite: &str) -> Option<String> {
    let first_line = format!("CONFORMANCE {suite}");
    let mut lines = document.lines();
    lines.by_ref().find(|line| *line == first_line)?;
    let mut tsv = String::new();
    for line in lines {
        if line.starts_with("```") {
            return Some(tsv);
        }
        let (key, value) = line.split_once('=')?;
        writeln!(tsv, "{key}\t{value}").expect("writing to a String cannot fail");
    }
    None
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

    const DOCUMENT: &str = "\
# A document

```text
CONFORMANCE <suite> key=value key=value
```

```text
CONFORMANCE first_suite
lines=6391
failures=0
```

Text between the blocks.

```text
CONFORMANCE second_suite
unicode=17.0.0
digest=a=b
```

```text
CONFORMANCE empty_suite
```

```text
CONFORMANCE broken_suite
lines=1
not a pair
```

```text
CONFORMANCE open_suite
lines=1
";

    #[test]
    fn the_documented_record_of_a_suite_is_its_block() {
        assert_eq!(
            documented_record(DOCUMENT, "first_suite").as_deref(),
            Some("lines\t6391\nfailures\t0\n")
        );
        // Only the first `=` separates the key from the value.
        assert_eq!(
            documented_record(DOCUMENT, "second_suite").as_deref(),
            Some("unicode\t17.0.0\ndigest\ta=b\n")
        );
        assert_eq!(
            documented_record(DOCUMENT, "empty_suite").as_deref(),
            Some("")
        );
    }

    #[test]
    fn a_missing_or_misshapen_block_is_not_a_record() {
        // No block of that name; a name that is only the start of one.
        assert_eq!(documented_record(DOCUMENT, "third_suite"), None);
        assert_eq!(documented_record(DOCUMENT, "first"), None);
        assert_eq!(documented_record(DOCUMENT, "<suite>"), None);
        // A line that is not a pair, and a block that is never closed.
        assert_eq!(documented_record(DOCUMENT, "broken_suite"), None);
        assert_eq!(documented_record(DOCUMENT, "open_suite"), None);
        assert_eq!(documented_record("", "first_suite"), None);
    }

    #[test]
    fn a_documented_record_is_what_a_suite_with_those_pairs_writes() {
        let (_, tsv) = render_record("first_suite", &[("lines", &6391), ("failures", &0)]);
        assert_eq!(documented_record(DOCUMENT, "first_suite"), Some(tsv));
    }

    #[test]
    fn the_document_names_only_suites_that_exist() {
        // Every block in docs/conformance.md belongs to a test file of the
        // same name, so the document cannot describe a suite that is gone.
        let path = document_path();
        let document = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        let tests_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
        let mut documented = Vec::new();
        for line in document.lines() {
            let Some(suite) = line.strip_prefix("CONFORMANCE ") else {
                continue;
            };
            if suite.contains(' ') {
                // The line that shows the format.
                continue;
            }
            assert!(
                tests_dir.join(format!("{suite}.rs")).is_file(),
                "docs/conformance.md has a block for {suite}, and conformance/tests/{suite}.rs \
                 does not exist"
            );
            assert!(documented_record(&document, suite).is_some(), "{suite}");
            documented.push(suite);
        }
        // And the other way round: every test file has a block.
        let mut suites: Vec<String> = std::fs::read_dir(&tests_dir)
            .expect("the tests directory can be listed")
            .map(|entry| entry.expect("a directory entry").file_name())
            .filter_map(|name| {
                name.to_str()
                    .and_then(|n| n.strip_suffix(".rs"))
                    .map(str::to_string)
            })
            .collect();
        suites.sort();
        documented.sort_unstable();
        assert_eq!(
            documented, suites,
            "the blocks of docs/conformance.md (left) are not the files of conformance/tests \
             (right): every test file there is a suite, and every suite has a block"
        );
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
