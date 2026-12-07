# Pinned source files

Every file under `data/sources/` but one is an unmodified copy of a published
file. The one is `data/sources/SHA256SUMS`, this project's list of their
digests. It pins each file, and `cargo run -p xtask -- verify-sources`
fails if a byte changes or an unlisted file appears. The dataset build and the
conformance suites read only these files; nothing is fetched at build or test time.

Retrieved on 2026-12-06.

## Unicode 17.0.0

Licence: Unicode License v3 (`data/sources/unicode/LICENSE.txt`, SPDX `Unicode-3.0`).
Copyright © 1991-2026 Unicode, Inc.

| File | Source | Used for |
|---|---|---|
| `unicode/17.0.0/security/confusables.txt` | https://www.unicode.org/Public/17.0.0/security/confusables.txt | Dataset: the UTS #39 confusables map. Tests: the skeleton suite |
| `unicode/17.0.0/idna/Idna2008.txt` | https://www.unicode.org/Public/17.0.0/idna/Idna2008.txt | Dataset: the RFC 5892 derived property. Tests: the per-code-point check |
| `unicode/17.0.0/idna/IdnaTestV2.txt` | https://www.unicode.org/Public/17.0.0/idna/IdnaTestV2.txt | Tests only: UTS #46 and strict IDNA2008 suites |
| `unicode/17.0.0/idna/IdnaMappingTable.txt` | https://www.unicode.org/Public/17.0.0/idna/IdnaMappingTable.txt | Tests only: the NV8 and XV8 markers that define the strict subset |
| `unicode/17.0.0/ucd/BidiBrackets.txt` | https://www.unicode.org/Public/17.0.0/ucd/BidiBrackets.txt | Tests only: the Unicode-version lock on bracket data |
| `unicode/LICENSE.txt` | https://www.unicode.org/license.txt | Licence text |

## IANA IDNA derived-property tables

Licence: CC0 1.0. IANA and the IETF Trust dedicate the protocol registries to
the public domain (joint statement of 10 November 2021,
https://www.iana.org/help/licensing-terms). SPDX `CC0-1.0`.

IANA has these tables for Unicode 5.2.0, 6.0.0 to 6.3.0, 7.0.0 to 11.0.0 and
12.0.0. The table for 12.0.0 is the newest: there is none for a later Unicode
version. Three of them are pinned here, 6.3.0, 11.0.0 and 12.0.0. The files
use CRLF line ends and are kept that way.

| File | Source | Used for |
|---|---|---|
| `iana/6.3.0/idna-tables-properties.csv` | https://www.iana.org/assignments/idna-tables-6.3.0/idna-tables-properties.csv | Tests only: the per-code-point check |
| `iana/11.0.0/idna-tables-properties.csv` | https://www.iana.org/assignments/idna-tables-11.0.0/idna-tables-properties.csv | Tests only: the per-code-point check |
| `iana/12.0.0/idna-tables-properties.csv` | https://www.iana.org/assignments/idna-tables-12.0.0/idna-tables-properties.csv | Tests only: the per-code-point check |
