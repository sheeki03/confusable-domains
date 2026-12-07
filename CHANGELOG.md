# Changelog

All notable changes to this project are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crate follows
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). The dataset has its
own version number, recorded in each dataset release.

## [Unreleased]

### Added

- Baseline import from tirith v0.5.0 (`474eb36e`); see `BASELINE.md`.
- `LICENSING.md`, a table that gives every file of the repository its
  licence: the code is under AGPL-3.0-only, the documentation under CC BY
  4.0, the data derived from Unicode under the Unicode License v3, and the
  IANA tables under CC0 1.0. Where more than one row fits a path, the first
  of them applies.
- The `CI` workflow: formatting, Clippy, the tests on stable and on Rust
  1.83, the tests again on both with dependencies resolved afresh, without
  the lock file, and cargo-deny on every lock file in the repository.

## [0.0.1]

Not published yet. This version reserves the name `confusable-domains` on
crates.io and does nothing else. It is the library crate as the commit "Add
workspace scaffold, CI and licence map" has it: the dependency requirements
that hold a build to ICU4X 2.1 and Unicode 17.0 data, and six empty modules.
It has no dataset. That commit is the only state of the crate without the
dataset, so every later state is a later version.
