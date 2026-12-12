# confusable-domains

Detection of domain names that look like other domain names: IDN homographs
and confusable characters. A Rust library with a versioned dataset derived
from Unicode's own data files, and conformance suites that hold it to the
specifications.

Dataset 1 and its provenance manifest are signed separately. See the
[verification instructions](docs/verify.md) and [release key](KEYS.md).

## What the library does

An internationalised domain name can be written so that it looks like another
name: with a Cyrillic letter in the place of a Latin one, or with
right-to-left text that is displayed in another order than it is stored in.
The library has the pieces a program needs to look into such a name.

| Module | What it gives |
|---|---|
| `uts46` | ToUnicode and ToASCII of [UTS #46](https://www.unicode.org/reports/tr46/), non-transitional, with every check on: a name is mapped first and checked afterwards |
| `idna2008` | Strict IDNA2008 validation ([RFC 5890](https://www.rfc-editor.org/rfc/rfc5890) to [RFC 5893](https://www.rfc-editor.org/rfc/rfc5893)) with no mapping, and an error that names the rule a name breaks |
| `punycode` | The raw Punycode codec of [RFC 3492](https://www.rfc-editor.org/rfc/rfc3492) |
| `skeleton` | The skeletons of [UTS #39](https://www.unicode.org/reports/tr39/), including the bidirectional skeleton: equal for two strings that look alike |
| `dataset` | The dataset behind the others: a strict parser, the lookups, and verification of a minisign signature |
| `legacy` | Three checks carried over from [tirith](https://github.com/sheeki03/tirith), the program this library started from; see [BASELINE.md](BASELINE.md) |

`uts46` has every check of UTS #46 on. That is stricter than the
[WHATWG URL Standard](https://url.spec.whatwg.org/) that browsers follow,
which leaves out the STD3 ASCII rules, the hyphen checks and the DNS length
check. So an error from `uts46` does not mean that a browser refuses the
name: `a_b.example`, with an underscore, and `ab--cd.example`, with hyphens
in the third and fourth positions, are errors in `uts46` and hosts that the
URL Standard accepts.

`versions()` returns the crate version, the dataset version, the dataset
format version and the Unicode version of a build.

## Evidence, not a verdict

The library reports what it finds and decides nothing. It says what a name
decodes to, whether the name is valid and which rule it breaks, which
characters it holds, and whether it has the same skeleton as another name. It
never says that a name is malicious, and it never says that a name is safe.

The same evidence means different things in different places. Equal skeletons
show that Unicode's data lists two strings as look-alikes, not that one was
made to imitate the other. A label that mixes scripts is ordinary in
Japanese. A name that fails strict validation may still resolve. What to do
depends on what the caller knows and the library does not: which names
matter, and what a mistake costs in each direction.

So the library has no list of well-known names, no score and no threshold,
and it never touches the network.

## Example

```rust
use confusable_domains::dataset::Dataset;
use confusable_domains::{idna2008, legacy, uts46};

// A name as it was typed or pasted. The fifth character is U+0430,
// CYRILLIC SMALL LETTER A.
let input = "PAYP\u{430}L.com";

// The lenient reading of UTS #46: the name is mapped, here to lower case,
// and then checked.
let (name, mapped) = uts46::to_unicode(input);
assert_eq!(mapped, Ok(()));
assert_eq!(name, "payp\u{430}l.com");

// The strict reading of IDNA2008: the mapped name is valid, and this is its
// form in the DNS.
let valid = idna2008::validate(&name).unwrap();
assert_eq!(valid.ascii(), "xn--paypl-7ve.com");

// The skeleton of UTS #39: the name resembles one on a list the caller
// supplies.
let known = ["example.com", "paypal.com"];
let found = legacy::confusable_match(Dataset::embedded(), &name, &known).unwrap();
assert_eq!(found.known, "paypal.com");
assert_eq!(found.kind, legacy::MatchKind::Skeleton);
```

Nothing here says that the name is an attack. It says that the name is valid,
that it is not `paypal.com`, and that Unicode's data lists it as a look-alike
of `paypal.com`.

The library needs Rust 1.83 or newer. It has no Cargo features, no build
script and no `unsafe` code, and it does no input or output.

## Unicode version: 17.0.0

With the embedded dataset, Unicode-dependent results use Unicode 17.0.0.
Character properties and normalisation come from the ICU4X crates in version
2.1, whose data is Unicode 17.0, and the dataset is built from the Unicode
17.0.0 data files. The dependency requirements hold a build to that data,
also when dependencies are resolved afresh, and a conformance suite fails if
any source of character data is another version.

Unicode 18.0.0 is newer. The library stays on 17.0.0 because its minimum Rust
version is 1.83: ICU4X 2.1 is the newest release line that builds with it,
and the first line with Unicode 18.0 data, 2.4, needs Rust 1.88.
[docs/conformance.md](docs/conformance.md) has the whole reasoning.

## The dataset

The confusables map and the IDNA2008 categories come from one data file,
`crates/confusable-domains/data/confusable-domains-data-v1.txt`, which is
compiled into the crate: dataset version 1, format version 1, Unicode 17.0.0.
It has 6,565 confusable mappings from `confusables.txt` and the category of
every code point from `Idna2008.txt`, in 3,066 ranges, and no hand-made
entry. A manifest next to it records the digests of the sources and of the
data file and the licence of each part.

The data file is built from the pinned Unicode files and nothing else:

```sh
cargo run -p xtask -- verify-sources   # the pinned files have their recorded digests
cargo run -p xtask -- check-dataset    # the committed dataset is what they build
```

`Dataset::from_verified` loads a dataset at run time after checking its
minisign signature against a public key the caller passes in. Check its
Unicode version against `versions().unicode_version` and reject dataset
versions older than your minimum. The embedded dataset is verified once,
at first use, with the public key packaged in the crate.

## Conformance

The suites in `conformance/` run against pinned copies of the Unicode and
IANA files. Each is a hard pass or fail with exact counts.

| Suite | What it asserts |
|---|---|
| UTS #46 | All 6,391 non-transitional cases: both statuses, all ToUnicode results (including 5,730 error displays under the replacement-character rule) and successful ToASCII outputs |
| Strict IDNA2008 | The subset of `IdnaTestV2.txt` its header prescribes: 3,025 tests skipped and 3,366 kept; all 2,977 that expect an error are rejected, all 389 that expect a value are accepted with the expected A-labels, and all 3,025 skipped tests are rejected |
| RFC 5892 | All 1,114,112 code points against `Idna2008.txt` 17.0.0 and an independent derivation over ICU4X properties. Separate assigned-entry checks against IANA 6.3.0, 11.0.0 and 12.0.0, not a 17.0.0 IANA table |
| RFC 3492 | The 19 sample strings: all decode exactly; all encode to the printed string when ASCII case is ignored |
| UTS #39 | Of the 6,565 mappings of `confusables.txt` 17.0.0, 1,066 are skipped by ICU's method and the other 5,499 give the expected skeleton; the examples of UTS #39 section 4 and ICU's four bidirectional vectors |
| Unicode version lock | ICU4X's data, the dataset and the bracket table of `unicode-bidi` are all Unicode 17.0.0 |

```sh
cargo test --workspace --locked
```

runs them with the library's own tests.
[docs/conformance.md](docs/conformance.md) defines every suite: the input
file and its version, the procedure, the counts and the rule for each skipped
line. A suite fails if its counts are not the ones that document states.

After the suites have run, `cargo run -p xtask -- report` puts their counts
into one report, with the versions and the digest of the data file they
belong to. CI makes that report on every change, and the release workflow
attaches it to each release.

Six fuzz targets in `fuzz/` look for inputs the suites do not have: one for
the dataset parser, one for the signature check, one for Punycode, one for
UTS #46, one for strict validation and one for the skeletons. CI replays
their committed corpus on pull requests. The workflow schedules longer runs
at 03:17 UTC once it is on the default branch. See section 11 of
[docs/conformance.md](docs/conformance.md).

## Documents

| Document | What it is |
|---|---|
| [docs/conformance.md](docs/conformance.md) | How each conformance suite is run and what it asserts; why Unicode 17.0.0; the strict IDNA2008 profile; how fuzzing is run |
| [docs/dataset-format.md](docs/dataset-format.md) | The data file format and the manifest, complete enough to write a second reader |
| [docs/verify.md](docs/verify.md) | How a dataset release is verified, with minisign and with the library |
| [KEYS.md](KEYS.md) | Public signing key, fingerprint and rotation procedure |
| [fuzz/README.md](fuzz/README.md) | The fuzz targets: what each asserts, how to run them, and how their corpus is made |
| [crates/confusable-domains/README.md](crates/confusable-domains/README.md) | The page for users of the crate |
| [CHANGELOG.md](CHANGELOG.md) | What changed |
| [BASELINE.md](BASELINE.md) | The code this repository started from, and where each of its functions is now |
| [AUTHORSHIP.md](AUTHORSHIP.md) | Who wrote the baseline, and how work after it is done |
| [data/SOURCES.md](data/SOURCES.md) | The pinned Unicode and IANA files and where each was published |
| [SECURITY.md](SECURITY.md) | How to report a vulnerability |

## The repository

| Path | What it holds |
|---|---|
| `crates/confusable-domains/` | The library, with the dataset in `data/` |
| `conformance/` | The conformance suites. Not published |
| `xtask/` | Maintenance commands: source verification, the dataset build, the conformance report and the checks before a release. Not published |
| `fuzz/` | The fuzz targets and the corpus they start from. Outside the workspace: fuzzing needs a nightly toolchain. Not published |
| `data/sources/` | Pinned Unicode 17.0.0 and IANA files, with `SHA256SUMS` |
| `docs/` | Documentation |
| `baseline/` | The imported tirith code, unchanged. For reference; it is not compiled |
| `tools/sig-fixtures/` | The one-off generator of the signature test fixtures |

## Licence

Code: AGPL-3.0-only ([LICENSE](LICENSE)). The dataset is derived from Unicode
data files and is under the Unicode License v3. Documentation is under CC BY
4.0. [LICENSING.md](LICENSING.md) has the licence of every path, and
[NOTICE](NOTICE) lists the third-party material.
