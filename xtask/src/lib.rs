// SPDX-License-Identifier: AGPL-3.0-only

//! Maintenance commands for this repository.
//!
//! Run them with `cargo run -p xtask -- <command>`:
//!
//! - `verify-sources`: check every file under `data/sources` against
//!   `data/sources/SHA256SUMS`, and fail on any file that is not listed.
//! - `build-dataset [--out-dir <dir>]`: build the data file and its manifest
//!   from the pinned sources and write them to
//!   `crates/confusable-domains/data`, or to `<dir>`.
//! - `check-dataset`: build both files again in memory and fail if the
//!   committed files differ from them by a single byte.
//!
//! The commands are also a library, so the conformance tests can call the
//! dataset build in their own process.

use std::path::{Path, PathBuf};

pub mod dataset;
mod json;
#[cfg(test)]
mod repository;
pub mod sources;

/// The workspace root: the parent of this crate's directory.
pub fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives one level below the workspace root")
        .to_path_buf()
}

/// The directory of pinned source files, `data/sources` in the workspace.
pub fn sources_dir() -> PathBuf {
    workspace_root().join("data/sources")
}

/// The directory that holds the committed dataset, inside the library crate.
pub fn committed_dataset_dir() -> PathBuf {
    workspace_root().join(dataset::COMMITTED_DIR)
}
