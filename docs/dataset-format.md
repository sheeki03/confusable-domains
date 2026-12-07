# Dataset format, version 1

This document defines the data file that the `confusable-domains` crate reads,
and the manifest published next to it. It is meant to be complete: a second
reader or writer can be built from this text alone.

The words "must" and "must not" state requirements. A file that breaks any
requirement is not a format version 1 file, and a reader must reject it.

## 1. What the file holds

One data file holds three things:

1. A **header** with three versions: the format version, the dataset version
   and the Unicode version.
2. A **confusables** section: a map from one code point to the sequence of
   code points it is confusable with. In the terms of
   [UTS #39](https://www.unicode.org/reports/tr39/) this is the prototype map
   of `confusables.txt`.
3. An **IDNA2008** section: the derived property value of
   [RFC 5892](https://www.rfc-editor.org/rfc/rfc5892) for every code point from
   U+0000 to U+10FFFF, surrogates included.

Any given content has exactly one valid spelling. Two files with the same
content are the same bytes, so a digest or a signature of the file identifies
the content.

## 2. Encoding

- The file is text in UTF-8. Format version 1 uses only two kinds of byte: the
  line feed `0x0A`, and the printable ASCII characters `0x20` to `0x7E`. Any
  other byte is an error. That excludes the carriage return `0x0D`, the tab
  `0x09`, a byte order mark and every non-ASCII character. Code points are
  written as hexadecimal numbers, never as the characters themselves.
- A line is a run of one or more bytes other than `0x0A`, followed by one
  `0x0A`. The file is a sequence of lines and nothing else. So the last byte of
  the file is `0x0A`, and there are no empty lines.
- No line starts or ends with a space.
- The file is at most 4,194,304 bytes long (4 MiB). A reader must reject a
  longer input before doing any other work on it.

## 3. Grammar

The grammar is ABNF ([RFC 5234](https://www.rfc-editor.org/rfc/rfc5234)) with
the case-sensitive string notation `%s"…"` of
[RFC 7405](https://www.rfc-editor.org/rfc/rfc7405). Every literal is case
sensitive.

```abnf
dataset        = header confusables idna2008

header         = magic-line format-line dataset-line unicode-line
magic-line     = %s"confusable-domains-data" LF
format-line    = %s"format-version " number LF
dataset-line   = %s"dataset-version " number LF
unicode-line   = %s"unicode-version " component "." component "." component LF

confusables    = %s"[confusables]" LF *mapping
mapping        = code-point ";" code-point *31( SP code-point ) LF

idna2008       = %s"[idna2008]" LF 1*range
range          = code-point ".." code-point ";" category LF
category       = %s"PVALID" / %s"CONTEXTJ" / %s"CONTEXTO"
               / %s"DISALLOWED" / %s"UNASSIGNED"

number         = nonzero *9DIGIT
component      = "0" / ( nonzero *2DIGIT )
code-point     = 4UHEX / ( nonzero-uhex 4UHEX ) / ( %s"10" 4UHEX )

UHEX           = DIGIT / %x41-46      ; 0-9 and upper-case A-F
nonzero-uhex   = nonzero / %x41-46
nonzero        = %x31-39
DIGIT          = %x30-39
SP             = %x20
LF             = %x0A
```

Notes on the grammar:

- `number` is a decimal integer from 1 to 4294967295 with no leading zero. A
  value above 4294967295 is an error even though the grammar allows ten digits.
- `component` is a decimal integer from 0 to 999 with no leading zero.
- `code-point` is the code point in upper-case hexadecimal, padded with zeros
  to four digits and no further: `0041`, `1F600`, `10FFFF`. Lower-case digits,
  fewer than four digits, a leading zero in a five- or six-digit number, and a
  value above `10FFFF` are all errors. Every code point has one spelling.
- In `category`, `CONTEXTO` ends in the letter O, not the digit zero.
- A separator is exactly what the grammar shows. There is no optional white
  space anywhere, no comment syntax and no blank line.

## 4. The header

The header is the first four lines, always in this order.

```text
confusable-domains-data
format-version 1
dataset-version 1
unicode-version 17.0.0
```

| Line | Field | Meaning |
|---|---|---|
| 1 | `confusable-domains-data` | Fixed text that identifies the file type. |
| 2 | `format-version` | The version of this specification that the file follows. It is `1` here. A reader built from this document must reject any other value. The format version changes when the grammar or the rules change in a way that a version 1 reader would not read correctly. |
| 3 | `dataset-version` | The revision of the content. It goes up by one each time different content is published, for example when the data moves to a new Unicode version. |
| 4 | `unicode-version` | The version of the Unicode data files the two sections were derived from, as `major.minor.update`. |

Later format versions will keep the first two lines in this form, so a reader
can always tell which format version it was given, and can say so when it
rejects the file.

The three versions are part of the file's bytes. A detached signature is made
over every byte of the file, so it covers them. A reader that has verified the
signature and then parsed the header can rely on the versions it read. A reader
must take the versions from the header only: not from the file name, not from
the manifest and not from any comment carried in a signature.

A reader does not need to restrict `dataset-version` or `unicode-version` to
particular values in order to parse the file. Whether a given dataset version
or Unicode version is acceptable is a decision for the program that uses the
reader.

## 5. The confusables section

The section starts with the line `[confusables]`. Each following line, up to
the line `[idna2008]`, is one mapping:

```text
source;target target target
```

`source` is one code point. After the semicolon comes the target sequence: one
to 32 code points, separated by single spaces.

Rules:

1. Mappings are sorted by source code point, in strictly ascending numeric
   order. A source therefore appears at most once.
2. Neither the source nor any target code point is a surrogate (`D800` to
   `DFFF`). Every one of them is a Unicode scalar value.
3. A target sequence has at least 1 and at most 32 code points.
4. The target sequence is not the source code point alone. A code point that
   maps to itself has no line: that is how "no mapping" is spelled.
5. The section may have no mappings at all. Then `[idna2008]` follows
   `[confusables]` directly.

Meaning: a code point with a line has that target sequence as its prototype. A
code point without a line has no prototype, and a skeleton algorithm leaves it
unchanged. The target sequence is stored exactly as the source data gives it;
it is not normalised.

## 6. The IDNA2008 section

The section starts with the line `[idna2008]` and runs to the end of the file.
Each line is one range of code points and its category:

```text
first..last;CATEGORY
```

Both ends are always written, also when the range is a single code point
(`002D..002D;PVALID`).

Rules:

1. `first` is not greater than `last`.
2. The first range starts at `0000`.
3. Every later range starts at the code point after the previous range's
   `last`. So ranges are in ascending order, do not overlap and leave no gap.
4. The last range ends at `10FFFF`. It is the last line of the file: any byte
   after it is an error.
5. Two neighbouring ranges never have the same category. Neighbours with equal
   categories are written as one range.

Together these rules mean that every code point from `0000` to `10FFFF` is in
exactly one range, and that the list of ranges is the shortest possible.
Surrogates are code points like any other here: they are covered by a range
and have a category.

The category is the IDNA derived property value of RFC 5892:

| Spelling | RFC 5892 value |
|---|---|
| `PVALID` | PROTOCOL VALID |
| `CONTEXTJ` | CONTEXTUAL RULE REQUIRED, join controls |
| `CONTEXTO` | CONTEXTUAL RULE REQUIRED, other characters |
| `DISALLOWED` | DISALLOWED |
| `UNASSIGNED` | UNASSIGNED |

## 7. Limits

A reader must enforce every limit below, and must not use memory that grows
faster than the size of its input.

| What | Limit |
|---|---|
| File size | at most 4,194,304 bytes |
| `format-version` | exactly 1 |
| `dataset-version` | 1 to 4294967295 |
| Each `unicode-version` component | 0 to 999 |
| Code point | `0000` to `10FFFF` |
| Target sequence of a mapping | 1 to 32 code points |

Two consequences: no valid line is longer than 230 bytes before its line feed
(a six-digit source with 32 six-digit targets), and a mapping never expands one
code point into more than 32.

## 8. What a reader must do

A reader must accept a file only if it matches the grammar and every rule in
sections 2 and 4 to 7. It must not repair an input: no trimming, no case
folding, no sorting, no merging of ranges, no filling of gaps, no skipping of
unknown sections or lines.

In particular a reader must reject:

- an input longer than the size limit;
- a byte outside `0x0A` and `0x20` to `0x7E`, including a carriage return;
- a last line without a line feed, an empty line, a line that ends in a space;
- a first line that is not the fixed text, a header field that is missing,
  misspelled or out of order, a number with a leading zero or out of range;
- a format version other than 1;
- a section name other than `confusables` and `idna2008`, and a section that
  is missing, repeated or out of order;
- a code point that is not in its one valid spelling;
- mappings that are out of order or repeat a source, a surrogate in a mapping,
  a mapping to the source itself, a target sequence that is too long;
- an unknown category, a range whose ends are reversed, a gap or an overlap
  between ranges, neighbouring ranges with the same category;
- a file that ends before the ranges reach `10FFFF`, and any data after the
  range that ends there.

When a file comes with a signature, the reader must verify the signature over
the exact bytes it was given before it parses them.

## 9. An example

This is a complete, valid file. Its content is invented for the example; it is
not real data.

```text
confusable-domains-data
format-version 1
dataset-version 1
unicode-version 17.0.0
[confusables]
0153;006F 0065
0430;0061
[idna2008]
0000..002C;DISALLOWED
002D..002D;PVALID
002E..10FFFF;DISALLOWED
```

It says: U+0153 has the prototype U+006F U+0065, U+0430 has the prototype
U+0061, U+002D is PVALID and every other code point is DISALLOWED.

## 10. How the content is derived

A writer builds the content from two Unicode data files of the version named in
the header. Dataset version 1 uses Unicode 17.0.0.

**Confusables**, from `confusables.txt`. Each data line of that file has three
fields separated by semicolons, and then a comment: a source code point, a
target sequence, and a type. Each data line becomes one mapping with the same
source and the same target sequence. Comments and blank lines are dropped. The
type field is not stored; in Unicode 17.0.0 it is `MA` on every line. Unicode
17.0.0 has 6,565 data lines, so dataset version 1 has 6,565 mappings.

**IDNA2008**, from `Idna2008.txt`. Each data line of that file gives a code
point or a range of code points and one of the five category names. The lines
are read in order; neighbouring ranges with the same category are merged. The
file gives a value for every code point, so nothing has to be filled in.
Unicode 17.0.0 gives 3,066 ranges and none of them merge, so dataset version 1
has 3,066 ranges.

Nothing else goes into the file. Dataset version 1 has no hand-made entries.

In this repository the writer is `cargo run -p xtask -- build-dataset`. It
reads only the pinned files under `data/sources/`. Before it uses any of them
it checks the whole directory against `data/sources/SHA256SUMS`, and it stops
if one byte of any pinned file has changed. Then it writes the data file and
the manifest. The same input gives the same bytes on every platform.
`cargo run -p xtask -- check-dataset` builds both files again in memory, in the
same way, and fails if the committed files are not byte for byte the same.

## 11. File names

| File | Name |
|---|---|
| Data file | `confusable-domains-data-v<N>.txt` |
| Manifest | `confusable-domains-data-v<N>.manifest.json` |

`<N>` is the dataset version. For dataset version 1 the files are
`confusable-domains-data-v1.txt` and
`confusable-domains-data-v1.manifest.json`, kept in
`crates/confusable-domains/data/`.

A detached signature of either file is stored under the file's own name with
`.minisig` appended. This document does not define the signing key, and it
does not say that any file has been signed.

The name is a convenience. A reader must not take the version from it.

## 12. The manifest

The manifest is a JSON file that records where the data file came from and
under which licence each part of it is published. The library does not read
it. It is for people and for tools that check a release.

It is written in one fixed way, so that the same content always gives the same
bytes:

- UTF-8, line feed line ends, a line feed after the closing brace.
- Two spaces of indentation for each level. Every object member and every
  array element is on its own line.
- A member is written as `"key": value`, with one space after the colon.
- Members appear in the order shown below, not in alphabetical order.
- Integers are written in decimal with no leading zero. SHA-256 digests are 64
  lower-case hexadecimal digits.
- It has no timestamp, no commit identifier, no host name and no user name.

The manifest of dataset version 1 is shown below. The digests are shortened
here; the real file has all 64 digits of each.

```json
{
  "provenance": {
    "dataset_version": 1,
    "format_version": 1,
    "unicode_version": "17.0.0",
    "iana_tables_used_in_tests": [
      "6.3.0",
      "11.0.0",
      "12.0.0"
    ],
    "sources": [
      {
        "path": "data/sources/unicode/17.0.0/security/confusables.txt",
        "url": "https://www.unicode.org/Public/17.0.0/security/confusables.txt",
        "sha256": "091c…f22a"
      },
      {
        "path": "data/sources/unicode/17.0.0/idna/Idna2008.txt",
        "url": "https://www.unicode.org/Public/17.0.0/idna/Idna2008.txt",
        "sha256": "e4a7…921c"
      }
    ],
    "data_file": {
      "name": "confusable-domains-data-v1.txt",
      "size": 146435,
      "sha256": "fb47…7417",
      "confusable_mappings": 6565,
      "idna2008_ranges": 3066
    }
  },
  "licences": {
    "components": [
      {
        "name": "confusables",
        "licence": "Unicode-3.0",
        "copyright": "Unicode, Inc.",
        "derived_from": "data/sources/unicode/17.0.0/security/confusables.txt"
      },
      {
        "name": "idna2008",
        "licence": "Unicode-3.0",
        "copyright": "Unicode, Inc.",
        "derived_from": "data/sources/unicode/17.0.0/idna/Idna2008.txt"
      }
    ],
    "texts": [
      {
        "licence": "Unicode-3.0",
        "path": "data/sources/unicode/LICENSE.txt",
        "url": "https://www.unicode.org/license.txt",
        "sha256": "e7a9…3d96"
      }
    ],
    "curated_entries": 0
  }
}
```

### `provenance`

| Member | Meaning |
|---|---|
| `dataset_version`, `format_version`, `unicode_version` | The same three values as the data file's header. |
| `iana_tables_used_in_tests` | The Unicode versions of the IANA IDNA derived-property tables pinned under `data/sources/iana/`, in ascending version order. They are not an input to the data file. The test suites compare the IDNA2008 section with them. |
| `sources` | The files the data file was built from, in the order the writer reads them. `path` is relative to the repository root, `url` is where the file was published, and `sha256` is the digest of the pinned copy. |
| `data_file` | The data file this manifest describes: its name, its size in bytes, its SHA-256 digest, the number of mappings in its confusables section and the number of ranges in its IDNA2008 section. |

### `licences`

| Member | Meaning |
|---|---|
| `components` | One entry for each section of the data file: the section's name, the SPDX identifier of its licence, the copyright holder and the source file it was derived from. |
| `texts` | Where the text of each licence named in `components` is: the pinned copy in this repository, its published address and its digest. |
| `curated_entries` | The number of entries in the data file that were written by hand instead of being derived from a source file. It is `0`. |

### Checking a manifest against a data file

A manifest matches a data file when `data_file.size` is the file's length in
bytes, `data_file.sha256` is its SHA-256 digest, and the three versions equal
the ones in the file's header. `cargo run -p xtask -- check-dataset` checks
more than that: it rebuilds both files from the pinned sources and compares
every byte.
