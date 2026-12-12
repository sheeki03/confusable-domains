# Changelog

## Unreleased — 0.1.0 and dataset 1

- Process internationalized domain names with non-transitional UTS #46 or
  validate them under a separate strict IDNA2008 profile. ToUnicode callers
  must check the status even when the displayed result has no error marker.
- Compute UTS #39 skeletons in left-to-right, right-to-left and first-strong
  contexts. The `legacy` module exposes the hostname comparisons and
  mixed-script checks ported from tirith. These checks are signals, not a
  decision to trust a domain.
- Use the embedded Unicode 17.0.0 dataset, or load a separately distributed
  dataset after authenticating it. Dataset 1 contains 6,565 confusable
  mappings and 3,066 IDNA2008 ranges. The data file and provenance manifest
  have separate minisign signatures. See [verification](docs/verify.md)
  and [signing keys](KEYS.md).
- Rebuild the data from pinned sources and generate a report from the nine
  [conformance suites](docs/conformance.md). IANA comparisons cover assigned
  entries in three historical tables; full-range checks use Unicode 17.0.0
  and an independent derivation of RFC 5892.

Minimum supported Rust: 1.83. Code is AGPL-3.0-only, documentation is CC BY
4.0 and the generated tables are under the Unicode License v3. See
[licensing](LICENSING.md) for third-party terms.
