// SPDX-License-Identifier: AGPL-3.0-only

//! Tests that hold two lists to the files of the repository: the licence
//! table of `LICENSING.md` and the list of the committed fuzz corpus.
//!
//! Both tests read the list from the repository and compare it with the
//! files that are there, so neither holds a second copy of what it checks.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::sources::{verify_sources, Pins, SUMS_FILE};

fn root() -> PathBuf {
    crate::workspace_root()
}

/// Every file of the repository, relative to its root, with `/` between
/// the parts. Build output and what `.gitignore` names are left out.
pub(crate) fn repository_files() -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .unwrap_or_else(|e| panic!("cannot list {}: {e}", dir.display()))
            .map(|entry| entry.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            let name = path
                .file_name()
                .expect("a directory entry has a name")
                .to_string_lossy()
                .into_owned();
            let relative = path
                .strip_prefix(root)
                .expect("the entry is under the root")
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                let ignored = name == "target"
                    || name == ".git"
                    || relative == "fuzz/artifacts"
                    || relative == "fuzz/coverage";
                if !ignored {
                    walk(root, &path, out);
                }
            } else if name != ".DS_Store" && !name.ends_with(".key") && !name.ends_with(".sec") {
                out.push(relative);
            }
        }
    }
    let root = root();
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files
}

/// The rows of the table in `LICENSING.md`, in order: what the SPDX cell
/// says, and the paths that the first cell names in backticks.
fn licence_rows() -> Vec<(String, Vec<String>)> {
    let path = root().join("LICENSING.md");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines()
        .filter(|line| line.starts_with("| "))
        // The first such line is the heading of the table.
        .skip(1)
        .map(|row| {
            let cells: Vec<&str> = row.trim_matches('|').split(" | ").map(str::trim).collect();
            let &[paths, _licence, spdx] = cells.as_slice() else {
                panic!("not three cells: {row}");
            };
            let patterns: Vec<String> = paths
                .split('`')
                .skip(1)
                .step_by(2)
                .map(str::to_string)
                .collect();
            assert!(!patterns.is_empty(), "a row that names no path: {row}");
            (spdx.trim_matches('`').to_string(), patterns)
        })
        .collect()
}

/// Whether the table's `pattern` fits `path`, as `LICENSING.md` defines it:
/// `*.md` is every file with that ending, a pattern that ends with `/` is a
/// directory with everything in it, and anything else is one file.
fn licence_pattern_fits(pattern: &str, path: &str) -> bool {
    if let Some(ending) = pattern.strip_prefix('*') {
        path.ends_with(ending)
    } else if pattern.ends_with('/') {
        path.starts_with(pattern)
    } else {
        path == pattern
    }
}

#[test]
fn every_file_of_the_repository_has_a_row_in_the_licence_table() {
    let rows = licence_rows();
    // The row that applies is the first that fits.
    let spdx_of = |path: &str| {
        rows.iter()
            .find(|(_, patterns)| {
                patterns
                    .iter()
                    .any(|pattern| licence_pattern_fits(pattern, path))
            })
            .map(|(spdx, _)| spdx.as_str())
    };

    let files = repository_files();
    // The repository has some 300 files; far fewer means the walk went wrong.
    assert!(files.len() >= 250, "{} files found", files.len());
    let without: Vec<&String> = files
        .iter()
        .filter(|path| spdx_of(path).is_none())
        .collect();
    assert!(
        without.is_empty(),
        "no row of LICENSING.md fits these files: {without:#?}"
    );

    // One file for each kind of row, and for each place where two rows fit
    // and the order of the table decides.
    let data_file = format!(
        "crates/confusable-domains/data/{}",
        crate::dataset::data_file_name()
    );
    for (path, expected) in [
        ("LICENSE", "none"),
        ("data/sources/unicode/LICENSE.txt", "none"),
        ("crates/confusable-domains/README.md", "AGPL-3.0-only"),
        ("README.md", "CC-BY-4.0"),
        ("fuzz/README.md", "CC-BY-4.0"),
        (
            "data/sources/unicode/17.0.0/security/confusables.txt",
            "Unicode-3.0",
        ),
        (
            "data/sources/iana/12.0.0/idna-tables-properties.csv",
            "CC0-1.0",
        ),
        ("data/sources/SHA256SUMS", "AGPL-3.0-only"),
        (data_file.as_str(), "Unicode-3.0"),
        (
            "baseline/tirith-v0.5.0/crates/tirith-core/assets/data/confusables.txt",
            "Unicode-3.0",
        ),
        (
            "baseline/tirith-v0.5.0/crates/tirith-core/src/homoglyph.rs",
            "AGPL-3.0-only",
        ),
        ("crates/confusable-domains/src/lib.rs", "AGPL-3.0-only"),
        ("fuzz/corpus/SHA256SUMS", "AGPL-3.0-only"),
    ] {
        assert!(
            files.iter().any(|file| file == path),
            "{path} is not a file"
        );
        assert_eq!(spdx_of(path), Some(expected), "{path}");
    }
    // A new file that no row names has no licence in the table.
    assert_eq!(spdx_of("a-new-file.txt"), None);
    assert_eq!(spdx_of("data/another-file"), None);
}

#[test]
fn the_fuzz_corpus_is_what_its_list_says() {
    // `fuzz/corpus/SHA256SUMS` lists every committed input with its digest.
    // Many inputs hold characters that cannot be seen, so a changed, lost or
    // added input would not show in a review of the directory; it shows
    // here, and in the diff of the list.
    let corpus = root().join("fuzz/corpus");
    let listed = verify_sources(&corpus).unwrap_or_else(|problem| {
        panic!(
            "fuzz/corpus and fuzz/corpus/{SUMS_FILE} disagree; fuzz/README.md says how to \
             bring the list up to date\n{problem}"
        )
    });
    let pins = Pins::read(&corpus).unwrap();
    assert_eq!(listed, pins.len());

    // Every fuzz target has inputs, and every input belongs to a target.
    let targets: BTreeSet<String> = fs::read_dir(root().join("fuzz/fuzz_targets"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(!targets.is_empty());
    let with_inputs: BTreeSet<String> = pins
        .paths()
        .map(|path| {
            let (target, name) = path
                .split_once('/')
                .unwrap_or_else(|| panic!("{path} is not in the directory of a target"));
            assert!(!name.contains('/'), "{path} is nested too deep");
            target.to_string()
        })
        .collect();
    assert_eq!(with_inputs, targets);
}
