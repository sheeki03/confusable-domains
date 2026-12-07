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
- Workspace layout: the `confusable-domains` library, the `conformance` test
  crate and the `xtask` maintenance crate.
- Pinned Unicode 17.0.0 and IANA source files under `data/sources/`, with
  `cargo run -p xtask -- verify-sources`.
- Dataset format version 1, defined in `docs/dataset-format.md`: one text file
  whose header carries the format version, the dataset version and the Unicode
  version, followed by the UTS #39 confusables map and the RFC 5892 category
  of every code point. Any given content has exactly one valid spelling.
- `cargo run -p xtask -- build-dataset`, which builds the data file and its
  manifest from the pinned sources and gives the same bytes on every platform,
  and `cargo run -p xtask -- check-dataset`, which fails if the committed files
  are not that build. Both stop if any pinned source has changed.
- Dataset version 1, from Unicode 17.0.0: 6,565 confusable mappings and 3,066
  IDNA2008 ranges, in `crates/confusable-domains/data/`. Its manifest records
  the digests of the sources and of the data file, and the licence of each
  part. The dataset has no hand-made entries. The crate that carries it is
  version `0.1.0-alpha.1`, and its manifest says `publish = false` until the
  dataset is signed: `cargo publish` refuses the crate, and `cargo package`
  still works.
- The `Dataset` workflow, which builds the dataset on Linux and on macOS from
  a clean checkout and fails unless both builds and the committed files are
  identical.
- The `dataset` module. `Dataset::embedded()` is the dataset compiled into the
  crate; the dataset is not signed yet, so no signature is checked there.
  `Dataset::from_verified()` checks a detached minisign signature
  before it parses the data. It accepts Ed25519 keys and prehashed
  signatures only. It refuses a public key that is not in canonical form or
  is one of the eight points of small order, a key with another header than
  `Ed`, and a signature file that is not exactly four lines of which the
  first begins with `untrusted comment: `.
  `Dataset::from_unverified()` only parses. `prototype()` and
  `idna2008_category()` look up a character's confusable prototype and a code
  point's IDNA2008 category. The parser is strict: it rejects every input that
  is not the one valid spelling, with a `DatasetError` variant for each
  reason, and it refuses input above 4 MiB.
- `versions()`, which returns the crate version, the dataset version and the
  format version of the dataset compiled into the crate, and the Unicode
  version, as a `Versions` value. It is a `const fn`. Its documentation says
  how to compare a dataset loaded at run time with the Unicode version of
  the build. A test fails if a version 0.0 of the crate carries the dataset:
  0.0.1 reserves the name of the crate and has none.
- Signature verification tests on committed fixtures made with throwaway keys,
  and the one-off generator for those fixtures in `tools/sig-fixtures/`, a
  crate outside the workspace with a lock file and cargo-deny rules of its
  own. The rules allow the 3-clause BSD licence for three crates and set
  aside one advisory against `curve25519-dalek`, which does not apply to a
  build with stable Rust.
- The `dataset_matches_sources` conformance suite: the dataset equals
  `confusables.txt` and `Idna2008.txt` for every mapping and every code point,
  two builds give identical bytes, and the committed files equal a fresh
  build.

## [0.0.1]

Not published yet. This version reserves the name `confusable-domains` on
crates.io and does nothing else. It is the library crate as the commit "Add
workspace scaffold, CI and licence map" has it: the dependency requirements
that hold a build to ICU4X 2.1 and Unicode 17.0 data, and six empty modules.
It has no dataset. That commit is the only state of the crate without the
dataset, so every later state is a later version.
