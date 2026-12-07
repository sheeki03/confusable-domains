// SPDX-License-Identifier: AGPL-3.0-only

//! The licence files inside the crate directory against the ones at the
//! root of the repository.
//!
//! A published crate holds only what is in its own directory. So that the
//! package carries its licence texts and its notices, the crate directory
//! has copies of three files of the repository root: `LICENSE`, `NOTICE`
//! and `LICENSES/Unicode-3.0.txt`. A copy can fall behind. This test fails
//! when one does.
//!
//! Hard assertions:
//!
//! 1. Each of the three copies is byte for byte the file at the root.
//! 2. None of them is empty.
//! 3. The crate's `LICENSES` directory holds the Unicode licence and
//!    nothing else. The texts of the other licences in the repository are
//!    for files that are not in the package.
//! 4. The Unicode licence text is the one pinned with the Unicode data
//!    files, which the dataset's manifest names by its digest.

use std::path::{Path, PathBuf};

use conformance::{record, sources_dir};

/// The files that are copied, relative to the repository root and to the
/// crate directory alike.
const COPIES: [&str; 3] = ["LICENSE", "NOTICE", "LICENSES/Unicode-3.0.txt"];

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn crate_dir() -> PathBuf {
    repository_root().join("crates/confusable-domains")
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

#[test]
fn crate_licence_files() {
    // 1 and 2. Each copy against its original.
    let mut differences = Vec::new();
    for name in COPIES {
        let original = read(&repository_root().join(name));
        let copy = read(&crate_dir().join(name));
        assert!(!original.is_empty(), "{name} is empty");
        if copy != original {
            differences.push(name);
        }
    }
    assert!(
        differences.is_empty(),
        "the copies in crates/confusable-domains differ from the files at the root: \
         {differences:?}. Copy the root files over them."
    );

    // 3. Nothing else among the crate's licence texts.
    let licences_dir = crate_dir().join("LICENSES");
    let mut listed: Vec<String> = std::fs::read_dir(&licences_dir)
        .unwrap_or_else(|e| panic!("cannot list {}: {e}", licences_dir.display()))
        .map(|entry| {
            entry
                .expect("a directory entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        // Not the hidden files a file manager may leave; git ignores them
        // and they are never packaged.
        .filter(|name| !name.starts_with('.'))
        .collect();
    listed.sort();
    assert_eq!(listed, ["Unicode-3.0.txt"]);

    // 4. The same text as the one pinned with the Unicode data.
    let pinned = read(&sources_dir().join("unicode/LICENSE.txt"));
    let packaged = read(&crate_dir().join("LICENSES/Unicode-3.0.txt"));
    assert!(
        packaged == pinned,
        "LICENSES/Unicode-3.0.txt is not data/sources/unicode/LICENSE.txt"
    );

    record(
        "crate_licence_files",
        &[
            ("files", &COPIES.len()),
            ("differences", &differences.len()),
        ],
    );
}
