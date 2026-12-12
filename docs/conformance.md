# Conformance

This document defines every conformance suite of `confusable-domains`: the
file it reads and that file's version, the exact procedure, the counts it
expects, and the rule for every line it skips. It also says why the data is
Unicode 17.0.0, which IANA tables exist, how the RFC 5892 check is made, what
the strict IDNA2008 profile is, and how fuzzing is run.

Each suite is a hard pass or fail. Every count below is asserted by the suite
as an exact number. A suite that finds one line more or one line less fails;
no count is a threshold, and no test is marked to be ignored.

## 1. How the suites are run

The suites are the integration tests of the `conformance` crate, one file per
suite in `conformance/tests/`. Each file holds one test function with the
suite's name, and sometimes a few small tests of the file's own readers.

```sh
cargo test -p conformance --locked
```

runs all of them. `cargo test --workspace --locked` runs them together with
the library's unit tests. Both commands must pass with the stable toolchain
and with Rust 1.83, the minimum supported version.

The suites read only the files under `data/sources/`. Each of those is an
unchanged copy of a published file, pinned by its SHA-256 digest in
`data/sources/SHA256SUMS`; `data/SOURCES.md` gives the address each came from.
`cargo run -p xtask -- verify-sources` fails if one byte of a pinned file has
changed or a file has been added. Nothing is downloaded when the suites run.

The suites are not in the published crate, because the files they read are
not.

### What a suite records

A suite's last step, after every assertion has passed, is to record its
counts. It prints one line,

```text
CONFORMANCE <suite> key=value key=value …
```

and writes the same pairs to `target/conformance/<suite>.tsv`, one
`key<TAB>value` line per pair.

For each suite this document shows the pairs it records, in a block that
starts with `CONFORMANCE` and the suite's name. The block is checked: a suite
fails if the pairs it records are not exactly the pairs shown here, in the
same order. So this document cannot fall out of step with the suites.

### The report

```sh
cargo test -p conformance --locked
cargo run -p xtask --locked -- report
```

The second command puts what the suites recorded into one document,
`target/conformance/REPORT.md`, and prints it. The report has, for every
suite, the counts it recorded. At its head it has the version of the crate,
the Unicode version, the dataset and format versions, and the SHA-256 digests
of the data file and of its manifest, so that it says which data the counts
belong to. It holds no date and no commit: the same state of the repository
gives the same report.

The command runs no suite. It reads what each suite recorded when it last
ran, which is why the suites come first. It writes no report, and says why,
if

- a suite has not recorded its counts, or the directory holds the counts of
  a suite that no longer exists;
- any record is incomplete or differs from the suite's documented counts;
- a suite recorded another Unicode version than the committed data file has,
  or the `dataset_matches_sources` suite recorded the digest or the length
  of another data file;
- the committed data file and manifest are not, byte for byte, what the
  pinned sources build.

In CI, the CI workflow runs each suite as a job of its own, named for what
the suite asserts, so that a commit or a pull request shows one check for
each suite, which passes or fails with it. Each of these jobs shows the
counts its suite recorded as its summary. A last job, "Conformance report",
runs only if every suite passed: it makes the report from what the suites
recorded, shows it as its summary and keeps it as the artifact
`conformance-report`. The release workflow has the same jobs and attaches the
report to the release as `conformance-report.md`.

### Words used here

- A **test** of `IdnaTestV2.txt` is a line of that file that has something
  before its comment. A **line number** is the number of the line in the file,
  counted from 1.
- A **code point** is any value from U+0000 to U+10FFFF, surrogates included:
  1,114,112 values. A **scalar value** is a code point that is not a
  surrogate: 1,112,064 values.
- **The dataset** is the data file compiled into the library, dataset version
  1; `docs/dataset-format.md` defines it.

## 2. The input files

| File under `data/sources/` | Version | SHA-256 | Read by |
|---|---|---|---|
| `unicode/17.0.0/idna/IdnaTestV2.txt` | Unicode 17.0.0 | `beb5d0be20e896189b03209a82fdc34f06351502bbd4b8e2523583fc2954d9cf` | `uts46_idna_test_v2`, `idna2008_strict_subset` |
| `unicode/17.0.0/idna/IdnaMappingTable.txt` | Unicode 17.0.0 | `87f05505dc026fdb2bff16132bdc68a8014675836882a9a2b1844540ad3be382` | `idna2008_strict_subset` |
| `unicode/17.0.0/idna/Idna2008.txt` | Unicode 17.0.0 | `e4a7526a8a37539c0defa4da25f5dbf77d0212a14d4762d455cadea608a8921c` | `rfc5892_derived_property`, `dataset_matches_sources`, and the dataset build |
| `unicode/17.0.0/security/confusables.txt` | Unicode 17.0.0 | `091c7f82fc39ef208faf8f94d29c244de99254675e09de163160c810d13ef22a` | `uts39_skeleton`, `dataset_matches_sources`, and the dataset build |
| `unicode/17.0.0/ucd/BidiBrackets.txt` | Unicode 17.0.0 | `dadbaf38a0d0246e5b805bf8725cb81b7c621f93d030595635f5ba2c2f179428` | `unicode_version_lock` |
| `iana/6.3.0/idna-tables-properties.csv` | Unicode 6.3.0 | `eb08fbabf784207245d2c50d510c515d84dac3dbe7038ffc053a07271858dc75` | `rfc5892_derived_property` |
| `iana/11.0.0/idna-tables-properties.csv` | Unicode 11.0.0 | `6eef4603315b269bb274d0784b84ff0b0a4250cbb589d6c53fcaf3003fde2cee` | `rfc5892_derived_property` |
| `iana/12.0.0/idna-tables-properties.csv` | Unicode 12.0.0 | `160b72e33a377a84253393c572dc338879f39b93beccbb9cb9baebbf4d6dd743` | `rfc5892_derived_property` |
| `unicode/LICENSE.txt` | Unicode License v3 | `e7a93b009565cfce55919a381437ac4db883e9da2126fa28b91d12732bc53d96` | `crate_licence_files`, and the dataset build, which records its digest |

Two suites take their input from the text of a specification, written out in
the test file: `rfc3492_punycode_samples` from RFC 3492 section 7.1, and part
of `uts39_skeleton` from UTS #39 revision 32 and from ICU's own test.

Each suite that reads a Unicode file checks the version the file states in
its header before it uses it: the line `# Version: 17.0.0` in
`IdnaTestV2.txt`, `IdnaMappingTable.txt` and `confusables.txt`, and the file
name with the version in the first line of `Idna2008.txt` and
`BidiBrackets.txt`. `unicode/LICENSE.txt` is a licence text and has no
version. Changing a single byte of any pinned file also fails
`cargo run -p xtask -- verify-sources`, which compares digests.

## 3. Why Unicode 17.0.0

Every Unicode-dependent result of the library comes from one Unicode version,
17.0.0. Unicode 18.0.0 has been published and is newer. The library stays on
17.0.0 for this chain of reasons.

1. **The minimum supported Rust version is 1.83.**
2. **Character data comes from one place, the ICU4X crates.** The library
   takes character properties and normalisation from `icu_properties` and
   `icu_normalizer`, and the `idna` crate, which does the UTS #46 processing,
   takes its data from the same two crates. No other crate with Unicode
   tables of its own is used for properties or normalisation.
3. **ICU4X 2.1 is the newest ICU4X release line that builds with Rust 1.83,
   and its data is Unicode 17.0.** Release 2.2 needs Rust 1.86; 2.3 and 2.4
   need Rust 1.88. Unicode 18.0 data comes with ICU4X 2.4.
4. **So the pinned files and the dataset are Unicode 17.0.0 too.** A library
   that validated with 17.0 properties against an 18.0 dataset, or the other
   way round, would give answers that belong to neither version.

The dependency requirements enforce this, not only the lock file. They are in
the workspace `Cargo.toml`:

| Requirement | What it does |
|---|---|
| `icu_properties = "~2.1"`, `icu_normalizer = "~2.1"` | Allow 2.1.x and nothing later. Each of the two requires its own data crate, `icu_properties_data` and `icu_normalizer_data`, with a tilde requirement of its own, so the data stays 2.1.x, which is Unicode 17.0. |
| `icu_collections = "~2.1"`, `icu_locale_core = "~2.1"`, `icu_provider = "~2.1"` | Keep the ICU4X crates that the two above depend on at versions that build with Rust 1.83. |
| `idna = "1.1.0"`, `idna_adapter = "=1.2.1"` | `idna` accepts multiple adapter backends, including versions without the required Unicode data. Require the ICU4X adapter explicitly, including in downstream builds that do not use this repository's lockfile. Adapter 1.2.1 accepts ICU4X 2.1; 1.2.2 requires 2.2 or later. |
| `icu_casemap = "~2.1"` in `conformance/Cargo.toml` | The same data version for case folding, which only the RFC 5892 suite uses. |

A program that depends on the published crate resolves these requirements
without this repository's lock file. The CI job "Fresh dependency resolve"
does the same: it deletes `Cargo.lock`, resolves again, and runs the library
tests and the conformance suites, on stable and on Rust 1.83.

One more table of Unicode data is in use: the `unicode-bidi` crate, which
computes embedding levels for the bidirectional skeleton, has its own list of
paired brackets. Its Bidi_Class data is supplied by ICU4X. The
`unicode_version_lock` suite checks the bracket list against
`BidiBrackets.txt` 17.0.0.

A dependency that moved to another Unicode version would still compile. The
`unicode_version_lock` suite (section 9) and the `uts46_idna_test_v2` suite
(section 4) turn such a move into a failure. `confusable_domains::versions()`
returns the Unicode version, with the crate, dataset and format versions.

The library will move to a newer Unicode version when its minimum Rust
version allows a newer ICU4X. The new Unicode files are then pinned, the
dataset is rebuilt with a higher dataset version, and every count in this
document is established again.

## 4. UTS #46: `uts46_idna_test_v2`

**Under test:** `uts46::to_unicode`, `uts46::to_ascii` and their byte entry
points `to_unicode_bytes` and `to_ascii_bytes`: the ToUnicode and ToASCII
operations of UTS #46 with Transitional_Processing off and with
UseSTD3ASCIIRules, CheckHyphens, CheckBidi and CheckJoiners on. ToASCII also
verifies DNS lengths.

**Input:** `IdnaTestV2.txt`, Unicode 17.0.0. The suite checks that the first
line is `# IdnaTestV2.txt` and that the file has exactly one `# Version:`
line, which reads `# Version: 17.0.0`.

**How the file is read.** As its header says: a hash mark starts a comment;
columns are separated by semicolons; spaces and tabs around a column are
ignored. Column 1 is the source. Column 2 is the toUnicode value, and blank
means the source. Column 3 is the toUnicode status, and blank means no error.
Column 4 is the toAsciiN value, and blank means the toUnicode value. Column 5
is the toAsciiN status; blank means the toUnicode status, and `[]` means no
error. `""` is the empty string. `\uXXXX` and `\x{XXXX}` are escaped
characters. Columns 6 and 7 are for transitional processing, which the
library does not have; they are checked for form and not used.

Where the header is silent, the reader decides: a blank source is an error; a
backslash that starts neither escape is an error; a `\u` high surrogate
followed at once by a `\u` low surrogate is one character; any other
surrogate stays in the string as a surrogate.

**Procedure.** For each of the tests, in file order:

1. The source is turned into bytes. A source that is well-formed gives its
   UTF-8 form. A source with an unpaired surrogate gives bytes that are not
   UTF-8 at the place of the surrogate.
2. The bytes go through `to_unicode_bytes` and through `to_ascii_bytes`.
3. **ToUnicode is compared with columns 2 and 3 independently.** The result
   must be an error if and only if column 3 lists status codes. The string
   must match column 2 on every row. On success the match must be exact. On
   error, U+FFFD in the **actual** string may stand for one character, not a
   substring. U+FFFD in the expected string is literal. An unpaired surrogate
   is compared in the byte API's lossy UTF-8 representation: each of its
   three bytes is ill-formed on its own, so all three U+FFFDs must be present.
4. **ToASCII is compared with columns 4 and 5.** The result must be an error
   if and only if column 5 lists status codes. Only success returns a string,
   which must equal column 4 exactly.
5. **The kind of error is compared with the status codes.** ToUnicode must
   give `EmptyLabel` exactly when the only status code is `X4_2`. ToASCII
   must give `DnsLength` exactly when the only status codes are `A4_1` and
   `A4_2`. For a source that is not UTF-8 both must give `IllFormedUtf8`.
   Every other expected error must be `Processing`.
6. If the source is UTF-8, it also goes through `to_unicode` and `to_ascii`
   as a `str`, and the results must equal those of step 2.
7. The `idna` crate is called directly with the same settings, and with its
   own DNS length verification. Its ToUnicode may miss an expected error only
   where the only status code is `X4_2`, and the library must report
   `EmptyLabel` there. If its ToUnicode string fails the comparison in
   step 3, the row must expect an error and the library's string must pass.
   In every other respect the two must agree: the same ToUnicode string,
   the same ToUnicode verdict, the same ToASCII result.

The suite does not compare the status codes one by one: the file's header
says "Implementations need only record that there is an error".

**Skipped lines:** none. All 6,391 tests are run. The two tests whose source
has an unpaired surrogate, on lines 548 and 549, are not skipped either: the
header allows an implementation that cannot take ill-formed input to skip
them, and this suite feeds them as bytes and requires that they are rejected.

**Expected counts.**

| What | Count |
|---|---|
| Tests in the file | 6,391 |
| ToUnicode: tests that expect an error / success | 5,730 / 661 |
| ToASCII: tests that expect an error / a value | 5,842 / 549 |
| ToUnicode failures | 0 |
| ToASCII failures | 0 |
| ToUnicode strings matching column 2 | 6,391 |
| ... of which on rows that expect an error | 5,730 |
| ToASCII values equal to column 4 | 549 |
| Sources that are not UTF-8, both rejected as `IllFormedUtf8` | 2, on lines 548 and 549 |
| Sources also run as `str`, with the same results | 6,389 |
| Errors of a kind other than the status codes call for | 0 |
| ToUnicode errors by kind: `Processing` / `EmptyLabel` / `IllFormedUtf8` / `DnsLength` | 5,678 / 50 / 2 / 0 |
| ToASCII errors by kind: `Processing` / `DnsLength` / `IllFormedUtf8` / `EmptyLabel` | 5,678 / 162 / 2 / 0 |
| ToUnicode tests on which the `idna` crate alone misses the expected error | 50 |
| ToUnicode error rows on which the `idna` crate alone misses column 2 | 127 |
| Other differences between the library and the `idna` crate | 0 |

The 50 verdicts differ because the library reports an empty name or an empty
label other than a single root label at the end. The 127 strings differ on
invalid Punycode labels. Mapping and normalization precede decoding; the
decoded label is checked, not mapped again. For example, `xn--u-ccb` decodes
to `u` followed by U+0308, which fails the NFC check. `xn--ascii-` decodes
to `ascii`, which fails the non-ASCII requirement. Both still return the
decoded string with an error.

```text
CONFORMANCE uts46_idna_test_v2
unicode_version=17.0.0
lines=6391
to_unicode_expect_error=5730
to_unicode_expect_success=661
to_unicode_values_matched=6391
to_unicode_error_values_matched=5730
to_unicode_failures=0
to_ascii_expect_error=5842
to_ascii_expect_value=549
to_ascii_failures=0
ill_formed_sources_rejected=2
sources_also_run_as_str=6389
entry_point_mismatches=0
error_kind_mismatches=0
to_unicode_processing_errors=5678
to_unicode_empty_label_errors=50
to_ascii_processing_errors=5678
to_ascii_dns_length_errors=162
idna_crate_alone_to_unicode_misses=50
idna_crate_alone_to_unicode_value_misses=127
other_differences_from_idna_crate=0
```

## 5. Strict IDNA2008: `idna2008_strict_subset`

### The strict profile

**Under test:** `idna2008::validate` and `idna2008::validate_bytes`. The
profile is the one RFC 5891 section 4 gives for registration, with every test
on and nothing mapped:

- **Normalization.** A label must be in Normalization Form C (RFC 5891
  section 4.1).
- **Categories.** No character may be DISALLOWED or UNASSIGNED under RFC 5892
  (section 4.2.2). The category of each character comes from the dataset.
  One part of it is also checked in code: of ASCII, only the lower-case
  letters, the digits and the hyphen can be in a label, which is the LDH
  category of RFC 5892 section 2.5. The dataset compiled into the library
  says the same, so the check changes nothing there; it is what keeps the
  ASCII form of a valid name to those characters when `validate_with` is
  given another dataset.
- **Hyphens.** No hyphen in both the third and the fourth position, none
  first, none last (section 4.2.3.1). Hyphens in the third and fourth
  position are allowed only in a valid A-label.
- **Leading combining mark.** A label must not begin with one (section
  4.2.3.2).
- **Contextual rules.** Every CONTEXTJ and every CONTEXTO character must
  satisfy its rule in RFC 5892 appendix A: all nine rules, the two for the
  joiners and the seven for the other characters (section 4.2.3.3).
- **Bidi.** The Bidi rule of RFC 5893, applied to every label of a name in
  which any label has a character of Bidi_Class R, AL or AN (section
  4.2.3.4).
- **A-labels.** A label that begins with `xn--` must decode with Punycode,
  decode to a valid U-label, and be exactly what that U-label encodes to
  (section 4.2.1).
- **Lengths.** A label is at most 63 bytes in its ASCII form, and a name at
  most 253.
- **No empty label and no root label.** An empty name, an empty label and a
  dot at the end are rejected.
- **No mapping.** Nothing is lower-cased, nothing is normalised, and no
  compatibility character is replaced. Upper-case ASCII is rejected, in
  A-labels too.
- **Well-formed input.** Input that is not UTF-8 is rejected.

Labels are separated by U+002E FULL STOP and by nothing else. The module
documentation of `idna2008` gives the order in which the rules are applied
and the error for each.

### The suite

**Input:** `IdnaTestV2.txt` and `IdnaMappingTable.txt`, both Unicode 17.0.0.
The header of the test file is checked as in section 4, and the test file is
read by the same reader. The mapping table must begin with the line
`# IdnaMappingTable.txt` and state its version in one line,
`# Version: 17.0.0`; the markers differ between Unicode versions, so the
table of another version would skip other tests.

`IdnaTestV2.txt` tests UTS #46, which is more lenient than IDNA2008: it maps
characters, and it accepts characters that IDNA2008 excludes. Its header says
how a stricter implementation is to use it:

> an implementation conformant to IDNA2008 would skip any line in this test
> file that contained a character in the toUnicode field that has the IDNA2008
> Status value NV8 or XV8 in IdnaMappingTable.txt.

UTS #46 section 8.2 adds that such an implementation "would disallow the
input for lines marked with NV8".

**The rule for skipped lines.** A test is **skipped** if its toUnicode value,
column 2 with a blank read as the source, contains at least one code point
whose line in `IdnaMappingTable.txt` has `NV8` or `XV8` in its fourth field.
Every other test is **kept**. The marker reader refuses a mapping table that
does not cover U+0000 to U+10FFFF in order without a gap, or that has a marker
on a line whose status is not `valid`.

A skipped test is still run. Skipping only means that the file's expected
values do not apply to it; what must happen instead is stated in step 3.

**Procedure.**

1. Every test is read and put with the skipped or with the kept tests.
2. A kept test is judged by its toAsciiN status, column 5, which is the
   status of ToASCII with every check of UTS #46 on.
   - If that status lists an error, the **source** is validated and must be
     rejected. A source with an unpaired surrogate goes in as bytes.
   - If it lists none, the **toUnicode value** is validated. It must be
     accepted; its Unicode form must be itself; its ASCII form must equal
     the toAsciiN value. Then the **toAsciiN value** is validated. It must
     be accepted; its ASCII form must be itself; its Unicode form must equal
     the toUnicode value. So each form converts to the other.

     The toUnicode value is used, not the source, because the source may
     need the mapping that UTS #46 applies and this validator does not. The
     source is validated as well, to count how many are valid as written; a
     source that is valid must give the same two forms.
3. For a skipped test, the source and the toUnicode value are both
   validated, and both must be rejected.
4. Every string that is UTF-8 is validated through `validate` and through
   `validate_bytes`, and the two must agree.

**Expected counts.**

| What | Count |
|---|---|
| Tests in the file | 6,391 |
| Skipped | 3,025 |
| Kept | 3,366 |
| Kept tests that expect an error | 2,977 |
| ... whose source is rejected | 2,977 |
| Kept tests that expect a value | 389 |
| ... accepted in both forms | 389 |
| ... with each form converting to the other | 389 |
| Differences | 0 |
| Skipped tests rejected, by source and by toUnicode value | 3,025 |
| Code points marked NV8 or XV8 | 9,733 |
| ... that are DISALLOWED in the dataset | 9,733 |
| Sources that are not UTF-8, rejected as `IllFormedUtf8` | 2, on lines 548 and 549 |
| Strings on which `validate` and `validate_bytes` differ | 0 |
| Of the 389 sources that expect a value: valid as written | 203 |
| ... rejected because they need mapping | 186 |

The last two rows measure what "no mapping" means on this file. The row
before them explains why no skipped test can be accepted: every marked code
point is DISALLOWED, so a string that holds one is rejected for it, if for
nothing else.

The suite also records which rule rejects each of the 2,977 sources: the
first rule the source breaks, in the order the validator applies them. Those
numbers are in the block below under `rejected_by_…`. The test file does not
state them: which of several broken rules comes first is this validator's
own order. So the code of the suite asserts only that they add up to 2,977.
They are pinned all the same, as every recorded count is: the suite fails
unless each one equals its value in the block below. A change in the order
of the validator's checks therefore fails the suite until the block is
brought up to date, which makes such a change visible.

They show how thinly this file exercises some rules. One source is rejected
by a CONTEXTO rule; the header of the file says "The CONTEXTO tests are
optional for client software, and not tested here". Those rules, and the
others, are tested rule by rule against the text of the RFCs in the unit
tests of the `idna2008` module.

```text
CONFORMANCE idna2008_strict_subset
unicode_version=17.0.0
lines=6391
skipped=3025
kept=3366
kept_expect_error=2977
kept_expect_error_rejected=2977
kept_expect_valid=389
kept_expect_valid_accepted=389
kept_expect_valid_a_labels_match=389
differences=0
skipped_rejected=3025
marked_code_points=9733
ill_formed_sources_rejected=2
entry_point_mismatches=0
expect_valid_sources_valid_as_written=203
expect_valid_sources_that_need_mapping=186
rejected_by_disallowed=1248
rejected_by_unassigned=785
rejected_by_not_nfc=178
rejected_by_leading_combining_mark=207
rejected_by_leading_hyphen=85
rejected_by_trailing_hyphen=64
rejected_by_hyphens_in_third_and_fourth=10
rejected_by_contextj_rule=202
rejected_by_contexto_rule=1
rejected_by_bidi_rule=78
rejected_by_empty_name=1
rejected_by_empty_label=64
rejected_by_root_label=31
rejected_by_label_too_long=11
rejected_by_name_too_long=5
rejected_by_invalid_punycode=2
rejected_by_a_label_ascii_only=3
rejected_by_a_label_not_canonical=0
rejected_by_ill_formed_utf8=2
```

## 6. RFC 5892, code point by code point: `rfc5892_derived_property`

**Under test:** `Dataset::idna2008_category`, for the dataset compiled into
the library: the IDNA derived property of RFC 5892, which is PVALID,
CONTEXTJ, CONTEXTO, DISALLOWED or UNASSIGNED.

### Which IANA tables exist

RFC 5892 defines the property by an algorithm over Unicode properties, so it
can be computed for any Unicode version. IANA maintains tables of the result
for some versions. It has tables for Unicode 5.2.0, 6.0.0, 6.1.0, 6.2.0,
6.3.0, 7.0.0, 8.0.0, 9.0.0, 10.0.0, 11.0.0 and 12.0.0. The table for 12.0.0
is the newest: IANA has none for Unicode 13.0.0 or later, and so none for
17.0.0. IANA states that its tables are a convenience and are not normative;
the algorithm is.

This repository pins three of them: 6.3.0, 11.0.0 and 12.0.0. Each is the
file `idna-tables-properties.csv` of its registry, kept with its CR LF line
ends. The 6.3.0 file has three columns, `Codepoint`, `Property` and
`Description`. The other two have four: a `Status` column comes before
`Description`, and it is empty in every row.

For Unicode 17.0.0 the published table is `Idna2008.txt`, the file of
derived property values that the Unicode Consortium publishes with each
version.

### How the check is made

The suite compares the library's category with **two Unicode 17.0.0
references** for every code point from U+0000 to U+10FFFF. Neither
comparison skips UNASSIGNED code points or surrogates.

1. **`Idna2008.txt` 17.0.0.** This is the same file the dataset build
   uses. The suite checks that its first line is `# Idna2008-17.0.0.txt`
   and parses the ranges and property names independently. It rejects a
   gap, an overlap or a file that stops before U+10FFFF.

2. **A derivation from the RFC.** The ten categories of RFC 5892 section 2
   and the algorithm of section 3 are written out in the test file, over
   Unicode 17.0 properties from ICU4X:

   | Category of section 2 | How it is computed |
   |---|---|
   | LetterDigits (A) | General_Category is Ll, Lu, Lo, Nd, Lm, Mn or Mc |
   | Unstable (B) | `toNFKC(toCaseFold(toNFKC(cp)))` is not `cp`, with ICU4X's NFKC and its full case folding. A surrogate is not a character and counts as stable. |
   | IgnorableProperties (C) | Default_Ignorable_Code_Point, White_Space or Noncharacter_Code_Point |
   | IgnorableBlocks (D) | The blocks Combining Diacritical Marks for Symbols, Musical Symbols and Ancient Greek Musical Notation: U+20D0 to U+20FF, U+1D100 to U+1D1FF, U+1D200 to U+1D24F. ICU4X has no Block property, so the three ranges are written out. |
   | LDH (E) | U+002D, U+0030 to U+0039, U+0061 to U+007A |
   | Exceptions (F) | The 41 code points of section 2.6 with the values the RFC gives them, copied from its text: 6 PVALID, 25 CONTEXTO, 10 DISALLOWED |
   | BackwardCompatible (G) | The empty set, as in the RFC |
   | JoinControl (H) | Join_Control |
   | OldHangulJamo (I) | Hangul_Syllable_Type is L, V or T |
   | Unassigned (J) | General_Category is Cn and the code point is not a Noncharacter_Code_Point |

   The algorithm of section 3 tests them in this order and stops at the first
   that applies: Exceptions, BackwardCompatible, Unassigned (UNASSIGNED), LDH
   (PVALID), JoinControl (CONTEXTJ), Unstable, IgnorableProperties,
   IgnorableBlocks and OldHangulJamo (all DISALLOWED), LetterDigits (PVALID),
   and otherwise DISALLOWED. The derived value must equal the library's for
   every code point.

**Historical stability.** Each pinned IANA table must cover all 1,114,112
code points exactly once. Reading a code point is not the same as comparing
its category. The suite divides each table into two groups:

- **Assigned, compared:** PVALID, CONTEXTJ, CONTEXTO and DISALLOWED. This
  includes surrogates, which are DISALLOWED. Each value must equal the
  library's value for Unicode 17.0.0. An assigned code point must not
  revert to UNASSIGNED in a later pinned table, even if it has its original
  value again in 17.0.0.
- **UNASSIGNED, skipped in that table's comparison:** the older table
  cannot predict a later assignment. The suite counts these code points by
  their value in `Idna2008.txt` 17.0.0. Some remain UNASSIGNED; the rest
  have become PVALID or DISALLOWED. None became CONTEXTJ or CONTEXTO.

This checks stability across the four snapshots, not intermediate versions.
The same code point can be compared in more than one historical table.

**Expected counts.**

| What | Count |
|---|---|
| Code points compared with `Idna2008.txt` 17.0.0 | 1,114,112 |
| Code points compared with the independent RFC 5892 derivation | 1,114,112 |
| Surrogates in each of those comparisons | 2,048 |
| Differences in either comparison or any assigned IANA subset | 0 |
| Ranges in `Idna2008.txt` | 3,066 |
| `Idna2008.txt`: PVALID / CONTEXTJ / CONTEXTO | 143,208 / 2 / 25 |
| `Idna2008.txt`: DISALLOWED / UNASSIGNED | 156,213 / 814,664 |

Code points decided by each branch of the algorithm, in its order:

| Branch | Code points |
|---|---|
| Exceptions | 41 |
| BackwardCompatible | 0 |
| Unassigned | 814,664 |
| LDH | 37 |
| JoinControl | 2 |
| Unstable | 6,409 |
| IgnorableProperties | 477 |
| IgnorableBlocks | 315 |
| OldHangulJamo | 355 |
| LetterDigits | 143,165 |
| Otherwise | 148,647 |
| Total | 1,114,112 |

Size of each category of section 2, taken on its own. A category is larger
than the number its branch decides wherever an earlier branch takes some of
its members.

| Category | Code points |
|---|---|
| LetterDigits (A) | 148,941 |
| Unstable (B) | 6,411 |
| IgnorableProperties (C) | 4,265 |
| IgnorableBlocks (D) | 384 |
| LDH (E) | 37 |
| Exceptions (F) | 41 |
| BackwardCompatible (G) | 0 |
| JoinControl (H) | 2 |
| OldHangulJamo (I) | 357 |
| Unassigned (J) | 814,664 |

The IANA tables:

| | 6.3.0 | 11.0.0 | 12.0.0 |
|---|---|---|---|
| Columns | 3 | 4 | 4 |
| Rows after the header | 2,470 | 2,837 | 2,869 |
| PVALID | 97,946 | 122,734 | 123,006 |
| CONTEXTJ | 2 | 2 | 2 |
| CONTEXTO | 25 | 25 | 25 |
| DISALLOWED | 151,796 | 154,260 | 154,542 |
| Assigned, compared with the library | 249,769 | 277,021 | 277,575 |
| Differences among those compared | 0 | 0 | 0 |
| UNASSIGNED, not compared | 864,343 | 837,091 | 836,537 |
| Of those, still UNASSIGNED in 17.0.0 | 814,664 | 814,664 | 814,664 |
| Of those, assigned by 17.0.0 | 49,679 | 22,427 | 21,873 |
| ... now PVALID | 45,262 | 20,474 | 20,202 |
| ... now DISALLOWED | 4,417 | 1,953 | 1,671 |

In each column, `assigned_compared` plus `unassigned_skipped` is 1,114,112.
The skipped count is `still_unassigned` plus `assigned_since`. The latter
is the sum of `unassigned_to_pvalid` and `unassigned_to_disallowed`.

```text
CONFORMANCE rfc5892_derived_property
unicode_version=17.0.0
code_points=1114112
surrogates=2048
idna2008_txt_compared=1114112
idna2008_txt_differences=0
rfc5892_derivation_compared=1114112
rfc5892_derivation_differences=0
differences=0
idna2008_txt_ranges=3066
decided_by_exceptions=41
decided_by_backward_compatible=0
decided_by_unassigned=814664
decided_by_ldh=37
decided_by_join_control=2
decided_by_unstable=6409
decided_by_ignorable_properties=477
decided_by_ignorable_blocks=315
decided_by_old_hangul_jamo=355
decided_by_letter_digits=143165
decided_by_otherwise=148647
letter_digits=148941
unstable=6411
ignorable_properties=4265
ignorable_blocks=384
ldh=37
exceptions=41
backward_compatible=0
join_control=2
old_hangul_jamo=357
unassigned=814664
iana_6.3.0_rows=2470
iana_6.3.0_assigned_compared=249769
iana_6.3.0_assigned_differences=0
iana_6.3.0_unassigned_skipped=864343
iana_6.3.0_still_unassigned=814664
iana_6.3.0_assigned_since=49679
iana_6.3.0_unassigned_to_pvalid=45262
iana_6.3.0_unassigned_to_disallowed=4417
iana_11.0.0_rows=2837
iana_11.0.0_assigned_compared=277021
iana_11.0.0_assigned_differences=0
iana_11.0.0_unassigned_skipped=837091
iana_11.0.0_still_unassigned=814664
iana_11.0.0_assigned_since=22427
iana_11.0.0_unassigned_to_pvalid=20474
iana_11.0.0_unassigned_to_disallowed=1953
iana_12.0.0_rows=2869
iana_12.0.0_assigned_compared=277575
iana_12.0.0_assigned_differences=0
iana_12.0.0_unassigned_skipped=836537
iana_12.0.0_still_unassigned=814664
iana_12.0.0_assigned_since=21873
iana_12.0.0_unassigned_to_pvalid=20202
iana_12.0.0_unassigned_to_disallowed=1671
```

## 7. RFC 3492: `rfc3492_punycode_samples`

**Under test:** `punycode::encode` and `punycode::decode`, the raw codec. No
`xn--` prefix is involved.

**Input:** the 19 sample strings of RFC 3492 section 7.1, samples (A) to (S).
They are written in the test file as the RFC prints them: the code points in
the RFC's `u+XXXX` notation, line for line, and the string after `Punycode:`.
The one change is in sample (H), whose Punycode string the RFC breaks over two
lines with a backslash; in the test file it is one string.

**Procedure.** For each sample:

1. `decode` of the Punycode string must give exactly the sample's code
   points.
2. `encode` of the code points must give the Punycode string, compared
   without regard to the case of ASCII letters.

**Why case is ignored in step 2.** RFC 3492 appendix A describes a
mixed-case annotation: the case of a letter in the Punycode string may
suggest that a character be shown in upper case. The samples mark the code
points concerned by writing them with an upper-case `U+`. All but one of
those are upper-case ASCII letters, which are copied as they are, so the
annotation changes nothing. The other is the first code point of sample (I),
`U+043F`, and the printed Punycode string of (I) is the only one with an
upper-case digit: the `D` in `b1abfaaepdrnnbgefbaDotcwatmq2g4l`. The
annotation does not change what a string decodes to, and the codec does not
write it. So for (I) `encode` gives `b1abfaaepdrnnbgefbadotcwatmq2g4l`. The
suite asserts exactly this: which sample differs, and in what.

**Skipped lines:** none. All 19 samples are decoded and encoded.

**Expected counts.**

| What | Count |
|---|---|
| Samples, lettered A to S | 19 |
| Samples that decode exactly | 19 |
| Samples that encode to the printed string byte for byte | 18 |
| Samples that encode to it but for ASCII case | 1, sample (I) |
| Failures | 0 |
| Code points in the 19 samples | 355 |
| ... written with an upper-case `U+` | 24 |
| ... of those, not ASCII | 1: `U+043F` in sample (I) |

The last three rows check the transcription of the samples.

```text
CONFORMANCE rfc3492_punycode_samples
samples=19
code_points=355
decode_exact=19
encode_exact=18
encode_differs_in_ascii_case_only=1
failures=0
```

## 8. UTS #39 skeletons: `uts39_skeleton`

**Under test:** `skeleton::internal_skeleton`, `skeleton::bidi_skeleton` and
`skeleton::skeleton`, with the dataset compiled into the library.

**Input:**

- `confusables.txt`, Unicode 17.0.0. The suite checks that the file has the
  line `# Version: 17.0.0`, and reads it with a reader of its own. Each data
  line is a source code point, a target sequence and the type `MA`.
- The examples of UTS #39 revision 32, sections 4 and 4.1, written out as
  code points.
- The four vectors of
  [ICU's `testBidiSkeleton`](https://github.com/unicode-org/icu/blob/13890ca760464d6e05b2d59c1593cbdaf524807e/icu4c/source/test/intltest/itspoof.cpp#L234),
  written out as code points. The same revision contains
  [`testConfData`](https://github.com/unicode-org/icu/blob/13890ca760464d6e05b2d59c1593cbdaf524807e/icu4c/source/test/intltest/itspoof.cpp#L406).

### Every mapping, by ICU's method

The method is that of ICU's own test of its confusables data,
`testConfData`.

**The rule for skipped lines.** For each mapping, in this order:

1. If the source is not in Normalization Form D, the mapping is skipped. The
   skeleton decomposes its input first, so it never looks that source up.
2. Otherwise, if the source has the property Default_Ignorable_Code_Point,
   the mapping is skipped. The skeleton removes such a character.

Normalization Form D and the property come from ICU4X.

**Procedure.** For every mapping that is not skipped,
`internal_skeleton(source)` must equal the target in Normalization Form D.
For the same mappings, `skeleton(source)` must equal
`internal_skeleton(source)`, with the shortcut that skips the reordering and
without it: a single character is displayed as it is stored.

For the skipped mappings the same equation is evaluated and the ones that
would fail are counted, to show that the skips are needed.

| What | Count |
|---|---|
| Mappings in the file | 6,565 |
| Distinct sources | 6,565 |
| Skipped: the source is not in Normalization Form D | 1,065 |
| Skipped: the source is default ignorable | 1 |
| Checked | 5,499 |
| Failures among the checked | 0 |
| Skipped mappings that do not satisfy the equation | 28 |
| Checked sources for which `skeleton` differs from `internal_skeleton` | 0 |
| Checked sources whose Bidi_Class is R, AL, AN, RLE, RLO or RLI, so that `skeleton` runs the reordering | 1,006 |

### The examples of UTS #39 section 4

Each is asserted with its exact value.

- **The prototype example.** U+0153 has the prototype `oe`; `o` and `e` have
  none; the internal skeleton of U+0153 is `oe`.
- **The worked example of the bidirectional skeleton.** The two strings are
  S1 = U+0041 U+0031 U+003C U+05E9 U+05C2 and S2 = U+0391 U+05E9 U+05BA
  U+003E U+0031. For each, in a left-to-right context, the suite asserts the
  reordered sequence R, the sequence R′ after rule L3, the sequence R″ after
  rule L4, and the skeleton, which is U+0041 U+006C U+003C U+05E9 U+0307 for
  both. That is eight sequences. S1 and S2 have equal skeletons in a
  left-to-right context and unequal ones in a right-to-left context.
- **The definition of the plain skeleton**, skeleton(X) = bidiSkeleton(LTR,
  X). Every string of the section begins with a left-to-right letter, so the
  examples alone would also pass if `skeleton` took its direction from the
  first strong character. The suite adds one string of its own, U+05D0
  U+0028, a Hebrew letter and a left parenthesis. Its skeleton must be
  U+05D0 U+0028, which is its bidirectional skeleton in a left-to-right
  context; in a right-to-left context and by first strong the bidirectional
  skeleton must be U+0029 U+05D0.
- **The four pairs of confusable strings**, as equal skeletons: `ljeto` with
  its first two letters as U+01C9; `paypal` with U+0430 twice; `scope` in
  Cyrillic letters; and `circle` in Cyrillic letters, from section 4.1.
- **The two data lines** the section quotes: U+0441 and U+2CA5, each with the
  target `c`. Each must be in the file, be the dataset's prototype, and give
  the skeleton `c`.

### ICU's vectors for the bidirectional skeleton

| String | Direction | Expected skeleton |
|---|---|---|
| S1 | left to right | U+0041 U+006C U+003C U+05E9 U+0307 |
| S2 | left to right | U+0041 U+006C U+003C U+05E9 U+0307 |
| S1 | right to left | U+05E9 U+0307 U+003E U+0041 U+006C |
| S2 | right to left | U+006C U+003C U+05E9 U+0307 U+0041 |

Each must hold with the shortcut and without it.

Separate regression tests cover nearest-strong lookup across isolates (N0)
and the 63-opening limit (BD16). The published `unicode-bidi` 0.3.18 predates
the upstream fixes for [backward traversal](https://github.com/servo/unicode-bidi/commit/1743dcf9894c7d8f59e449961a6ac860cc570f3d)
and [stack overflow](https://github.com/servo/unicode-bidi/commit/410b31ebb74b3d6b29da03bbcbde0b608de0b1f4).
For those cases the library resolves the enclosing text without the contents
of child isolates and disables pairing in overflowing sequences. Original
characters are retained for reordering and mirroring. These checks do not
claim exhaustive UAX #9 conformance.

### Where the internal skeleton is not idempotent

The final NFD step can introduce a character mapped on a second pass. For
the internal skeleton with 17.0.0 data this happens for exactly 13 individual
code points: U+01C4, U+01C5, U+01C6,
U+048B, U+321D, U+FBA4, U+FBA5, U+FBB0, U+FBB1, U+FE81, U+FE82, U+FEF5 and
U+FEF6. The suite takes the internal skeleton of every character twice and
asserts that the result changes for these 13 and for no other, among the
6,565 mapped code points and among all 1,112,064 scalar values.
This is not a count for the public left-to-right or bidirectional skeleton:
reapplying the display algorithm can reorder even an unchanged prototype.

```text
CONFORMANCE uts39_skeleton
unicode_version=17.0.0
mappings=6565
skipped_source_not_nfd=1065
skipped_source_default_ignorable=1
checked=5499
failures=0
skipped_mappings_that_would_fail=28
plain_skeleton_differences=0
sources_that_are_reordered=1006
prototype_examples=1
worked_example_sequences=8
left_to_right_definition_strings=1
confusable_pairs=4
data_lines=2
icu_bidi_vectors=4
non_idempotent_code_points=13
scalar_values_checked_for_idempotence=1112064
```

## 9. The Unicode version lock: `unicode_version_lock`

**Under test:** that the three places character data comes from are all
Unicode 17.0.0: the ICU4X data, the dataset, and the bracket list inside
`unicode-bidi`.

**Input:** `BidiBrackets.txt`, Unicode 17.0.0. The suite checks that its
first line is `# BidiBrackets-17.0.0.txt`. Each data line is a code point,
the code point of its paired bracket, and `o` or `c`.

**Procedure.**

1. **The version string.** The dataset must state its Unicode version as
   `17.0.0`.
2. **General_Category against the dataset, for all 1,114,112 code points.**
   RFC 5892 section 2.10 defines UNASSIGNED as General_Category Cn and not
   Noncharacter_Code_Point. So the code points ICU4X reports as Cn, less the
   66 noncharacters, must be exactly the code points the dataset has as
   UNASSIGNED. The 66 noncharacters must be Cn in ICU4X, must have the
   property Noncharacter_Code_Point there, and must be DISALLOWED in the
   dataset. Every Unicode version assigns code points that the one before
   left unassigned, so data from two different versions cannot pass.
3. **The bracket pairs, for all 1,112,064 scalar values.** What
   `unicode-bidi` says about each character as a paired bracket must equal
   what the pinned file says. `unicode-bidi` reports the opening bracket of a
   pair in its canonical form; the suite takes that form from ICU4X's
   canonical decomposition.

**Skipped lines:** none.

**Expected counts.**

| What | Count |
|---|---|
| Code points compared | 1,114,112 |
| Noncharacters | 66 |
| UNASSIGNED in the dataset | 814,664 |
| General_Category Cn in ICU4X | 814,730 |
| Assigned in ICU4X and UNASSIGNED in the dataset | 0 |
| Unassigned in ICU4X and not UNASSIGNED in the dataset | 0 |
| Control codes (Cc) / surrogates (Cs) / private use (Co) | 65 / 2,048 / 137,468 |
| Graphic and format characters: what is left | 159,801 |
| Brackets in `BidiBrackets.txt` | 128 |
| Bracket pairs | 64 |
| Characters on which `unicode-bidi` and the file disagree | 0 |
| Opening brackets whose canonical form is another character | 1: U+2329, whose form is U+3008 |

The figure 159,801 is the number of characters the Unicode Standard gives for
version 17.0.

The normalisation and mapping data that the `idna` crate reads is locked by
the `uts46_idna_test_v2` suite, which passes on the 17.0.0 test file only
with 17.0.0 data.

```text
CONFORMANCE unicode_version_lock
unicode_version=17.0.0
code_points=1114112
icu4x_unassigned=814730
noncharacters=66
dataset_unassigned=814664
assigned_only_in_icu4x=0
assigned_only_in_dataset=0
graphic_and_format_characters=159801
bidi_brackets=128
bidi_bracket_pairs=64
bidi_bracket_mismatches=0
```

## 10. Three more checks

These are in `conformance/tests/` as well and record their counts in the same
way. They check the repository's own files, not conformance to a
specification.

### `dataset_matches_sources`

The dataset against the two files it is built from, read here by code that
shares nothing with the dataset writer or the library's parser.

1. `confusables.txt` has 6,565 mappings with 6,565 distinct sources. Each
   equals what `Dataset::prototype` returns, and the dataset maps exactly
   6,565 characters, so it has no mapping of its own.
2. For all 1,114,112 code points, of which 2,048 are surrogates,
   `Dataset::idna2008_category` equals `Idna2008.txt`, which has 3,066
   ranges. The file gives 143,208 code points as PVALID, 2 as CONTEXTJ, 25
   as CONTEXTO, 156,213 as DISALLOWED and 814,664 as UNASSIGNED.
3. Two builds of the dataset in one process give identical bytes, for the
   data file and for the manifest.
4. The committed data file and manifest are, byte for byte, a fresh build
   from the pinned sources, and the dataset compiled into the library equals
   that build.

```text
CONFORMANCE dataset_matches_sources
unicode_version=17.0.0
dataset_version=1
format_version=1
confusables_mappings=6565
prototype_mismatches=0
code_points=1114112
surrogates=2048
category_mismatches=0
idna2008_ranges=3066
pvalid=143208
contextj=2
contexto=25
disallowed=156213
unassigned=814664
builds_compared=2
data_file_bytes=146435
data_file_sha256=fb47d92e44478c48d84bf20dce93854fc42948e32b60ed724cde5f7046487417
manifest_sha256=de6626482ee686813489c1df2bb829dab2b9cc51e6337046c58d4d6c19793aea
```

### `legacy_baseline_table`

The code this library started from compared names through a hand-picked
table of 89 pairs, kept unchanged in `baseline/`. The library's `legacy`
module uses the UTS #39 skeleton in its place. This check measures what that
changes; `BASELINE.md` explains the numbers.

- The table has 89 pairs, each with a distinct non-ASCII source and an ASCII
  target.
- For 59 pairs, the source and the target have equal skeletons.
- For 24 more, UTS #46 maps the source to the target in lower case: 21
  full-width letters and the three full stops U+FF0E, U+3002 and U+FF61.
- The other 6 are an exact list: U+03B5, U+03C7, U+0131, U+1D00, U+029F and
  U+0280, each with the prototype the dataset gives it.

```text
CONFORMANCE legacy_baseline_table
unicode_version=17.0.0
pairs=89
equal_skeletons=59
mapped_by_uts46=24
mapped_full_width_letters=21
mapped_full_stops=3
not_in_unicode_data=6
```

### `crate_licence_files`

The published crate holds only the files of its own directory, so that
directory has copies of `LICENSE`, `NOTICE`, `LICENSES/CC-BY-4.0.txt` and
`LICENSES/Unicode-3.0.txt`. All four must match the root files byte for byte.
The crate's `LICENSES` directory must hold only those two texts. The Unicode
licence must also equal the one pinned at `data/sources/unicode/LICENSE.txt`.

```text
CONFORMANCE crate_licence_files
files=4
differences=0
```

## 11. Fuzzing

The fuzz workflow defines the following cadence. GitHub runs scheduled jobs
from the default branch, not from a pull request. Only a run with the
`schedule` event demonstrates that the timer fired.

- On every pull request, suitable as a required check: replay the committed corpus of every fuzz
  target. This is deterministic.
- On every pull request, informational only: 60 seconds of fuzzing per
  target. A crash here does not block the merge.
- Nightly, scheduled: 10 minutes per target, with the corpus cached per run
  (the cache key includes the run id, with a restore prefix) and any crash
  uploaded as an artifact.
- The nightly toolchain is pinned to a date, and `fuzz/Cargo.lock` is
  committed.

Repository rules determine whether the deterministic replay blocks a merge.

### The targets and what they assert

The fuzz targets are in `fuzz/`, a cargo-fuzz crate with a workspace of its
own. Each target asserts, for every input, that nothing panics, and these
properties besides:

| Target | Input | Properties |
|---|---|---|
| `dataset_parser` | a data file | A file that `Dataset::from_unverified` accepts is the one valid spelling of its content: a second reader in the target, which shares no code with the parser, checks every rule of the format on it again. The lookups return what the lines of the file say. `validate_with` and the skeleton functions do not panic with any dataset the parser accepts. |
| `dataset_signature` | a public key, the text of a signature file and a data file | A dataset that `Dataset::from_verified` returns is the dataset `from_unverified` parses from the same data: verifying adds a check and changes nothing else, so data that is not a dataset is never accepted with a signature. A key given as the two lines of a key file gives the result that its second line gives alone. |
| `punycode` | text | `decode(encode(x)) == x` whenever `encode(x)` succeeds, and an encoding is ASCII and within the length limit. `encode` fails only when the encoding would be above that limit. |
| `uts46` | a name, as bytes | An ASCII form is lower-case letters, digits, hyphens and dots, within the DNS length limits, and is its own ASCII form. A name with an ASCII form has a Unicode form without error, and each form converts to the other. A Unicode form without error is its own Unicode form. The byte entry points agree with the string ones. |
| `idna2008` | a name, as bytes | An accepted name validates again, from its ASCII form and from its Unicode form, to the same result. Nothing is mapped: each label of an accepted name is the label at the same place in one of the two forms. `validate_bytes` agrees with `validate`. |
| `skeleton` | text | `bidi_skeleton`, which may skip the reordering, equals the full path, which never skips it, in all three directions. The reordering loses no character and adds none. A skeleton is within the documented length bound. |

Fuzz properties must be theorems: statements that hold for every input, so
that a failure is always a bug. Examples that hold: `decode(encode(x)) == x`;
the fast-path skeleton equals the full-path skeleton; no panic on any input.
The first of these holds because the codec limits a Punycode form to 3,855
bytes. For a string of n characters the decoder's running index stays below
(0x10FFFF − 0x80) × n + n, which fits in 32 bits up to n = 3,855, and no
number of the encoder is larger. At 3,856 characters there are strings that
the encoder of the `idna` crate encodes and its decoder rejects, because the
decoder adds each number it reads to that index.
Examples that do not hold, and so are not fuzzed: `encode(decode(s)) == s`,
because more than one Punycode string decodes to the same text; and skeleton
idempotence, which fails even for the internal skeleton (section 8).

### How the workflow runs them

The workflow is `.github/workflows/fuzz.yml`. Its jobs call one script,
`fuzz/fuzz.sh`, which runs on a developer's machine in the same way;
`fuzz/README.md` gives the commands.

| Job | Runs | What it does |
|---|---|---|
| Replay the committed corpus | on every pull request and every push to `main` | `fuzz/fuzz.sh replay`: every file under `fuzz/corpus/<target>/` goes through its target, once. Nothing is generated. The job fails if a target has no corpus, if a file was not run, or if an input makes a target fail. |
| Fuzz each target for 60 seconds (informational) | on every pull request | `fuzz/fuzz.sh run 60`. Whatever fuzzing finds, the job passes. A failure is shown as a warning on the run and in the summary of the job, and the input that caused it is kept for 30 days as the artifact `fuzz-failures`. |
| Fuzz each target for 10 minutes | every night at 03:17 UTC, and when started by hand | `fuzz/fuzz.sh run 600`, starting from the corpus the nights before built up. That corpus is kept in a cache: the key holds the id of the run, so every run saves its own, and the prefix of the key restores the newest one. If a target fails, the input is kept for 90 days as the artifact `fuzz-failures`, and the job "The nightly run found no failure" fails the run. |
| Format and Clippy for the fuzz crate | on every pull request and every push to `main` | `cargo fmt --check` and `cargo clippy -D warnings` for the fuzz crate, which the CI workflow does not reach because the crate is outside the workspace. |

"Required" is a setting of the repository, not of the workflow: the replay
job is the one made to be a required check, and the 60-second job is made so
that it cannot fail a pull request.

The same in every job that fuzzes:

- The toolchain is `nightly-2026-12-06`, and the fuzzer is cargo-fuzz 0.13.2
  with its defaults: an optimised build with debug assertions, overflow
  checks and AddressSanitizer.
- The build uses the committed `fuzz/Cargo.lock`. The script stops before it
  builds anything if that file is not what the manifests resolve to, and a
  unit test of `xtask` fails if a package that this lock file and the
  workspace's both hold is at another version in one of them.
- In a timed run an input is at most 4,096 bytes, and an input that takes
  more than 60 seconds counts as a failure. When a target fails, the targets
  after it still get their full time.
- A timed run never writes to the committed corpus. What the fuzzer finds
  goes to a working directory, which `fuzz/fuzz.sh run` minimizes with
  libFuzzer's `-merge=1` after a clean run and which the nightly job keeps in
  its cache.

### The committed corpus

`fuzz/corpus/<target>/` holds the inputs each target starts from, which are
also the inputs the replay runs. `fuzz/fuzz.sh replay` fails if any target
has an empty corpus, if any file is not run, or if any input makes a target
fail. `fuzz/corpus/SHA256SUMS` lists every input with its SHA-256 digest,
and a unit test of `xtask` fails if an input is changed, lost or added
without the list saying so, or if a target has no input. `fuzz/README.md`
says how a new regression input is added.

### What fuzzing does not show

A timed run is a search with a time limit: that it found nothing is not a
proof. The properties say that nothing panics and that the library agrees
with itself and with what its documentation promises. So fuzzing cannot find
a rule that the library applies wrongly in a consistent way; that is what the
suites of sections 4 to 9 are for. For the same reason the signature target
does not assert that a signature is refused when it should be: it cannot
tell which of its inputs carry a signature that holds. The library's tests
on signed fixtures assert each refusal by name.

## 12. What the suites do not show

- A suite shows that the library agrees with a pinned file or with the text
  of a specification. It cannot show more than its input tests. The clearest
  case is section 5: `IdnaTestV2.txt` does not test the CONTEXTO rules, so
  the unit tests of the library carry them.
- A ToUnicode string returned with an error is for display only, not a usable
  name. The comparison in section 4 checks it against the file but does not
  prescribe which characters an implementation must replace with U+FFFD.
- The UTS #39 definition leaves details of the bidirectional skeleton open,
  and implementations settle them differently. The suite pins the cases
  UTS #39 and ICU give. The module documentation of `skeleton` lists the
  choices this library makes.
- The suites run on the dataset compiled into the library. A dataset loaded
  at run time is checked by its signature and by the parser, not by these
  suites.
