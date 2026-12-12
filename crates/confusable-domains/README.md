# confusable-domains

Detection of domain names that look like other domain names: IDN homographs
and confusable characters. A Rust library with a versioned dataset derived
from Unicode's own data files.

The library gives evidence, never a verdict. It reports what a name decodes
to, whether it is valid and which rule it breaks, which characters it holds
and which other names it resembles. What to do about it is the caller's
decision.

The crate includes dataset 1, its provenance manifest, both detached
signatures and the public verification key.

## What it does

| Module | What it gives |
|---|---|
| `uts46` | ToUnicode and ToASCII of [UTS #46](https://www.unicode.org/reports/tr46/), non-transitional, with every check on: a name is mapped first and checked afterwards |
| `idna2008` | Strict IDNA2008 validation ([RFC 5890](https://www.rfc-editor.org/rfc/rfc5890) to [RFC 5893](https://www.rfc-editor.org/rfc/rfc5893)) with no mapping, and an error that names the rule a name breaks |
| `punycode` | The raw Punycode codec of [RFC 3492](https://www.rfc-editor.org/rfc/rfc3492) |
| `skeleton` | The skeletons of [UTS #39](https://www.unicode.org/reports/tr39/), including the bidirectional skeleton |
| `dataset` | The dataset: a strict parser, the lookups, and verification of a minisign signature |
| `legacy` | Three checks carried over from tirith, the program this library started from |

`uts46` has every check of UTS #46 on. That is stricter than the
[WHATWG URL Standard](https://url.spec.whatwg.org/) that browsers follow,
which leaves out the STD3 ASCII rules, the hyphen checks and the DNS length
check. So an error from `uts46` does not mean that a browser refuses the
name: `a_b.example`, with an underscore, and `ab--cd.example`, with hyphens
in the third and fourth positions, are errors in `uts46` and hosts that the
URL Standard accepts.

`versions()` returns the crate version, the dataset version, the dataset
format version and the Unicode version of a build.

## Example

```rust
use confusable_domains::dataset::Dataset;
use confusable_domains::{idna2008, legacy, skeleton, uts46};

// A name as it was typed or pasted. The fifth character is U+0430,
// CYRILLIC SMALL LETTER A.
let input = "PAYP\u{430}L.com";

// 1. The lenient reading: the name is mapped, here to lower case, and then
//    checked.
let (name, mapped) = uts46::to_unicode(input);
assert_eq!(mapped, Ok(()));
assert_eq!(name, "payp\u{430}l.com");

// 2. The strict reading: the mapped name is valid IDNA2008, and this is
//    its form in the DNS.
let valid = idna2008::validate(&name).unwrap();
assert_eq!(valid.ascii(), "xn--paypl-7ve.com");

// 3. What it looks like. The first label has the skeleton of "paypal"...
let dataset = Dataset::embedded();
assert_eq!(
    skeleton::skeleton(dataset, "payp\u{430}l"),
    skeleton::skeleton(dataset, "paypal")
);
// ...so the name resembles one on a list the caller supplies.
let known = ["example.com", "paypal.com"];
let found = legacy::confusable_match(dataset, &name, &known).unwrap();
assert_eq!(found.known, "paypal.com");
assert_eq!(found.kind, legacy::MatchKind::Skeleton);

// The versions these results belong to.
let versions = confusable_domains::versions();
assert_eq!(versions.unicode_version, "17.0.0");
assert_eq!(versions.dataset_version, 1);
```

## Evidence, not a verdict

Nothing in the example says that the name is an attack. It says that the
name is valid, that it is not `paypal.com`, and that Unicode's data lists it
as a look-alike of `paypal.com`.

The same evidence means different things in different places. Equal skeletons
show that two strings are listed as look-alikes, not that one was made to
imitate the other. A label that mixes scripts is ordinary in Japanese. A name
that fails strict validation may still resolve. So the library has no list of
well-known names, no score and no threshold, and it never touches the
network.

## One Unicode version: 17.0.0

With the embedded dataset, Unicode-dependent results use Unicode 17.0.0.
Character properties and normalisation come from the ICU4X crates in version
2.1, whose data is Unicode 17.0, and the dataset is built from the Unicode
17.0.0 data files. The dependency requirements hold a build to that data,
also when dependencies are resolved afresh.

Unicode 18.0.0 is newer. The library stays on 17.0.0 because its minimum Rust
version is 1.83: ICU4X 2.1 is the newest release line that builds with it,
and the first line with Unicode 18.0 data, 2.4, needs Rust 1.88.
`docs/conformance.md` in the repository gives the details.

Results are not stable across Unicode versions. Store a skeleton or a
validation result together with the versions it was computed with, and
compute it again when they change.

## The dataset

The confusables map and the IDNA2008 categories come from one data file,
which is compiled into the crate.

- Dataset version 1, format version 1, Unicode 17.0.0.
- 6,565 confusable mappings from `confusables.txt` and the category of every
  code point from `Idna2008.txt`, in 3,066 ranges.
- No hand-made entries. Every entry is derived mechanically from the two
  Unicode files, by a build that reads nothing else and writes the same
  bytes each time.
- `docs/dataset-format.md` in the repository defines the file and the manifest
  that records where it came from.

`Dataset::from_verified` loads another dataset at run time. It checks a
detached [minisign](https://jedisct1.github.io/minisign/) signature against a
public key the caller passes in, before it parses a byte.

`Dataset::embedded()` verifies the data once at first use with
`dataset::RELEASE_PUBLIC_KEY`. Trust in that key depends on trust in the
crate. For external files, pin a trusted key and check the Unicode version
against `versions().unicode_version` and the dataset version against your
minimum. A signature does not guarantee compatibility or freshness.
See [KEYS.md](https://github.com/sheeki03/confusable-domains/blob/main/KEYS.md)
and the [verification guide](https://github.com/sheeki03/confusable-domains/blob/main/docs/verify.md).

## What it is tested against

The repository has conformance suites that run against pinned copies of the
Unicode and IANA files. Each is a hard pass or fail with exact counts.

| Suite | What it asserts |
|---|---|
| UTS #46 | All 6,391 non-transitional cases: both statuses, all ToUnicode results (including 5,730 error displays under the replacement-character rule) and successful ToASCII outputs |
| Strict IDNA2008 | The subset of `IdnaTestV2.txt` its header prescribes: 3,025 tests skipped and 3,366 kept; all 2,977 that expect an error are rejected, all 389 that expect a value are accepted with the expected A-labels, and all 3,025 skipped tests are rejected |
| RFC 5892 | All 1,114,112 code points against `Idna2008.txt` 17.0.0 and an independent derivation over ICU4X properties. Separate assigned-entry checks against IANA 6.3.0, 11.0.0 and 12.0.0, not a 17.0.0 IANA table |
| RFC 3492 | The 19 sample strings: all decode exactly; all encode to the printed string when ASCII case is ignored |
| UTS #39 | Of the 6,565 mappings of `confusables.txt` 17.0.0, 1,066 are skipped by ICU's method and the other 5,499 give the expected skeleton; the examples of UTS #39 section 4 and ICU's four bidirectional vectors |
| Unicode version lock | ICU4X's data, the dataset and the bracket table of `unicode-bidi` are all Unicode 17.0.0 |

`docs/conformance.md` in the repository defines every suite: the input file,
the procedure, the counts and the rule for each skipped line. The suites are
not part of the published crate, because the files they read are not.

## Requirements

- Rust 1.83 or newer.
- No Cargo features, no build script, no `unsafe` code.
- No input or output: the library opens no file and makes no network request.

## Licence

The code is under the GNU Affero General Public License, version 3 only
(`LICENSE`). The dataset in `data/` is derived from Unicode data files and is
under the Unicode License v3 (`LICENSES/Unicode-3.0.txt`). `NOTICE` lists the
third-party material. This README and the project's API prose are CC BY 4.0
(`LICENSES/CC-BY-4.0.txt`). Code examples follow the code licence.

The crate's licence expression is `AGPL-3.0-only AND Unicode-3.0 AND CC-BY-4.0`.
