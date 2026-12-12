// SPDX-License-Identifier: AGPL-3.0-only

//! The conformance report.
//!
//! Every conformance suite ends by writing its counts to
//! `target/conformance/<suite>.tsv`, and it does so only after all of its
//! assertions have held. `report` puts those files together into one
//! document, `target/conformance/REPORT.md`, with the versions and the
//! digests that say which library and which data the counts belong to.
//!
//! No report is written, and the command fails with the reason, if
//!
//! - a suite has not recorded its counts;
//! - the directory holds the counts of a suite that is not listed here;
//! - a suite recorded another Unicode version, or the dataset suite another
//!   data file, than the one in the repository;
//! - a count that a suite's title states is not the count the suite
//!   recorded;
//! - the committed dataset is not what the pinned sources build.
//!
//! The report holds no date, no host name and no commit: the same state of
//! the repository gives the same bytes.

use std::fs;
use std::io;
use std::path::Path;

use crate::dataset;
use crate::sources::{sha256_hex, verify_sources};

/// The name of the report, inside the results directory.
pub const REPORT_FILE: &str = "REPORT.md";

/// Where the suites write their counts, relative to the workspace root.
pub const RESULTS_DIR: &str = "target/conformance";

/// The command that makes every suite record its counts.
const RUN_SUITES: &str = "cargo test -p conformance --locked";

/// A conformance suite the report expects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Suite {
    /// The name of the suite: its test file in `conformance/tests` without
    /// the extension, and the file it records its counts in.
    pub name: &'static str,
    /// What the suite asserts, in one line. The CI job that runs the suite
    /// has this name.
    pub title: &'static str,
    /// The counts the title states: the key the suite records each one
    /// under, and the count as the title writes it.
    pub stated: &'static [(&'static str, &'static str)],
}

/// Every suite, in the order of `docs/conformance.md`. A unit test holds
/// this list to the files of `conformance/tests` and to the document.
pub const SUITES: [Suite; 9] = [
    Suite {
        name: "uts46_idna_test_v2",
        title: "UTS #46 non-transitional: IdnaTestV2.txt (6,391 lines, 0 failures)",
        stated: &[
            ("lines", "6,391"),
            ("to_unicode_failures", "0"),
            ("to_ascii_failures", "0"),
        ],
    },
    Suite {
        name: "idna2008_strict_subset",
        title: "Strict IDNA2008: 3,025 skipped, 3,366 kept (2,977 rejected, 389 accepted), 0 differences",
        stated: &[
            ("skipped", "3,025"),
            ("kept", "3,366"),
            ("kept_expect_error_rejected", "2,977"),
            ("kept_expect_valid_accepted", "389"),
            ("differences", "0"),
        ],
    },
    Suite {
        name: "rfc5892_derived_property",
        title: "RFC 5892: 1,114,112 vs Idna2008.txt and derivation, assigned IANA subsets, 0 differences",
        stated: &[("code_points", "1,114,112"), ("differences", "0")],
    },
    Suite {
        name: "rfc3492_punycode_samples",
        title: "RFC 3492: 19 Punycode samples, 0 failures",
        stated: &[("samples", "19"), ("failures", "0")],
    },
    Suite {
        name: "uts39_skeleton",
        title: "UTS #39: 5,499/6,565 mappings, 0 failures, 13 non-idempotent internal skeletons",
        stated: &[
            ("checked", "5,499"),
            ("mappings", "6,565"),
            ("failures", "0"),
            ("non_idempotent_code_points", "13"),
        ],
    },
    Suite {
        name: "unicode_version_lock",
        title: "Unicode 17.0.0 version lock (ICU4X, dataset, unicode-bidi)",
        stated: &[("unicode_version", "17.0.0")],
    },
    Suite {
        name: "dataset_matches_sources",
        title: "Dataset: 6,565 mappings, 1,114,112 code points, fresh build",
        stated: &[
            ("confusables_mappings", "6,565"),
            ("code_points", "1,114,112"),
        ],
    },
    Suite {
        name: "legacy_baseline_table",
        title: "Legacy table: 89 baseline pairs vs dataset and UTS #46",
        stated: &[("pairs", "89")],
    },
    Suite {
        name: "crate_licence_files",
        title: "Licence files: 4 crate copies match root, 0 differences",
        stated: &[("files", "4"), ("differences", "0")],
    },
];

/// The pairs one suite recorded, in the order it recorded them.
pub type Recorded = Vec<(String, String)>;

/// What the report says about the repository, apart from the suites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    /// The version of the library crate, from its manifest.
    pub crate_version: String,
    /// The format version in the header of the committed data file.
    pub format_version: String,
    /// The dataset version in the header of the committed data file.
    pub dataset_version: String,
    /// The Unicode version in the header of the committed data file.
    pub unicode_version: String,
    /// The name of the committed data file.
    pub data_name: String,
    /// Its length in bytes.
    pub data_len: usize,
    /// Its SHA-256.
    pub data_sha256: String,
    /// The name of the committed manifest.
    pub manifest_name: String,
    /// Its SHA-256.
    pub manifest_sha256: String,
    /// The number of pinned source files, all of which match `SHA256SUMS`.
    pub pinned_sources: usize,
    /// The signature files next to the dataset, as name and SHA-256.
    pub signatures: Vec<(String, String)>,
}

/// Gathers the facts from the repository at `root`.
///
/// This checks the pinned sources against `SHA256SUMS`, builds the dataset
/// from them and fails unless the committed data file and manifest are that
/// build, byte for byte. The digests in the report are therefore digests of
/// files that have just been checked.
pub fn facts(root: &Path) -> Result<Facts, String> {
    let sources = root.join("data/sources");
    let pinned_sources = verify_sources(&sources)?;
    let built = dataset::build(&sources)?;
    let data_dir = root.join(dataset::COMMITTED_DIR);
    dataset::check(&built, &data_dir)?;
    let (format_version, dataset_version, unicode_version) = header_versions(&built.data)?;

    let mut signatures = Vec::new();
    for (name, _) in built.files() {
        let signature = format!("{name}.minisig");
        let path = data_dir.join(&signature);
        match fs::read(&path) {
            Ok(bytes) => signatures.push((signature, sha256_hex(&bytes))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        }
    }

    let manifest_path = root.join("crates/confusable-domains/Cargo.toml");
    let manifest = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("cannot read {}: {e}", manifest_path.display()))?;
    let crate_version = package_version(&manifest)
        .ok_or_else(|| format!("{}: no package version", manifest_path.display()))?;

    Ok(Facts {
        crate_version,
        format_version,
        dataset_version,
        unicode_version,
        data_name: built.data_name.clone(),
        data_len: built.data.len(),
        data_sha256: sha256_hex(&built.data),
        manifest_name: built.manifest_name.clone(),
        manifest_sha256: sha256_hex(&built.manifest),
        pinned_sources,
        signatures,
    })
}

/// The format, dataset and Unicode versions in the header of a data file:
/// its second, third and fourth lines.
pub fn header_versions(data: &[u8]) -> Result<(String, String, String), String> {
    let text = std::str::from_utf8(data).map_err(|_| "the data file is not UTF-8".to_string())?;
    let mut lines = text.lines().skip(1);
    let mut field = |prefix: &str| {
        lines
            .next()
            .and_then(|line| line.strip_prefix(prefix))
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .ok_or_else(|| format!("the data file has no `{}` line", prefix.trim_end()))
    };
    Ok((
        field("format-version ")?,
        field("dataset-version ")?,
        field("unicode-version ")?,
    ))
}

/// The `version` of the `[package]` table of a Cargo manifest.
pub fn package_version(manifest: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package {
            if let Some(rest) = line.strip_prefix("version") {
                let value = rest.trim_start().strip_prefix('=')?.trim();
                return value
                    .strip_prefix('"')
                    .and_then(|value| value.strip_suffix('"'))
                    .filter(|value| !value.is_empty())
                    .map(str::to_string);
            }
        }
    }
    None
}

/// Reads what every suite recorded, from the `.tsv` files in `dir`, in the
/// order of [`SUITES`].
///
/// Fails if a suite has no file, if a file is not `key<TAB>value` lines, or
/// if `dir` holds a `.tsv` file that belongs to no suite.
pub fn read_results(dir: &Path) -> Result<Vec<Recorded>, String> {
    let mut results = Vec::new();
    let mut missing = Vec::new();
    let mut problems = Vec::new();
    for suite in &SUITES {
        let path = dir.join(format!("{}.tsv", suite.name));
        match fs::read_to_string(&path) {
            Ok(text) => match parse_tsv(&text) {
                Ok(recorded) => results.push(recorded),
                Err(problem) => problems.push(format!("{}: {problem}", path.display())),
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => missing.push(suite.name),
            Err(e) => problems.push(format!("{}: cannot read: {e}", path.display())),
        }
    }
    if !missing.is_empty() {
        problems.push(format!(
            "{} of {} suites have not recorded their counts in {}: {}.\n  \
             A suite records them when it passes. Run `{RUN_SUITES}` first.",
            missing.len(),
            SUITES.len(),
            dir.display(),
            missing.join(", ")
        ));
    }

    match fs::read_dir(dir) {
        Ok(entries) => {
            let mut unexpected = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|e| format!("cannot list {}: {e}", dir.display()))?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if let Some(stem) = name.strip_suffix(".tsv") {
                    if !SUITES.iter().any(|suite| suite.name == stem) {
                        unexpected.push(name);
                    }
                }
            }
            unexpected.sort();
            for name in unexpected {
                problems.push(format!(
                    "{}: the counts of a suite the report does not know; remove the file, or \
                     add the suite to xtask/src/report.rs",
                    dir.join(name).display()
                ));
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("cannot list {}: {e}", dir.display())),
    }

    if problems.is_empty() {
        Ok(results)
    } else {
        Err(format!(
            "no report was written:\n  {}",
            problems.join("\n  ")
        ))
    }
}

/// Parses the file a suite records: one `key<TAB>value` line per pair.
fn parse_tsv(text: &str) -> Result<Recorded, String> {
    let mut recorded = Recorded::new();
    for (index, line) in text.lines().enumerate() {
        let pair = line
            .split_once('\t')
            .filter(|(key, value)| !key.is_empty() && !value.is_empty() && !value.contains('\t'));
        let Some((key, value)) = pair else {
            return Err(format!("line {}: not `key<TAB>value`", index + 1));
        };
        if recorded.iter().any(|(seen, _)| seen == key) {
            return Err(format!("line {}: `{key}` is recorded twice", index + 1));
        }
        recorded.push((key.to_string(), value.to_string()));
    }
    Ok(recorded)
}

/// The value recorded under `key`.
fn value<'a>(recorded: &'a Recorded, key: &str) -> Option<&'a str> {
    recorded
        .iter()
        .find(|(seen, _)| seen == key)
        .map(|(_, value)| value.as_str())
}

/// Checks that what the suites recorded belongs to this repository state.
///
/// `results` holds one entry for each suite of [`SUITES`], in that order.
pub fn check(facts: &Facts, results: &[Recorded]) -> Result<(), String> {
    if results.len() != SUITES.len() {
        return Err(format!(
            "{} results for {} suites",
            results.len(),
            SUITES.len()
        ));
    }
    let mut problems = Vec::new();
    for (suite, recorded) in SUITES.iter().zip(results) {
        let name = suite.name;
        let mut expect = |key: &str, expected: &str, what: &str| match value(recorded, key) {
            Some(found) if found == expected => {}
            Some(found) => problems.push(format!(
                "{name}: recorded {key}={found}, and {what} is {expected}"
            )),
            None => problems.push(format!("{name}: recorded no `{key}`")),
        };

        // A suite that states the Unicode version it ran on must have run on
        // the one the dataset is made from.
        if value(recorded, "unicode_version").is_some() {
            expect(
                "unicode_version",
                &facts.unicode_version,
                "the Unicode version of the committed data file",
            );
        }
        for (key, shown) in suite.stated {
            expect(
                key,
                &shown.replace(',', ""),
                "the count in the suite's title",
            );
        }
        if name == "dataset_matches_sources" {
            let committed = [
                ("dataset_version", facts.dataset_version.clone()),
                ("format_version", facts.format_version.clone()),
                ("data_file_bytes", facts.data_len.to_string()),
                ("data_file_sha256", facts.data_sha256.clone()),
                ("manifest_sha256", facts.manifest_sha256.clone()),
            ];
            for (key, expected) in &committed {
                expect(key, expected, "the value for the committed dataset");
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "no report was written, because the recorded counts do not belong to this state of \
             the repository:\n  {}\n  Run `{RUN_SUITES}` again.",
            problems.join("\n  ")
        ))
    }
}

/// Renders the report as Markdown.
///
/// `results` holds one entry for each suite of [`SUITES`], in that order,
/// and has passed [`check`].
pub fn render(facts: &Facts, results: &[Recorded]) -> String {
    let mut out = String::new();
    let mut line = |text: &str| {
        out.push_str(text);
        out.push('\n');
    };

    line("# Conformance report");
    line("");
    line("Every suite below passed. A suite records its counts only after all of its");
    line("assertions have held, and each count is asserted as an exact number.");
    line("`docs/conformance.md` defines every suite and states the same counts.");
    line("");
    line("| | |");
    line("|---|---|");
    line(&format!(
        "| Crate | `confusable-domains` {} |",
        facts.crate_version
    ));
    line(&format!("| Unicode version | {} |", facts.unicode_version));
    line(&format!("| Dataset version | {} |", facts.dataset_version));
    line(&format!(
        "| Dataset format version | {} |",
        facts.format_version
    ));
    line(&format!(
        "| Data file | `{}`, {} bytes |",
        facts.data_name, facts.data_len
    ));
    line(&format!(
        "| SHA-256 of the data file | `{}` |",
        facts.data_sha256
    ));
    line(&format!("| Manifest | `{}` |", facts.manifest_name));
    line(&format!(
        "| SHA-256 of the manifest | `{}` |",
        facts.manifest_sha256
    ));
    line(&format!(
        "| Pinned source files | {}, each with the digest `data/sources/SHA256SUMS` records |",
        facts.pinned_sources
    ));
    if facts.signatures.is_empty() {
        line("| Signature files | none in the repository |");
    }
    for (name, digest) in &facts.signatures {
        line(&format!(
            "| Signature file | `{name}`, SHA-256 `{digest}` |"
        ));
    }
    line(&format!(
        "| Suites passed | {} of {} |",
        results.len(),
        SUITES.len()
    ));
    line("");
    line("The data file and the manifest in the repository are, byte for byte, what the");
    line("pinned source files build. This report does not verify signatures;");
    line("`docs/verify.md` says how that is done.");

    for (suite, recorded) in SUITES.iter().zip(results) {
        line("");
        line(&format!("## {}", suite.title));
        line("");
        line(&format!("Suite `{}`.", suite.name));
        line("");
        line("| Count | Value |");
        line("|---|---|");
        for (key, value) in recorded {
            line(&format!("| `{key}` | {} |", value.replace('|', "\\|")));
        }
    }
    out
}

/// Makes the report for the repository at `root` and writes it to
/// [`REPORT_FILE`] in the results directory. Returns the report.
pub fn write(root: &Path) -> Result<String, String> {
    let dir = root.join(RESULTS_DIR);
    let results = read_results(&dir)?;
    let document = fs::read_to_string(root.join("docs/conformance.md"))
        .map_err(|e| format!("cannot read docs/conformance.md: {e}"))?;
    check_document(&document, &results)?;
    let facts = facts(root)?;
    check(&facts, &results)?;
    let report = render(&facts, &results);
    let path = dir.join(REPORT_FILE);
    fs::write(&path, &report).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(report)
}

// The titles contain only a few counts. Do not report success when a stale
// record lacks an entire check (for example, ToUnicode error displays).
fn check_document(document: &str, results: &[Recorded]) -> Result<(), String> {
    let expected = documented_results(document)?;
    if expected.len() != SUITES.len() || results.len() != SUITES.len() {
        return Err("suite count differs from docs/conformance.md".to_string());
    }
    for ((name, values), (suite, actual)) in expected.iter().zip(SUITES.iter().zip(results)) {
        if name != suite.name || values != actual {
            return Err(format!(
                "{}: recorded results differ from docs/conformance.md; run `{RUN_SUITES}` again",
                suite.name
            ));
        }
    }
    Ok(())
}

/// The blocks of `docs/conformance.md` that show what each suite records:
/// the suite's name and its pairs, in the order of the document.
///
/// A block starts at a line that is `CONFORMANCE <suite>` and nothing more,
/// and runs to the line that closes its code block. The suites hold the
/// document to what they record, so these are the recorded counts.
fn documented_results(document: &str) -> Result<Vec<(String, Recorded)>, String> {
    let mut blocks = Vec::new();
    let mut lines = document.lines();
    while let Some(line) = lines.next() {
        let Some(suite) = line.strip_prefix("CONFORMANCE ") else {
            continue;
        };
        if suite.contains(' ') {
            // The line that shows the format of a record.
            continue;
        }
        let mut recorded = Recorded::new();
        loop {
            let Some(line) = lines.next() else {
                return Err(format!("the block of {suite} is not closed"));
            };
            if line.starts_with("```") {
                break;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| format!("the block of {suite} has a line that is not a pair"))?;
            recorded.push((key.to_string(), value.to_string()));
        }
        blocks.push((suite.to_string(), recorded));
    }
    Ok(blocks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = crate::workspace_root()
            .join("target")
            .join("xtask-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_partial_record_cannot_be_reported_as_a_pass() {
        let mut results = documented();
        let document = document();
        check_document(&document, &results).unwrap();
        let (index, _) = SUITES
            .iter()
            .enumerate()
            .find(|(_, suite)| suite.name == "uts46_idna_test_v2")
            .unwrap();
        results[index].retain(|(key, _)| key != "to_unicode_error_values_matched");
        assert!(check_document(&document, &results)
            .unwrap_err()
            .contains("uts46_idna_test_v2"));
    }

    fn document() -> String {
        let path = crate::workspace_root().join("docs/conformance.md");
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
    }

    /// What the document shows for every suite, in the order of [`SUITES`].
    fn documented() -> Vec<Recorded> {
        let blocks = documented_results(&document()).unwrap();
        let names: Vec<&str> = blocks.iter().map(|(name, _)| name.as_str()).collect();
        let suites: Vec<&str> = SUITES.iter().map(|suite| suite.name).collect();
        assert_eq!(
            names, suites,
            "the blocks of docs/conformance.md (left) are not the suites of the report (right), \
             in the same order"
        );
        blocks.into_iter().map(|(_, recorded)| recorded).collect()
    }

    fn to_tsv(recorded: &Recorded) -> String {
        recorded
            .iter()
            .map(|(key, value)| format!("{key}\t{value}\n"))
            .collect()
    }

    #[test]
    fn the_suites_are_the_test_files_of_the_conformance_crate() {
        let tests = crate::workspace_root().join("conformance/tests");
        let mut files: Vec<String> = fs::read_dir(&tests)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter_map(|name| name.strip_suffix(".rs").map(str::to_string))
            .collect();
        files.sort();
        let mut suites: Vec<&str> = SUITES.iter().map(|suite| suite.name).collect();
        suites.sort_unstable();
        assert_eq!(files, suites);
    }

    #[test]
    fn a_title_states_only_counts_the_document_shows() {
        for (suite, recorded) in SUITES.iter().zip(documented()) {
            assert!(!suite.stated.is_empty(), "{}", suite.name);
            for (key, shown) in suite.stated {
                assert!(
                    suite.title.contains(shown),
                    "{}: the title does not state {shown}",
                    suite.name
                );
                assert_eq!(
                    value(&recorded, key),
                    Some(shown.replace(',', "").as_str()),
                    "{}: {key}",
                    suite.name
                );
            }
            // A title is the name of a CI step, written in double quotes.
            assert!(!suite.title.contains(['"', '\\', '\n']), "{}", suite.name);
            assert!(!suite.title.contains("  "), "{}", suite.name);
        }
    }

    #[test]
    fn the_report_can_be_made_from_the_counts_the_document_shows() {
        // The suites fail unless they record exactly what the document
        // shows. So a report made from the document is the report made
        // after the suites have run, and this test needs no suite to have
        // run before it.
        let root = crate::workspace_root();
        let facts = facts(&root).unwrap();
        let results = documented();
        check(&facts, &results).unwrap();

        assert_eq!(facts.unicode_version, dataset::UNICODE_VERSION);
        assert_eq!(facts.dataset_version, dataset::DATASET_VERSION.to_string());
        assert_eq!(facts.format_version, dataset::FORMAT_VERSION.to_string());
        assert_eq!(facts.data_name, dataset::data_file_name());

        let report = render(&facts, &results);
        assert!(report.starts_with("# Conformance report\n"));
        assert!(report.ends_with(" |\n"));
        assert!(report.contains(&format!(
            "| Unicode version | {} |\n",
            facts.unicode_version
        )));
        assert!(report.contains(&format!(
            "| SHA-256 of the data file | `{}` |\n",
            facts.data_sha256
        )));
        assert!(report.contains(&format!("| Suites passed | {0} of {0} |\n", SUITES.len())));
        for (suite, recorded) in SUITES.iter().zip(&results) {
            assert!(report.contains(&format!("\n## {}\n", suite.title)));
            for (key, value) in recorded {
                assert!(
                    report.contains(&format!("| `{key}` | {value} |\n")),
                    "{key}"
                );
            }
        }
        // Nothing in it depends on when or where it was made.
        assert_eq!(report, render(&facts, &results));
        assert!(!report.contains(&root.display().to_string()));
        assert!(!report.contains('\r'));
    }

    fn example_facts() -> Facts {
        Facts {
            crate_version: "1.2.3".to_string(),
            format_version: "1".to_string(),
            dataset_version: "4".to_string(),
            unicode_version: "17.0.0".to_string(),
            data_name: "data-v4.txt".to_string(),
            data_len: 1234,
            data_sha256: "aa".repeat(32),
            manifest_name: "data-v4.manifest.json".to_string(),
            manifest_sha256: "bb".repeat(32),
            pinned_sources: 9,
            signatures: Vec::new(),
        }
    }

    /// Results that pass [`check`] with [`example_facts`]: the stated counts
    /// of each suite and, for the dataset suite, the facts.
    fn example_results() -> Vec<Recorded> {
        let facts = example_facts();
        SUITES
            .iter()
            .map(|suite| {
                let mut recorded: Recorded = suite
                    .stated
                    .iter()
                    .map(|(key, shown)| (key.to_string(), shown.replace(',', "")))
                    .collect();
                if suite.name == "dataset_matches_sources" {
                    recorded.extend([
                        ("unicode_version".to_string(), facts.unicode_version.clone()),
                        ("dataset_version".to_string(), facts.dataset_version.clone()),
                        ("format_version".to_string(), facts.format_version.clone()),
                        ("data_file_bytes".to_string(), facts.data_len.to_string()),
                        ("data_file_sha256".to_string(), facts.data_sha256.clone()),
                        ("manifest_sha256".to_string(), facts.manifest_sha256.clone()),
                    ]);
                }
                recorded
            })
            .collect()
    }

    #[test]
    fn the_report_has_this_form() {
        let facts = example_facts();
        let results = example_results();
        check(&facts, &results).unwrap();
        let report = render(&facts, &results);
        let head = "\
# Conformance report

Every suite below passed. A suite records its counts only after all of its
assertions have held, and each count is asserted as an exact number.
`docs/conformance.md` defines every suite and states the same counts.

| | |
|---|---|
| Crate | `confusable-domains` 1.2.3 |
| Unicode version | 17.0.0 |
| Dataset version | 4 |
| Dataset format version | 1 |
| Data file | `data-v4.txt`, 1234 bytes |
| SHA-256 of the data file | `aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa` |
| Manifest | `data-v4.manifest.json` |
| SHA-256 of the manifest | `bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb` |
| Pinned source files | 9, each with the digest `data/sources/SHA256SUMS` records |
| Signature files | none in the repository |
| Suites passed | 9 of 9 |

The data file and the manifest in the repository are, byte for byte, what the
pinned source files build. This report does not verify signatures;
`docs/verify.md` says how that is done.

## UTS #46 non-transitional: IdnaTestV2.txt (6,391 lines, 0 failures)

Suite `uts46_idna_test_v2`.

| Count | Value |
|---|---|
| `lines` | 6391 |
| `to_unicode_failures` | 0 |
| `to_ascii_failures` | 0 |

## Strict IDNA2008: ";
        assert!(report.starts_with(head), "{report}");
        let tail = "\
## Licence files: 4 crate copies match root, 0 differences

Suite `crate_licence_files`.

| Count | Value |
|---|---|
| `files` | 4 |
| `differences` | 0 |
";
        assert!(report.ends_with(tail), "{report}");

        // Signature files are listed when there are any.
        let mut signed = facts.clone();
        signed.signatures = vec![
            ("data-v4.txt.minisig".to_string(), "cc".repeat(32)),
            ("data-v4.manifest.json.minisig".to_string(), "dd".repeat(32)),
        ];
        let report = render(&signed, &results);
        assert!(!report.contains("none in the repository"));
        assert!(report.contains(&format!(
            "| Signature file | `data-v4.txt.minisig`, SHA-256 `{}` |\n\
             | Signature file | `data-v4.manifest.json.minisig`, SHA-256 `{}` |\n",
            "cc".repeat(32),
            "dd".repeat(32)
        )));
    }

    #[test]
    fn check_refuses_counts_that_belong_to_another_state() {
        let facts = example_facts();
        let good = example_results();
        check(&facts, &good).unwrap();
        let dataset_suite = SUITES
            .iter()
            .position(|suite| suite.name == "dataset_matches_sources")
            .unwrap();
        let set = |results: &mut Vec<Recorded>, suite: usize, key: &str, to: &str| {
            let pair = results[suite]
                .iter_mut()
                .find(|(seen, _)| seen == key)
                .unwrap();
            pair.1 = to.to_string();
        };

        // A suite that ran on another Unicode version.
        let mut results = good.clone();
        set(&mut results, dataset_suite, "unicode_version", "16.0.0");
        let error = check(&facts, &results).unwrap_err();
        assert!(
            error.contains("dataset_matches_sources: recorded unicode_version=16.0.0"),
            "{error}"
        );
        assert!(error.contains(RUN_SUITES), "{error}");

        // Counts recorded for another data file.
        for key in ["data_file_sha256", "manifest_sha256", "data_file_bytes"] {
            let mut results = good.clone();
            set(&mut results, dataset_suite, key, "0");
            let error = check(&facts, &results).unwrap_err();
            assert!(error.contains(&format!("recorded {key}=0")), "{error}");
        }

        // A count that is not the one the title states, and one that is not
        // recorded at all.
        let mut results = good.clone();
        set(&mut results, 0, "lines", "6390");
        let error = check(&facts, &results).unwrap_err();
        assert!(
            error.contains("uts46_idna_test_v2: recorded lines=6390, and the count in the suite's title is 6391"),
            "{error}"
        );
        let mut results = good.clone();
        results[0].retain(|(key, _)| key != "lines");
        let error = check(&facts, &results).unwrap_err();
        assert!(
            error.contains("uts46_idna_test_v2: recorded no `lines`"),
            "{error}"
        );

        // One result too few.
        assert!(check(&facts, &good[1..]).is_err());
    }

    #[test]
    fn results_are_read_from_one_file_for_each_suite() {
        let dir = scratch_dir("report-read");
        fs::create_dir_all(&dir).unwrap();
        let results = example_results();
        for (suite, recorded) in SUITES.iter().zip(&results) {
            fs::write(dir.join(format!("{}.tsv", suite.name)), to_tsv(recorded)).unwrap();
        }
        // An earlier report in the directory is not a result.
        fs::write(dir.join(REPORT_FILE), "old").unwrap();
        assert_eq!(read_results(&dir).unwrap(), results);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_suite_without_recorded_counts_stops_the_report() {
        let dir = scratch_dir("report-missing");

        // Nothing has run: the directory does not exist.
        let error = read_results(&dir).unwrap_err();
        assert!(error.contains("9 of 9 suites have not recorded"), "{error}");
        assert!(error.contains(RUN_SUITES), "{error}");

        fs::create_dir_all(&dir).unwrap();
        let results = example_results();
        for (suite, recorded) in SUITES.iter().zip(&results) {
            fs::write(dir.join(format!("{}.tsv", suite.name)), to_tsv(recorded)).unwrap();
        }
        fs::remove_file(dir.join("uts39_skeleton.tsv")).unwrap();
        fs::remove_file(dir.join("crate_licence_files.tsv")).unwrap();
        let error = read_results(&dir).unwrap_err();
        assert!(
            error.contains("2 of 9 suites have not recorded their counts"),
            "{error}"
        );
        assert!(
            error.contains("uts39_skeleton, crate_licence_files"),
            "{error}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_stray_or_misshapen_result_file_stops_the_report() {
        let dir = scratch_dir("report-stray");
        fs::create_dir_all(&dir).unwrap();
        let results = example_results();
        for (suite, recorded) in SUITES.iter().zip(&results) {
            fs::write(dir.join(format!("{}.tsv", suite.name)), to_tsv(recorded)).unwrap();
        }
        read_results(&dir).unwrap();

        fs::write(dir.join("renamed_suite.tsv"), "lines\t1\n").unwrap();
        let error = read_results(&dir).unwrap_err();
        assert!(error.contains("renamed_suite.tsv"), "{error}");
        assert!(error.contains("does not know"), "{error}");
        fs::remove_file(dir.join("renamed_suite.tsv")).unwrap();

        fs::write(dir.join("uts39_skeleton.tsv"), "checked 5499\n").unwrap();
        let error = read_results(&dir).unwrap_err();
        assert!(error.contains("uts39_skeleton.tsv"), "{error}");
        assert!(error.contains("line 1: not `key<TAB>value`"), "{error}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_result_file_is_key_tab_value_lines() {
        assert_eq!(
            parse_tsv("lines\t6391\nunicode_version\t17.0.0\n").unwrap(),
            [
                ("lines".to_string(), "6391".to_string()),
                ("unicode_version".to_string(), "17.0.0".to_string()),
            ]
        );
        assert_eq!(parse_tsv("").unwrap(), []);
        for bad in [
            "lines\n",
            "\t1\n",
            "lines\t\n",
            "a\t1\t2\n",
            "a\t1\n\nb\t2\n",
        ] {
            assert!(parse_tsv(bad).is_err(), "{bad:?}");
        }
        let error = parse_tsv("a\t1\na\t2\n").unwrap_err();
        assert!(error.contains("line 2: `a` is recorded twice"), "{error}");
    }

    #[test]
    fn the_versions_are_read_from_the_header_of_the_data_file() {
        let data = b"confusable-domains-data\nformat-version 1\ndataset-version 7\n\
                     unicode-version 17.0.0\n[confusables]\n";
        assert_eq!(
            header_versions(data).unwrap(),
            ("1".to_string(), "7".to_string(), "17.0.0".to_string())
        );
        assert!(header_versions(b"confusable-domains-data\nformat-version 1\n").is_err());
        assert!(header_versions(b"x\ndataset-version 1\n").is_err());
        assert!(header_versions(b"\xFF").is_err());
    }

    #[test]
    fn the_crate_version_is_read_from_the_package_table() {
        let manifest = "[workspace]\nversion = \"9\"\n\n[package]\nname = \"x\"\n\
                        version = \"0.1.0-alpha.1\"\n\n[dependencies]\nversion = \"3\"\n";
        assert_eq!(package_version(manifest).as_deref(), Some("0.1.0-alpha.1"));
        assert_eq!(package_version("[package]\nname = \"x\"\n"), None);
        assert_eq!(
            package_version("[package]\nversion.workspace = true\n"),
            None
        );
        assert_eq!(package_version("[dependencies]\nversion = \"3\"\n"), None);

        // The library's own manifest has one.
        let path = crate::workspace_root().join("crates/confusable-domains/Cargo.toml");
        let version = package_version(&fs::read_to_string(path).unwrap()).unwrap();
        assert!(
            version.starts_with(|c: char| c.is_ascii_digit()),
            "{version}"
        );
    }

    #[test]
    fn the_documented_blocks_are_read_as_results() {
        let document = "\
```text
CONFORMANCE <suite> key=value key=value
```

```text
CONFORMANCE first
lines=6391
digest=a=b
```

```text
CONFORMANCE second
```
";
        assert_eq!(
            documented_results(document).unwrap(),
            [
                (
                    "first".to_string(),
                    vec![
                        ("lines".to_string(), "6391".to_string()),
                        ("digest".to_string(), "a=b".to_string()),
                    ]
                ),
                ("second".to_string(), Vec::new()),
            ]
        );
        assert!(documented_results("CONFORMANCE open\nlines=1\n").is_err());
        assert!(documented_results("CONFORMANCE bad\nnot a pair\n```\n").is_err());
    }
}
