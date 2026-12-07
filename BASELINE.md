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

## Licence

The baseline code is AGPL-3.0-only, the same licence as tirith and as this
repository. `baseline/tirith-v0.5.0/crates/tirith-core/assets/data/confusables.txt`
is a subset derived from Unicode's `confusables.txt` and is covered by the
Unicode License v3; see `NOTICE`.
