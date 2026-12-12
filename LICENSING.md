# Licensing

Different parts of this repository carry different licences. The table is the
rule; a file's own header, where it has one, says the same thing.

Every file in the repository has a row. Where more than one row fits a path,
the first of them is the one that applies: the table goes from the particular
to the general. A path that ends with `/` is a directory with everything in
it, and `*.md` is every file with that ending, in any directory.

| Path | Licence | SPDX |
|---|---|---|
| The licence texts: `LICENSE`, `LICENSES/`, `data/sources/unicode/LICENSE.txt`, and the copies in the crate, `crates/confusable-domains/LICENSE` and `crates/confusable-domains/LICENSES/` | Each text is under its own terms, which allow copies that are not changed | none |
| Documentation: `*.md`, including the packaged README | Creative Commons Attribution 4.0 International (`LICENSES/CC-BY-4.0.txt`) | `CC-BY-4.0` |
| Public verification key: `crates/confusable-domains/release.pub` | Key material, not a work of authorship | none |
| Unicode files: `data/sources/unicode/` | Unicode License v3 (`LICENSES/Unicode-3.0.txt`) | `Unicode-3.0` |
| IANA files: `data/sources/iana/` | CC0 1.0 Universal (`LICENSES/CC0-1.0.txt`) | `CC0-1.0` |
| The generated dataset: `crates/confusable-domains/data/` | Unicode License v3, because every entry is derived from Unicode files | `Unicode-3.0` |
| `baseline/tirith-v0.5.0/crates/tirith-core/assets/data/confusables.txt` | Unicode License v3 (a subset of Unicode data) | `Unicode-3.0` |
| The other files of `baseline/`, which are code | GNU Affero General Public License v3.0 only (`LICENSE`), unchanged from tirith | `AGPL-3.0-only` |
| Source code, with its tests, their fixtures and the fuzz corpus: `crates/`, `conformance/`, `xtask/`, `fuzz/`, `tools/`, `.github/`; the build and configuration files `Cargo.toml`, `Cargo.lock`, `deny.toml`, `.gitattributes` and `.gitignore`; `NOTICE` and its copy in the crate; and `data/sources/SHA256SUMS`, the list of digests, which is this project's own file | GNU Affero General Public License v3.0 only (`LICENSE`) | `AGPL-3.0-only` |

A test of `xtask` reads the table and walks the repository: it fails on a
file that no row fits.

The project's API documentation (the prose in rustdoc) is also CC BY 4.0.
Source code, including code examples, is AGPL-3.0-only. Third-party
excerpts, data and notices retain their original terms; see `NOTICE`.

The crate contains all three kinds of material. Its licence expression is
`AGPL-3.0-only AND Unicode-3.0 AND CC-BY-4.0`.

A published crate holds only the files in its own directory. So
`crates/confusable-domains/` has copies of `LICENSE`, `NOTICE`,
`LICENSES/CC-BY-4.0.txt` and `LICENSES/Unicode-3.0.txt`.
`conformance/tests/crate_licence_files.rs`
fails if a copy differs from the file at the root.

The dataset has no hand-made entries. If curated entries are ever added, they
will be under CC BY 4.0 and listed here and in the dataset's manifest.

Third-party material and where it came from: see `NOTICE` and `data/SOURCES.md`.
