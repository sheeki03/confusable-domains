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
- The `punycode` module: `encode` and `decode`, the raw RFC 3492 codec, which
  converts one string and knows nothing of the `xn--` prefix or of IDNA
  rules. The codec is the `idna` crate's. A Punycode form may be at most
  3,855 bytes, on either side, and a `PunycodeError` says whether the input
  was too long, not ASCII or malformed. The limit is the largest under which
  the codec's 32-bit numbers cannot overflow, so `decode(encode(x))` is `x`
  whenever `encode(x)` succeeds.
- The `uts46` module: `to_unicode` and `to_ascii`, the ToUnicode and ToASCII
  operations of UTS #46 for Unicode 17.0.0, with fixed settings:
  non-transitional, STD3 ASCII rules, hyphen, Bidi and joiner checks, and DNS
  length verification in ToASCII. The processing is the `idna` crate's. Added
  to it: ToUnicode reports an error when the result is empty or has an empty
  label other than a single root label at the end; `to_unicode_bytes` and
  `to_ascii_bytes` take input that may not be UTF-8 and reject ill-formed
  input; and a `Uts46Error` tells apart ill-formed input, a processing error,
  an empty label and a DNS length error. A trailing dot is kept by ToUnicode
  and is an error in ToASCII. The settings are stricter than those of the
  WHATWG URL Standard, which has no STD3 ASCII rules, no hyphen checks and no
  DNS length check. The `idna` crate refuses a label with a non-ASCII
  character and more than 1,000 characters, and an `xn--` label with more
  than 2,000 bytes after the prefix; the documentation lists both as limits
  of that crate and not rules of UTS #46.
- Readers for `IdnaTestV2.txt` and for the NV8 and XV8 markers of
  `IdnaMappingTable.txt` in the `conformance` crate, for the suites that use
  those files. The reader of the mapping table refuses a file whose header
  is not that of 17.0.0.
- The `rfc3492_punycode_samples` conformance suite: the 19 sample strings of
  RFC 3492 section 7.1. All 19 decode exactly; 18 encode to the printed
  string and one, sample (I), differs only in the case of one letter, which
  is the RFC's mixed-case annotation.
- The `uts46_idna_test_v2` conformance suite: all 6,391 tests of
  `IdnaTestV2.txt` 17.0.0 through ToUnicode and ToASCII with no failure,
  including the two sources that are not UTF-8. The `idna` crate alone misses
  the expected ToUnicode error on 50 of them, those whose only error is an
  empty label.
- The `unicode_version_lock` conformance suite, which fails if the ICU4X
  data, the dataset and the bracket table of `unicode-bidi` are not all
  Unicode 17.0.0: it compares General_Category Unassigned with the dataset's
  UNASSIGNED for every code point and the bracket pairs with
  `BidiBrackets.txt`.
- The `skeleton` module: `internal_skeleton`, `bidi_skeleton` and `skeleton`,
  the internalSkeleton, bidiSkeleton and skeleton of UTS #39 section 4, for
  Unicode 17.0.0. The prototypes come from a `Dataset`. `bidi_skeleton`
  takes a `Direction`, which is left to right, right to left or first
  strong, and puts each paragraph in the order it is displayed in before it
  takes the skeleton. The embedding levels and the reordering are those of
  the `unicode-bidi` crate over ICU4X's Bidi_Class; putting combining marks
  back after their bases and mirroring, rules L3 and L4 of the Bidirectional
  Algorithm, are done in this crate. A mark looks past a character that
  rule X9 removes, such as a joiner, for its base, and such a character with
  no mark stays where the reordering put it. `skeleton` is
  `bidi_skeleton` for the left-to-right direction. A skeleton is a key for
  comparison only, and a domain name is to be compared label by label.
- Two places where the `skeleton` module does not follow the text of
  UTS #39. The reordering is skipped only for the left-to-right direction
  and only when no character has Bidi_Class R, AL, AN, RLE, RLO or RLI; the
  condition UTS #39 gives, no character of class R or AL, also holds for
  strings that are reordered, such as Arabic-Indic digits around a hyphen.
  And the skeleton of a skeleton is not always that skeleton: with the
  17.0.0 data this fails for 13 code points, which the documentation lists.
- The `uts39_skeleton` conformance suite. By the method of ICU's own test,
  of the 6,565 mappings of `confusables.txt` 17.0.0 the 1,065 whose source
  is not in Normalization Form D and the one whose source is default
  ignorable are skipped, and each of the other 5,499 gives the expected
  skeleton. The suite also has the examples of UTS #39 section 4 with every
  intermediate sequence of the worked example, ICU's four vectors for the
  bidirectional skeleton, and the 13 code points for which the internal
  skeleton is not idempotent, as an exact list.
- Property tests of the `skeleton` module on generated strings: in a
  left-to-right context a string without the six classes is displayed in
  the order it is stored in, so skipping the reordering is safe; the strings
  that UTS #39's condition would let through are reordered; and for any
  string and direction the display order is a rearrangement that agrees
  with `unicode-bidi` paragraph by paragraph.
- The `rfc5892_derived_property` conformance suite. For all 1,114,112 code
  points, surrogates included, the IDNA2008 category the library gives
  equals `Idna2008.txt` 17.0.0; equals a derivation written from RFC 5892
  sections 2 and 3 over ICU4X properties, with the Exceptions and
  BackwardCompatible lists copied from the RFC; and equals three of the
  tables IANA publishes, those for Unicode 6.3.0, 11.0.0 and 12.0.0, on
  every code point the table does not mark UNASSIGNED. The table for 12.0.0
  is IANA's newest. There is no difference. The
  suite also asserts how many code points each branch of the algorithm
  decides and how many each category holds.
- The `idna2008` module: `validate`, `validate_with` and `validate_bytes`,
  strict IDNA2008 validation with no mapping, for Unicode 17.0.0. The rules
  are those RFC 5891 section 4.2 gives for registration, with every test
  on: Normalization Form C; no DISALLOWED or UNASSIGNED character, by the
  RFC 5892 categories of a `Dataset`; the hyphen restrictions; no leading
  combining mark; all nine contextual rules of RFC 5892 appendix A; the
  Bidi rule of RFC 5893 for every label of a name that has a right-to-left
  label; labels of at most 63 bytes and a name of at most 253 in ASCII
  form. A label that begins with `xn--` must decode, decode to a valid
  U-label, and be exactly what that U-label encodes to. Nothing is mapped,
  so upper-case ASCII is rejected, in A-labels too; so are an empty name,
  an empty label, a dot at the end and ill-formed UTF-8. Of ASCII, a label
  can hold lower-case letters, digits and the hyphen only, whatever the
  dataset passed to `validate_with` says. A valid name comes
  back as a `ValidName` with its ASCII form and its Unicode form. An
  `Idna2008Error` has a variant for each rule, with the index of the label
  and the character where they apply, and is the first rule broken in a
  documented order; a `BidiCondition` says which of the six conditions of
  the Bidi rule failed. A name of more than 253 characters, not counting a
  dot at the end, is rejected as too long before anything else is looked
  at, so the work of one call is bounded whatever the size of the input.
- The `idna2008_strict_subset` conformance suite: the strict validator over
  the subset of `IdnaTestV2.txt` 17.0.0 that the file prescribes for an
  IDNA2008 implementation. The 3,025 tests whose toUnicode value has a
  character marked NV8 or XV8 are skipped, and 3,366 are kept. Of those,
  all 2,977 that expect an error are rejected, and all 389 that expect a
  value are accepted in both forms, each form converting to the other,
  with no difference. All 3,025 skipped tests are rejected as well. Of the
  389 sources that expect a value, 203 are valid as written and 186 are
  rejected because they need mapping.
- The `legacy` module: three checks carried over from tirith v0.5.0, the
  code this crate started from, with plain types and no severity.
  `analyze_hostname` lists the non-ASCII characters of a hostname, each with
  its byte offset, its script and its bytes, and gives the ASCII form of the
  name. `mixed_script_label` finds the first label that has characters of
  more than one script. `confusable_match` compares a hostname with a list
  the caller supplies and returns the first entry it resembles, by equal
  skeletons or by one edit; `are_confusable` and `within_one_edit` are the
  two comparisons on their own. Scripts and Normalization Form C come from
  ICU4X. The skeleton is the UTS #39 one, taken label by label, in place of
  the baseline's table of 89 pairs, and only ASCII is lower-cased.
  `BASELINE.md` maps every function of the baseline to its place in the
  library, or says that it stays behind, and lists what the port changes.
- The `legacy_baseline_table` conformance check, which measures the
  baseline's table of 89 pairs against the dataset: for 59 pairs the source
  and the target have equal skeletons, 24 have a source that UTS #46 maps to
  the target, and 6 are not in the Unicode data.
- Six fuzz targets in `fuzz/`, a cargo-fuzz crate outside the workspace with a
  committed lock file and cargo-deny rules of its own, which allow the NCSA
  licence for `libfuzzer-sys`: `dataset_parser`, `dataset_signature`,
  `punycode`, `uts46`, `idna2008` and `skeleton`. Each asserts that nothing
  panics and properties that hold for every input: a data file the parser
  accepts is the
  one valid spelling of its content and its lookups return what the file says;
  a dataset accepted with a signature is the dataset the same data parses to;
  `decode(encode(x)) == x`; the ASCII form and the Unicode form of a name
  convert to each other; an accepted name validates again from either form to
  the same result; and the skeleton with the reordering skipped equals the
  skeleton without the shortcut. `fuzz/fuzz.sh` replays the committed corpus
  or fuzzes every target for a given time, and `fuzz/README.md` says how to
  use it.
- The committed corpus of the fuzz targets under `fuzz/corpus/`, replayed on
  every pull request by `fuzz/fuzz.sh replay`. `fuzz/corpus/SHA256SUMS`
  lists every input with its digest.
- The `Fuzz` workflow. On every pull request it replays the committed corpus
  of every target, which is the check meant to be required, and fuzzes each
  target for 60 seconds as information only: a failure found there is
  reported and does not fail the job. Every night it fuzzes each target for
  10 minutes from a corpus kept in a cache from night to night, and keeps
  the input of any failure as an artifact. After a run without a failure the
  script reduces that corpus to the inputs that still add coverage, so the
  cache stays small. The nightly toolchain is pinned
  to `nightly-2026-12-06` and cargo-fuzz to 0.13.2.
- Crate-level documentation with an example for every module, and a
  `README.md` for the crate. Every example runs as a documentation test,
  the one in the README included.
- The published crate carries `LICENSE`, `NOTICE`,
  `LICENSES/Unicode-3.0.txt` and `README.md`. The three licence files are
  copies of the ones at the repository root, and the `crate_licence_files`
  conformance check fails if a copy differs.
- `docs/conformance.md`, which defines every conformance suite: the input
  file with its version and digest, the procedure, the counts, and the rule
  for every skipped line. It also says why the data is Unicode 17.0.0 while
  18.0.0 exists, which IANA tables exist, how the RFC 5892 check is made,
  what the strict IDNA2008 profile is and how fuzzing is run. For each suite
  it shows the pairs the suite records, and a suite fails unless it
  records exactly those pairs, so the document and the suites cannot drift
  apart.
- `docs/verify.md`, which says how a dataset release is verified with the
  minisign command-line tool and with `Dataset::from_verified`, which files
  a release will carry, and how the
  dataset in the repository can be checked before any release is signed;
  and `KEYS.md`, which says that no release key has been published yet and
  which fields the key's entry will carry. The release key will be an
  Ed25519 minisign key with prehashed signatures, the only kind the library
  verifies.
- A `README.md` for the repository: what the library does, that it gives
  evidence and no verdict, an example, the Unicode version, and the
  documents. Its example and the one in `docs/verify.md` are compiled with
  the documentation tests.
- Two unit tests of `xtask` that hold lists to the files of the repository.
  One fails on a file that no row of `LICENSING.md` fits. The other fails if
  `fuzz/corpus/` and `fuzz/corpus/SHA256SUMS` disagree or a fuzz target has
  no input.
- `cargo run -p xtask -- report`, which puts the counts every conformance
  suite recorded into `target/conformance/REPORT.md`, with the crate
  version, the Unicode, dataset and format versions and the SHA-256 digests
  of the data file and the manifest. It writes nothing if a suite has not
  recorded its counts, or if the counts belong to another Unicode version or
  another data file than the committed one.
- A job for each conformance suite in the CI workflow, named for what the
  suite asserts, so that a commit shows one check for each suite. Each
  shows the counts its suite recorded as its summary. The job "Conformance
  report" waits for all of them, makes the report, shows it as the
  job's summary and keeps it as an artifact.
- The `Release` workflow, for tags `data-v<N>` and `v<version>`. It first
  checks that the tag fits the versions in the repository and that the two
  signature files and the public key are there, and creates nothing if they
  are not. Then it runs the tests of the workspace on stable and on Rust
  1.83, rebuilds the dataset on Linux and on macOS and compares
  each build with the committed files, verifies the signatures with the
  minisign command-line tool by the commands of `docs/verify.md`, runs the
  conformance suites and makes the report. Only then does it create the
  GitHub release, with the data file, the manifest, the two signatures, the
  Unicode licence text and the report. No release key exists yet, so today
  the workflow stops at its first step.
- `cargo run -p xtask -- check-release <tag>`, the first step of the release
  workflow, and `release-key`, which prints the public key that `KEYS.md`
  marks as in use. `KEYS.md` says how that key will be marked: in a code
  block of its own named `minisign-public-key`. A test fails unless the key,
  the two signature files, the removal of `publish = false` and the
  sentences that say nothing is signed yet all change together.
- `cargo run -p xtask -- release-notes <tag>`, which prints the text that
  opens the notes of a release: what is released, the Unicode version, the
  dataset, format and crate versions, the IANA tables the tests use, why
  the data is Unicode 17.0.0, and what the manifest is. The release workflow
  writes it in its first job and puts it in front of the digests of the
  released files.
- Unit tests of `xtask` that check workflow security and consistency
  invariants: every action is pinned to a 40-hex commit SHA, only the release
  job may write, every checkout disables persisted credentials, every
  conformance suite has its job in the CI and release workflows, the release
  workflow runs the commands of `docs/verify.md` verbatim, every lock file
  has a cargo-deny step, `fuzz/fuzz.sh` is executable, and `fuzz/Cargo.lock`
  matches the workspace's shared dependency versions.

## [0.0.1]

Not published yet. This version reserves the name `confusable-domains` on
crates.io and does nothing else. It is the library crate as the commit "Add
workspace scaffold, CI and licence map" has it: the dependency requirements
that hold a build to ICU4X 2.1 and Unicode 17.0 data, and six empty modules.
It has no dataset. That commit is the only state of the crate without the
dataset, so every later state is a later version.
