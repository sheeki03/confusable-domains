# Baseline

This repository starts from the homograph-detection code in
[tirith](https://github.com/sheeki03/tirith) at release **v0.5.0**,
commit `474eb36e848db48df42dd3522900ebf1dfb938b3` (tagged 2026-11-03).

The files under `baseline/tirith-v0.5.0/` are that code, copied without changes.
They are kept for reference and are not compiled. Everything else in this
repository is work done after the baseline.

## Whole files

Each file is byte-identical to the same path at the tirith tag.

| Path in tirith | Lines | SHA-256 |
|---|---|---|
| `crates/tirith-core/src/homoglyph.rs` | 203 | `1c3d64439159d3316039fe6f0014de8786b64288b64abcc61128a11e71d4789d` |
| `crates/tirith-core/src/confusables.rs` | 61 | `b653366ec0445bb6db591440a1086ff24532e63e50520ab98b20f83a97b8fef4` |
| `crates/tirith-core/src/rules/hostname.rs` | 506 | `1ba8d0b2ca2515b3322ff2700b72d676110d36aed16439069a65bf60c29556c4` |
| `crates/tirith-core/assets/data/confusables.txt` | 97 | `2ecaae2994dd2a84ee284af9e0b76639f4981dc79bc37bc60005373e9a0abbb2` |

To check one, in a tirith checkout:

```sh
git show v0.5.0:crates/tirith-core/src/homoglyph.rs | shasum -a 256
```

## Excerpts

Two tirith files are mostly unrelated to homograph detection, so only the
relevant line range is copied.

| Path in tirith | Lines copied | What it is | SHA-256 of the excerpt | SHA-256 of the full file |
|---|---|---|---|---|
| `crates/tirith-core/build.rs` | 77–150 | Build-time compiler for the confusables table | `2ddc6233ad2d78a41066f0ea74bdb46b4f0f13ba06871dfa95504ea7cc32fc82` | `9e57965070a220e49f6df2f4ec85184263eec1d8ff3089630718111f37056fb8` |
| `crates/tirith-core/src/util.rs` | 677–735 | `levenshtein` and `within_one_edit` | `a6c24583976f2f9c52bd22f8a6a60af142aee5b9202a10260b22f8c21430624c` | `59da01de613f52b4be7ab30b31f60b3b6724127a7106c89bb299998c64c00798` |

To check one:

```sh
git show v0.5.0:crates/tirith-core/build.rs | sed -n '77,150p' | shasum -a 256
```

## What the baseline does

| Function | Where | Behaviour at the baseline |
|---|---|---|
| `analyze_hostname` | `homoglyph.rs` | Lists the non-ASCII characters in a hostname with their scripts |
| `skeleton`, `is_confusable`, `are_confusable` | `confusables.rs` | One-character substitution through a hand-picked table of 89 look-alikes |
| `check_non_ascii_hostname` | `rules/hostname.rs` line 46 | Flags any hostname containing non-ASCII characters |
| `check_punycode_domain` | `rules/hostname.rs` line 66 | Flags any label starting with `xn--`, without decoding it |
| `check_mixed_script_in_label` | `rules/hostname.rs` line 90 | Flags a label that mixes scripts |
| `check_confusable_domain` | `rules/hostname.rs` line 299 | Compares the whole hostname against a built-in list of known domains plus caller-supplied extras: by skeleton, by OCR-style substitution, and by one-edit distance |

## What is not carried over

The rest of `rules/hostname.rs` (raw IP, userinfo, port, invalid-character,
trailing-dot and look-alike TLD rules) is copied only because the file is kept
whole. It stays in tirith, as do tirith's built-in domain list, its OCR
confusion table, and its `Finding`, `Severity` and `RuleId` types.

## Where each baseline function is now

What was carried over is in the library's `legacy` module,
`crates/confusable-domains/src/legacy.rs`. The table lists every function in
the six baseline files. "Stays behind" means that the function is not in this
repository's library and remains tirith's own.

| Baseline function | File | Where it is now |
|---|---|---|
| `analyze_hostname` | `homoglyph.rs` | `legacy::analyze_hostname`. It returns a `HostnameEvidence` in place of tirith's `Evidence::HomoglyphAnalysis`: the fields `raw`, `ascii` and `non_ascii`. The baseline's `escaped` is the method `escaped()`. Each entry of `non_ascii` is a `NonAsciiChar` in place of `SuspiciousChar`, with the fields `offset` and `character`, a new field `script`, and the methods `code_point()`, `hex_bytes()` and `description()` for the three strings. |
| `get_char_description` | `homoglyph.rs` | `NonAsciiChar::description`, with the same 28 descriptions. For any other character the script name is the long name of ICU4X's Script property. |
| `escape_to_ascii` | `homoglyph.rs` | `uts46::to_ascii`, whose result is the `ascii` field. |
| `is_confusable` | `confusables.rs` | `dataset::Dataset::prototype`. It returns a sequence of characters, from the whole of Unicode's `confusables.txt`. |
| `skeleton` | `confusables.rs` | `skeleton::skeleton`, the skeleton of UTS #39 over a dataset. |
| `are_confusable` | `confusables.rs` | `legacy::are_confusable`, which compares the two names label by label. |
| `CONFUSABLES_MAP` and the table in `assets/data/confusables.txt` | `confusables.rs` | Stays behind. The dataset takes its place; see below. |
| `compile_confusables`, `compile_text_confusables`, `compile_confusable_file` | `build.rs` | Stay behind. The library has no build script: `cargo run -p xtask -- build-dataset` writes the dataset, and the `dataset` module parses it when the program runs. |
| `levenshtein` | `util.rs` | Stays behind. The unit tests of the `legacy` module have a distance function of their own, which `within_one_edit` is checked against. |
| `within_one_edit` | `util.rs` | `legacy::within_one_edit`. |
| `check`, `check_with_raw_url` | `rules/hostname.rs` | Stay behind. They run tirith's rules over tirith's URL type. |
| `check_non_ascii_hostname` | `rules/hostname.rs` | Stays behind as a rule. Its evidence is `legacy::analyze_hostname`: a hostname has a non-ASCII character when `non_ascii` is not empty. |
| `check_punycode_domain` | `rules/hostname.rs` | Stays behind. The library decodes an `xn--` label instead of flagging it: `uts46::to_unicode`, `idna2008::validate` and `punycode::decode`. |
| `check_mixed_script_in_label` | `rules/hostname.rs` | `legacy::mixed_script_label`. It returns the label, its position and the sorted script names in place of a finding. |
| `check_confusable_domain` | `rules/hostname.rs` | `legacy::confusable_match`, over a list the caller supplies. It returns the entry that matched and whether it matched by skeleton or by one edit, in place of a finding. |
| `ocr_normalize` | `rules/hostname.rs` | Stays behind, with the table it reads. |
| `check_userinfo_trick`, `check_raw_ip`, `check_non_standard_port`, `check_invalid_host_chars`, `check_trailing_dot_whitespace`, `check_lookalike_tld`, `is_known_domain` | `rules/hostname.rs` | Stay behind. |

### What the port changes

The functions that moved do what they did at the baseline, with these
differences.

1. **Plain results.** Nothing returns a `Finding`, and nothing has a severity.
   Each function returns what it observed, and the caller decides what it
   means.
2. **One source of character data.** Scripts and Normalization Form C come
   from ICU4X, which is Unicode 17.0.0. The baseline used the `unicode-script`
   and `unicode-normalization` crates, each with tables of its own.
3. **The skeleton.** The baseline replaced single characters through its table
   of 89 pairs and compared the result with the known name as written. The
   library takes the UTS #39 skeleton of both names, label by label, with the
   prototypes of the dataset. Against dataset version 1 the 89 pairs divide
   like this:
   - for 59, the source and the target have equal skeletons;
   - 24 have a source that UTS #46 maps to the target: 21 full-width letters
     and the three full stops U+FF0E, U+3002 and U+FF61. A name that has been
     through `uts46::to_unicode` no longer contains them;
   - 6 are pairs the Unicode data does not have: U+03B5 with `e`, U+03C7 with
     `x`, U+0131 with `l`, U+1D00 with `A`, U+029F with `L` and U+0280 with
     `R`. A name that differs from a known name only by one of these is no
     longer a skeleton match. It may still be reported as one edit away.

   `conformance/tests/legacy_baseline_table.rs` asserts these counts. In the
   other direction the dataset has 6,565 mappings where the table had 89, and
   a mapping can be to a sequence: `rn` is the prototype of `m`.
4. **Lower-casing.** Before names are compared, the baseline lower-cased them
   with the tables of the Rust standard library, whose Unicode version changes
   with the compiler. The library lower-cases ASCII letters only. A caller who
   wants more passes the names through `uts46::to_unicode` first, which
   lower-cases with the same Unicode 17.0.0 data as everything else.
5. **The ASCII form.** The baseline parsed `https://<name>/` with the `url`
   crate and read the host back. The library calls `uts46::to_ascii`, which
   has stricter settings: a name with an underscore, for example, had an ASCII
   form at the baseline and has none here. `HostnameEvidence::ascii` then
   holds the error, and `escaped()` gives the name as it was written, as the
   baseline did when the URL did not parse.
6. **The list of known names** always comes from the caller. The baseline also
   searched tirith's built-in list, which stays behind, and it tried its OCR
   table between the skeleton and the edit distance, which stays behind too.
7. **The one-edit test** keeps its two conditions: the known name is at least
   8 bytes long, and the two names differ in length by at most 3 bytes.

### The baseline's tests

The unit tests of the baseline files that apply are in
`crates/confusable-domains/src/legacy/tests.rs` under their own names: eight
of the nine in `homoglyph.rs`, the four in `confusables.rs`, and one of the
two in `rules/hostname.rs`. Not ported: `test_evidence_serialization`, because
the evidence types here have no serialised form, and
`lookalike_tld_flags_file_name_tlds_but_not_developer_tlds`, whose rule stays
behind. The baseline excerpt of `util.rs` has no tests.

## Licence

The baseline code is AGPL-3.0-only, the same licence as tirith and as this
repository. `baseline/tirith-v0.5.0/crates/tirith-core/assets/data/confusables.txt`
is a subset derived from Unicode's `confusables.txt` and is covered by the
Unicode License v3; see `NOTICE`.
