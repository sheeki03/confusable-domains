// SPDX-License-Identifier: AGPL-3.0-only

//! The dataset build: from the pinned sources to the data file and its
//! manifest.
//!
//! `docs/dataset-format.md` defines both outputs. This module is the writer
//! that document describes. It reads only files under the sources directory.
//! Before it uses any of them it checks the whole directory against
//! `SHA256SUMS`, so one changed byte in any pinned file stops the build. Both
//! outputs are built in memory and depend on nothing but the source bytes:
//! there is no clock, no environment, no locale, no hash-map order and no
//! platform line end anywhere in the build.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use crate::json::Json;
use crate::sources::{read_pinned, sha256_hex, verify_sources, PinnedFile, Pins};

/// The format version this writer produces.
pub const FORMAT_VERSION: u32 = 1;

/// The dataset version of the content this writer produces.
pub const DATASET_VERSION: u32 = 1;

/// The Unicode version of the source files the dataset is derived from.
pub const UNICODE_VERSION: &str = "17.0.0";

/// The largest data file the format allows, in bytes.
pub const MAX_DATA_FILE_SIZE: usize = 4 * 1024 * 1024;

/// The largest number of code points the format allows in one target sequence.
pub const MAX_TARGET_CODE_POINTS: usize = 32;

/// The last code point.
pub const MAX_CODE_POINT: u32 = 0x10FFFF;

/// Where the committed dataset lives, relative to the workspace root.
pub const COMMITTED_DIR: &str = "crates/confusable-domains/data";

/// How the sources directory is named in the manifest: relative to the
/// repository root.
const SOURCES_PREFIX: &str = "data/sources";

const UNICODE_BASE_URL: &str = "https://www.unicode.org/Public";
const UNICODE_LICENCE_REL: &str = "unicode/LICENSE.txt";
const UNICODE_LICENCE_URL: &str = "https://www.unicode.org/license.txt";
const UNICODE_LICENCE_SPDX: &str = "Unicode-3.0";
const UNICODE_COPYRIGHT: &str = "Unicode, Inc.";

/// The first line of every data file.
const MAGIC: &str = "confusable-domains-data";

/// An RFC 5892 derived property value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// PROTOCOL VALID.
    Pvalid,
    /// CONTEXTUAL RULE REQUIRED, join controls.
    ContextJ,
    /// CONTEXTUAL RULE REQUIRED, other characters.
    ContextO,
    /// DISALLOWED.
    Disallowed,
    /// UNASSIGNED.
    Unassigned,
}

impl Category {
    /// The spelling used in `Idna2008.txt` and in the data file.
    pub fn name(self) -> &'static str {
        match self {
            Category::Pvalid => "PVALID",
            Category::ContextJ => "CONTEXTJ",
            Category::ContextO => "CONTEXTO",
            Category::Disallowed => "DISALLOWED",
            Category::Unassigned => "UNASSIGNED",
        }
    }

    /// The category with this spelling, if there is one.
    pub fn from_name(name: &str) -> Option<Category> {
        match name {
            "PVALID" => Some(Category::Pvalid),
            "CONTEXTJ" => Some(Category::ContextJ),
            "CONTEXTO" => Some(Category::ContextO),
            "DISALLOWED" => Some(Category::Disallowed),
            "UNASSIGNED" => Some(Category::Unassigned),
            _ => None,
        }
    }
}

/// One confusables mapping: a source code point and its target sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mapping {
    /// The source code point.
    pub source: u32,
    /// The target sequence, one or more code points.
    pub target: Vec<u32>,
}

/// One range of code points with the same IDNA2008 category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    /// The first code point of the range.
    pub first: u32,
    /// The last code point of the range.
    pub last: u32,
    /// The category of every code point in the range.
    pub category: Category,
}

/// The two outputs of a build, in memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Built {
    /// The data file's name.
    pub data_name: String,
    /// The data file's bytes.
    pub data: Vec<u8>,
    /// The manifest's name.
    pub manifest_name: String,
    /// The manifest's bytes.
    pub manifest: Vec<u8>,
    /// The number of mappings in the confusables section.
    pub mappings: usize,
    /// The number of ranges in the IDNA2008 section.
    pub ranges: usize,
}

impl Built {
    /// The two outputs as `(name, bytes)`, data file first.
    pub fn files(&self) -> [(&str, &[u8]); 2] {
        [
            (self.data_name.as_str(), self.data.as_slice()),
            (self.manifest_name.as_str(), self.manifest.as_slice()),
        ]
    }
}

/// The data file's name: it carries the dataset version.
pub fn data_file_name() -> String {
    format!("confusable-domains-data-v{DATASET_VERSION}.txt")
}

/// The manifest's name: it carries the dataset version.
pub fn manifest_file_name() -> String {
    format!("confusable-domains-data-v{DATASET_VERSION}.manifest.json")
}

/// The path of `confusables.txt` relative to the sources directory.
pub fn confusables_rel() -> String {
    format!("unicode/{UNICODE_VERSION}/security/confusables.txt")
}

/// The path of `Idna2008.txt` relative to the sources directory.
pub fn idna2008_rel() -> String {
    format!("unicode/{UNICODE_VERSION}/idna/Idna2008.txt")
}

/// Builds the data file and the manifest from the pinned files in `sources`.
///
/// The build starts by checking the whole directory against `SHA256SUMS`, the
/// way `verify-sources` does: it stops if any pinned file has changed, is
/// missing, or if a file is present that is not listed. That covers the files
/// the dataset is not built from as well, because the manifest names them.
/// Each file the build then reads is checked against its digest once more as
/// it is read, so the bytes that are used are the bytes that were hashed.
pub fn build(sources: &Path) -> Result<Built, String> {
    verify_sources(sources)?;
    let pins = Pins::read(sources)?;
    let confusables = read_pinned(sources, &pins, &confusables_rel())?;
    let idna2008 = read_pinned(sources, &pins, &idna2008_rel())?;
    let licence = read_pinned(sources, &pins, UNICODE_LICENCE_REL)?;
    let iana_versions = iana_table_versions(&pins)?;

    let mappings = parse_confusables(source_text(&confusables)?)
        .map_err(|e| format!("{}: {e}", confusables.rel))?;
    let ranges =
        parse_idna2008(source_text(&idna2008)?).map_err(|e| format!("{}: {e}", idna2008.rel))?;

    let data = render_data(&mappings, &ranges)?.into_bytes();
    let data_name = data_file_name();
    let manifest = render_manifest(&ManifestInput {
        data_name: &data_name,
        data: &data,
        mappings: mappings.len(),
        ranges: ranges.len(),
        confusables: &confusables,
        idna2008: &idna2008,
        licence: &licence,
        iana_versions: &iana_versions,
    })
    .into_bytes();

    Ok(Built {
        data_name,
        data,
        manifest_name: manifest_file_name(),
        manifest,
        mappings: mappings.len(),
        ranges: ranges.len(),
    })
}

/// Writes both outputs into `dir`, creating the directory if needed.
pub fn write(built: &Built, dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    for (name, bytes) in built.files() {
        let path = dir.join(name);
        fs::write(&path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    }
    Ok(())
}

/// Compares the files in `dir` with a fresh build, byte for byte.
///
/// The check fails if either file is missing or differs, and if the directory
/// holds anything other than the two files and their `.minisig` signatures.
pub fn check(built: &Built, dir: &Path) -> Result<(), String> {
    let mut problems = Vec::new();
    for (name, fresh) in built.files() {
        let path = dir.join(name);
        match fs::read(&path) {
            Ok(committed) if committed == fresh => {}
            Ok(committed) => problems.push(format!(
                "{}: {}",
                path.display(),
                describe_difference(&committed, fresh)
            )),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                problems.push(format!("{}: the file is missing", path.display()));
            }
            Err(e) => problems.push(format!("{}: cannot read: {e}", path.display())),
        }
    }

    let mut allowed = Vec::new();
    for (name, _) in built.files() {
        allowed.push(name.to_string());
        allowed.push(format!("{name}.minisig"));
    }
    match fs::read_dir(dir) {
        Ok(entries) => {
            let mut unexpected = Vec::new();
            for entry in entries {
                let entry = entry.map_err(|e| format!("cannot list {}: {e}", dir.display()))?;
                let name = entry.file_name().to_string_lossy().into_owned();
                if !allowed.contains(&name) {
                    unexpected.push(name);
                }
            }
            unexpected.sort();
            for name in unexpected {
                problems.push(format!(
                    "{}: not part of the dataset; remove it",
                    dir.join(name).display()
                ));
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("cannot list {}: {e}", dir.display())),
    }

    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the committed dataset is not what the pinned sources build:\n  {}\n\
             If the sources or the build changed on purpose, run \
             `cargo run -p xtask -- build-dataset` and commit the result.",
            problems.join("\n  ")
        ))
    }
}

/// Says where two byte strings first differ, with sizes and digests.
fn describe_difference(committed: &[u8], fresh: &[u8]) -> String {
    let offset = committed
        .iter()
        .zip(fresh)
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| committed.len().min(fresh.len()));
    let line = 1 + committed
        .iter()
        .take(offset)
        .filter(|&&byte| byte == b'\n')
        .count();
    format!(
        "differs from a fresh build at byte {offset} (line {line}); \
         committed: {} bytes, sha256 {}; fresh build: {} bytes, sha256 {}",
        committed.len(),
        sha256_hex(committed),
        fresh.len(),
        sha256_hex(fresh)
    )
}

/// The text of a pinned source file, which must be UTF-8.
fn source_text(file: &PinnedFile) -> Result<&str, String> {
    std::str::from_utf8(&file.bytes).map_err(|e| format!("{}: not UTF-8: {e}", file.rel))
}

/// The part of a source line before its comment, without surrounding blanks.
fn data_part(line: &str) -> &str {
    let data = match line.split_once('#') {
        Some((data, _comment)) => data,
        None => line,
    };
    data.trim_matches([' ', '\t'])
}

/// Parses a code point as Unicode data files write it: four to six
/// upper-case hexadecimal digits.
fn parse_code_point(token: &str) -> Result<u32, String> {
    let well_formed = (4..=6).contains(&token.len())
        && token
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b));
    if !well_formed {
        return Err(format!("`{token}` is not a code point"));
    }
    let value = u32::from_str_radix(token, 16).map_err(|_| format!("`{token}` is not a number"))?;
    if value > MAX_CODE_POINT {
        return Err(format!("`{token}` is above 10FFFF"));
    }
    Ok(value)
}

fn is_surrogate(code_point: u32) -> bool {
    (0xD800..=0xDFFF).contains(&code_point)
}

/// Parses `confusables.txt` into mappings sorted by source code point.
///
/// The parser accepts exactly the shape of the Unicode file and fails on
/// anything else: every data line is `source ; target… ; MA`, the header
/// names the expected Unicode version, and the number of data lines equals
/// the file's own `# total:` line.
pub fn parse_confusables(text: &str) -> Result<Vec<Mapping>, String> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let version_line = format!("# Version: {UNICODE_VERSION}");
    let mut version_seen = false;
    let mut declared_total: Option<usize> = None;
    let mut mappings: Vec<Mapping> = Vec::new();

    for (index, line) in text.split('\n').enumerate() {
        let number = index + 1;
        if line == version_line {
            version_seen = true;
        }
        if let Some(total) = line.strip_prefix("# total:") {
            if declared_total.is_some() {
                return Err(format!("line {number}: a second `# total:` line"));
            }
            let total = total
                .trim()
                .parse::<usize>()
                .map_err(|_| format!("line {number}: the `# total:` line has no number"))?;
            declared_total = Some(total);
        }
        let data = data_part(line);
        if data.is_empty() {
            continue;
        }
        let fields: Vec<&str> = data
            .split(';')
            .map(|f| f.trim_matches([' ', '\t']))
            .collect();
        let [source, target, kind] = fields.as_slice() else {
            return Err(format!("line {number}: expected three fields"));
        };
        if *kind != "MA" {
            return Err(format!("line {number}: unexpected type `{kind}`"));
        }
        let source = parse_code_point(source).map_err(|e| format!("line {number}: {e}"))?;
        let target = target
            .split(' ')
            .map(parse_code_point)
            .collect::<Result<Vec<u32>, String>>()
            .map_err(|e| format!("line {number}: {e}"))?;
        if is_surrogate(source) || target.iter().copied().any(is_surrogate) {
            return Err(format!("line {number}: a surrogate in a mapping"));
        }
        if target.len() > MAX_TARGET_CODE_POINTS {
            return Err(format!(
                "line {number}: the target has {} code points; the format allows {MAX_TARGET_CODE_POINTS}",
                target.len()
            ));
        }
        if target == [source] {
            return Err(format!(
                "line {number}: {source:04X} maps to itself, which the format cannot express"
            ));
        }
        mappings.push(Mapping { source, target });
    }

    if !version_seen {
        return Err(format!("the header has no `{version_line}` line"));
    }
    let Some(declared_total) = declared_total else {
        return Err("the file has no `# total:` line".to_string());
    };
    if declared_total != mappings.len() {
        return Err(format!(
            "the file declares {declared_total} mappings but has {}",
            mappings.len()
        ));
    }

    // A stable sort on the code point alone: no locale, no hashing.
    mappings.sort_by_key(|mapping| mapping.source);
    for pair in mappings.windows(2) {
        if pair[0].source == pair[1].source {
            return Err(format!("{:04X} is mapped twice", pair[0].source));
        }
    }
    Ok(mappings)
}

/// Parses `Idna2008.txt` into ranges that cover every code point exactly
/// once, with neighbouring ranges of the same category merged.
///
/// The file must give a value for every code point, in ascending order. A gap
/// or an overlap is an error; nothing is filled in.
pub fn parse_idna2008(text: &str) -> Result<Vec<Range>, String> {
    let first_line = format!("# Idna2008-{UNICODE_VERSION}.txt");
    if text.split('\n').next() != Some(first_line.as_str()) {
        return Err(format!("the first line is not `{first_line}`"));
    }

    let mut ranges: Vec<Range> = Vec::new();
    // The code point the next range must start at.
    let mut next: u32 = 0;
    for (index, line) in text.split('\n').enumerate() {
        let number = index + 1;
        let data = data_part(line);
        if data.is_empty() {
            continue;
        }
        let Some((span, category)) = data.split_once(';') else {
            return Err(format!("line {number}: expected two fields"));
        };
        let span = span.trim_matches([' ', '\t']);
        let category = category.trim_matches([' ', '\t']);
        let Some(category) = Category::from_name(category) else {
            return Err(format!("line {number}: unknown category `{category}`"));
        };
        let (first, last) = match span.split_once("..") {
            Some((first, last)) => (first, last),
            None => (span, span),
        };
        let first = parse_code_point(first).map_err(|e| format!("line {number}: {e}"))?;
        let last = parse_code_point(last).map_err(|e| format!("line {number}: {e}"))?;
        if first > last {
            return Err(format!("line {number}: the range ends before it starts"));
        }
        if first != next {
            return Err(format!(
                "line {number}: the range starts at {first:04X} but {next:04X} is the next code point without a value"
            ));
        }
        next = last + 1;
        match ranges.last_mut() {
            Some(previous) if previous.category == category => previous.last = last,
            _ => ranges.push(Range {
                first,
                last,
                category,
            }),
        }
    }
    if next != MAX_CODE_POINT + 1 {
        return Err(format!(
            "the file gives no value for {next:04X} and the code points after it"
        ));
    }
    Ok(ranges)
}

/// Renders the data file in its one valid spelling.
///
/// The inputs must already satisfy the format's rules; this function checks
/// them again and fails instead of writing a file a strict reader would
/// reject.
pub fn render_data(mappings: &[Mapping], ranges: &[Range]) -> Result<String, String> {
    let mut out = String::new();
    writeln!(out, "{MAGIC}").expect("writing to a String cannot fail");
    writeln!(out, "format-version {FORMAT_VERSION}").expect("writing to a String cannot fail");
    writeln!(out, "dataset-version {DATASET_VERSION}").expect("writing to a String cannot fail");
    writeln!(out, "unicode-version {UNICODE_VERSION}").expect("writing to a String cannot fail");

    writeln!(out, "[confusables]").expect("writing to a String cannot fail");
    let mut previous_source: Option<u32> = None;
    for mapping in mappings {
        let source = mapping.source;
        if previous_source.is_some_and(|previous| previous >= source) {
            return Err(format!("mapping {source:04X} is out of order"));
        }
        previous_source = Some(source);
        let valid = !mapping.target.is_empty()
            && mapping.target.len() <= MAX_TARGET_CODE_POINTS
            && mapping.target != [source]
            && std::iter::once(&source)
                .chain(&mapping.target)
                .all(|&code_point| code_point <= MAX_CODE_POINT && !is_surrogate(code_point));
        if !valid {
            return Err(format!("mapping {source:04X} breaks the format's rules"));
        }
        write!(out, "{source:04X};").expect("writing to a String cannot fail");
        for (index, code_point) in mapping.target.iter().enumerate() {
            let separator = if index == 0 { "" } else { " " };
            write!(out, "{separator}{code_point:04X}").expect("writing to a String cannot fail");
        }
        out.push('\n');
    }

    writeln!(out, "[idna2008]").expect("writing to a String cannot fail");
    let mut next: u32 = 0;
    let mut previous_category: Option<Category> = None;
    for range in ranges {
        let valid = range.first == next
            && range.first <= range.last
            && range.last <= MAX_CODE_POINT
            && previous_category != Some(range.category);
        if !valid {
            return Err(format!(
                "range {:04X}..{:04X} breaks the format's rules",
                range.first, range.last
            ));
        }
        next = range.last + 1;
        previous_category = Some(range.category);
        writeln!(
            out,
            "{:04X}..{:04X};{}",
            range.first,
            range.last,
            range.category.name()
        )
        .expect("writing to a String cannot fail");
    }
    if next != MAX_CODE_POINT + 1 {
        return Err("the ranges do not reach 10FFFF".to_string());
    }

    if out.len() > MAX_DATA_FILE_SIZE {
        return Err(format!(
            "the data file would be {} bytes; the format allows {MAX_DATA_FILE_SIZE}",
            out.len()
        ));
    }
    Ok(out)
}

/// The Unicode versions of the IANA derived-property tables pinned under
/// `sources`, in ascending numeric order: what the manifest records as the
/// tables used in the tests.
pub fn pinned_iana_table_versions(sources: &Path) -> Result<Vec<String>, String> {
    iana_table_versions(&Pins::read(sources)?)
}

/// The Unicode versions of the IANA derived-property tables that are pinned,
/// in ascending numeric order.
///
/// They are read from the names in `SHA256SUMS`. A path under `iana/` that
/// does not look like `iana/<major>.<minor>.<update>/idna-tables-properties.csv`
/// is an error, so the manifest can never silently leave a table out.
fn iana_table_versions(pins: &Pins) -> Result<Vec<String>, String> {
    let mut versions: Vec<([u32; 3], String)> = Vec::new();
    for path in pins.paths() {
        let Some(rest) = path.strip_prefix("iana/") else {
            continue;
        };
        let version = rest
            .strip_suffix("/idna-tables-properties.csv")
            .ok_or_else(|| format!("{path}: not an IANA derived-property table"))?;
        let parts: Vec<&str> = version.split('.').collect();
        let [major, minor, update] = parts.as_slice() else {
            return Err(format!("{path}: `{version}` is not a Unicode version"));
        };
        let mut key = [0u32; 3];
        for (slot, part) in key.iter_mut().zip([major, minor, update]) {
            let canonical = !part.is_empty()
                && part.len() <= 3
                && part.bytes().all(|b| b.is_ascii_digit())
                && (part.len() == 1 || !part.starts_with('0'));
            if !canonical {
                return Err(format!("{path}: `{version}` is not a Unicode version"));
            }
            *slot = part
                .parse()
                .map_err(|_| format!("{path}: `{version}` is not a Unicode version"))?;
        }
        versions.push((key, version.to_string()));
    }
    versions.sort();
    Ok(versions.into_iter().map(|(_, version)| version).collect())
}

/// Everything the manifest records.
struct ManifestInput<'a> {
    data_name: &'a str,
    data: &'a [u8],
    mappings: usize,
    ranges: usize,
    confusables: &'a PinnedFile,
    idna2008: &'a PinnedFile,
    licence: &'a PinnedFile,
    iana_versions: &'a [String],
}

/// The address a pinned Unicode data file was published at.
fn unicode_url(rel: &str) -> String {
    let below_unicode = rel.strip_prefix("unicode/").unwrap_or(rel);
    format!("{UNICODE_BASE_URL}/{below_unicode}")
}

/// A source path as the manifest writes it: relative to the repository root.
fn repository_path(rel: &str) -> String {
    format!("{SOURCES_PREFIX}/{rel}")
}

fn number(value: usize) -> Json {
    Json::Number(u64::try_from(value).expect("a length fits in 64 bits"))
}

/// Renders the manifest. The member order here is the order in the file.
fn render_manifest(input: &ManifestInput<'_>) -> String {
    let source = |file: &PinnedFile| {
        Json::Object(vec![
            ("path", Json::string(repository_path(&file.rel))),
            ("url", Json::string(unicode_url(&file.rel))),
            ("sha256", Json::string(file.sha256.as_str())),
        ])
    };
    let component = |name: &str, file: &PinnedFile| {
        Json::Object(vec![
            ("name", Json::string(name)),
            ("licence", Json::string(UNICODE_LICENCE_SPDX)),
            ("copyright", Json::string(UNICODE_COPYRIGHT)),
            ("derived_from", Json::string(repository_path(&file.rel))),
        ])
    };

    let provenance = Json::Object(vec![
        ("dataset_version", Json::Number(u64::from(DATASET_VERSION))),
        ("format_version", Json::Number(u64::from(FORMAT_VERSION))),
        ("unicode_version", Json::string(UNICODE_VERSION)),
        (
            "iana_tables_used_in_tests",
            Json::Array(
                input
                    .iana_versions
                    .iter()
                    .map(|version| Json::string(version.as_str()))
                    .collect(),
            ),
        ),
        (
            "sources",
            Json::Array(vec![source(input.confusables), source(input.idna2008)]),
        ),
        (
            "data_file",
            Json::Object(vec![
                ("name", Json::string(input.data_name)),
                ("size", number(input.data.len())),
                ("sha256", Json::string(sha256_hex(input.data))),
                ("confusable_mappings", number(input.mappings)),
                ("idna2008_ranges", number(input.ranges)),
            ]),
        ),
    ]);

    let licences = Json::Object(vec![
        (
            "components",
            Json::Array(vec![
                component("confusables", input.confusables),
                component("idna2008", input.idna2008),
            ]),
        ),
        (
            "texts",
            Json::Array(vec![Json::Object(vec![
                ("licence", Json::string(UNICODE_LICENCE_SPDX)),
                ("path", Json::string(repository_path(&input.licence.rel))),
                ("url", Json::string(UNICODE_LICENCE_URL)),
                ("sha256", Json::string(input.licence.sha256.as_str())),
            ])]),
        ),
        ("curated_entries", Json::Number(0)),
    ]);

    Json::Object(vec![("provenance", provenance), ("licences", licences)]).render()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example file in `docs/dataset-format.md`, section 9.
    const DOCUMENTED_EXAMPLE: &str = "confusable-domains-data\n\
        format-version 1\n\
        dataset-version 1\n\
        unicode-version 17.0.0\n\
        [confusables]\n\
        0153;006F 0065\n\
        0430;0061\n\
        [idna2008]\n\
        0000..002C;DISALLOWED\n\
        002D..002D;PVALID\n\
        002E..10FFFF;DISALLOWED\n";

    fn example_mappings() -> Vec<Mapping> {
        vec![
            Mapping {
                source: 0x0153,
                target: vec![0x006F, 0x0065],
            },
            Mapping {
                source: 0x0430,
                target: vec![0x0061],
            },
        ]
    }

    fn example_ranges() -> Vec<Range> {
        vec![
            Range {
                first: 0x0000,
                last: 0x002C,
                category: Category::Disallowed,
            },
            Range {
                first: 0x002D,
                last: 0x002D,
                category: Category::Pvalid,
            },
            Range {
                first: 0x002E,
                last: 0x10FFFF,
                category: Category::Disallowed,
            },
        ]
    }

    fn confusables_text(body: &str, total: usize) -> String {
        format!("# confusables.txt\n# Version: 17.0.0\n#\n{body}\n# total: {total}\n\n")
    }

    fn idna2008_text(body: &str) -> String {
        format!("# Idna2008-17.0.0.txt\n#\n{body}\n# EOF\n")
    }

    #[test]
    fn category_names_round_trip() {
        for category in [
            Category::Pvalid,
            Category::ContextJ,
            Category::ContextO,
            Category::Disallowed,
            Category::Unassigned,
        ] {
            assert_eq!(Category::from_name(category.name()), Some(category));
        }
        assert_eq!(Category::from_name("CONTEXT0"), None);
        assert_eq!(Category::from_name("pvalid"), None);
    }

    #[test]
    fn renders_the_documented_example() {
        let text = render_data(&example_mappings(), &example_ranges()).unwrap();
        assert_eq!(text, DOCUMENTED_EXAMPLE);
    }

    /// The text of `docs/dataset-format.md`.
    fn format_document() -> String {
        let path = crate::workspace_root().join("docs/dataset-format.md");
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
    }

    #[test]
    fn the_document_shows_the_example_this_writer_renders() {
        let fenced = format!("```text\n{DOCUMENTED_EXAMPLE}```\n");
        assert!(
            format_document().contains(&fenced),
            "docs/dataset-format.md no longer contains the example file"
        );
    }

    #[test]
    fn the_document_shows_the_manifest_this_writer_renders() {
        // The document prints the real manifest with each digest shortened to
        // its first and last four digits. Do the same to a fresh build.
        let built = build(&crate::sources_dir()).unwrap();
        let mut shortened = String::new();
        for line in std::str::from_utf8(&built.manifest).unwrap().lines() {
            match line.split_once("\"sha256\": \"") {
                Some((before, rest)) => {
                    let (digest, after) = rest.split_once('"').unwrap();
                    assert_eq!(digest.len(), 64, "{line}");
                    writeln!(
                        shortened,
                        "{before}\"sha256\": \"{}\u{2026}{}\"{after}",
                        &digest[..4],
                        &digest[60..]
                    )
                    .unwrap();
                }
                None => writeln!(shortened, "{line}").unwrap(),
            }
        }
        let fenced = format!("```json\n{shortened}```\n");
        assert!(
            format_document().contains(&fenced),
            "docs/dataset-format.md does not show this manifest:\n{shortened}"
        );
    }

    #[test]
    fn render_refuses_content_a_strict_reader_would_reject() {
        let ranges = example_ranges();
        let mut unsorted = example_mappings();
        unsorted.reverse();
        assert!(render_data(&unsorted, &ranges).is_err());

        let identity = vec![Mapping {
            source: 0x61,
            target: vec![0x61],
        }];
        assert!(render_data(&identity, &ranges).is_err());

        let surrogate = vec![Mapping {
            source: 0x61,
            target: vec![0xD800],
        }];
        assert!(render_data(&surrogate, &ranges).is_err());

        let empty = vec![Mapping {
            source: 0x61,
            target: vec![],
        }];
        assert!(render_data(&empty, &ranges).is_err());

        let long = vec![Mapping {
            source: 0x61,
            target: vec![0x62; MAX_TARGET_CODE_POINTS + 1],
        }];
        assert!(render_data(&long, &ranges).is_err());

        let mappings = example_mappings();
        let mut gap = example_ranges();
        gap[1].first = 0x002E;
        assert!(render_data(&mappings, &gap).is_err());

        let mut short = example_ranges();
        short[2].last = 0x10FFFE;
        assert!(render_data(&mappings, &short).is_err());

        let mut unmerged = example_ranges();
        unmerged[1].category = Category::Disallowed;
        assert!(render_data(&mappings, &unmerged).is_err());
    }

    #[test]
    fn confusables_are_parsed_and_sorted() {
        let body = "0430 ;\t0061 ;\tMA\t# ( x ) CYRILLIC SMALL LETTER A\t# \n\n\
                    0153 ;\t006F 0065 ;\tMA\t# ( y ) LATIN SMALL LIGATURE OE\t# \n\
                    1F600 ;\t0031 ;\tMA\t#* ( z ) GRINNING FACE\t# ";
        let mappings = parse_confusables(&confusables_text(body, 3)).unwrap();
        assert_eq!(
            mappings,
            vec![
                Mapping {
                    source: 0x0153,
                    target: vec![0x006F, 0x0065]
                },
                Mapping {
                    source: 0x0430,
                    target: vec![0x0061]
                },
                Mapping {
                    source: 0x1F600,
                    target: vec![0x0031]
                },
            ]
        );
    }

    #[test]
    fn confusables_accept_a_byte_order_mark() {
        let text = format!("\u{FEFF}{}", confusables_text("0430 ;\t0061 ;\tMA", 1));
        assert_eq!(parse_confusables(&text).unwrap().len(), 1);
    }

    #[test]
    fn confusables_reject_unexpected_input() {
        let cases: [(&str, usize, &str); 9] = [
            ("0430 ;\t0061 ;\tMA", 2, "declares 2 mappings but has 1"),
            ("0430 ;\t0061 ;\tSL", 1, "unexpected type"),
            ("0430 ;\t0061", 1, "expected three fields"),
            ("430 ;\t0061 ;\tMA", 1, "not a code point"),
            ("0430 ;\t006a ;\tMA", 1, "not a code point"),
            ("0430 ;\t110000 ;\tMA", 1, "above 10FFFF"),
            ("0430 ;\tD800 ;\tMA", 1, "surrogate"),
            ("0430 ;\t0430 ;\tMA", 1, "maps to itself"),
            ("0430 ;\t0061 ;\tMA\n0430 ;\t0062 ;\tMA", 2, "mapped twice"),
        ];
        for (body, total, expected) in cases {
            let error = parse_confusables(&confusables_text(body, total)).unwrap_err();
            assert!(error.contains(expected), "{body:?}: {error}");
        }

        let no_total = "# Version: 17.0.0\n0430 ;\t0061 ;\tMA\n";
        assert!(parse_confusables(no_total)
            .unwrap_err()
            .contains("no `# total:` line"));

        let wrong_version = "# Version: 16.0.0\n0430 ;\t0061 ;\tMA\n# total: 1\n";
        assert!(parse_confusables(wrong_version)
            .unwrap_err()
            .contains("# Version: 17.0.0"));

        let long_target = format!("0430 ;\t{} ;\tMA", ["0061"; 33].join(" "));
        assert!(parse_confusables(&confusables_text(&long_target, 1))
            .unwrap_err()
            .contains("33 code points"));
    }

    #[test]
    fn idna2008_is_parsed_and_merged() {
        let body = "0000..002C  ; DISALLOWED  # <control-0000>..COMMA\n\
                    002D        ; PVALID      # HYPHEN-MINUS\n\
                    002E..002F  ; DISALLOWED  # FULL STOP..SOLIDUS\n\
                    0030..D7FF  ; DISALLOWED  # invented\n\
                    D800..10FFFF; UNASSIGNED  # invented";
        let ranges = parse_idna2008(&idna2008_text(body)).unwrap();
        assert_eq!(
            ranges,
            vec![
                Range {
                    first: 0x0000,
                    last: 0x002C,
                    category: Category::Disallowed
                },
                Range {
                    first: 0x002D,
                    last: 0x002D,
                    category: Category::Pvalid
                },
                Range {
                    first: 0x002E,
                    last: 0xD7FF,
                    category: Category::Disallowed
                },
                Range {
                    first: 0xD800,
                    last: 0x10FFFF,
                    category: Category::Unassigned
                },
            ]
        );
    }

    #[test]
    fn idna2008_rejects_unexpected_input() {
        let cases: [(&str, &str); 7] = [
            ("0000..10FFFE; PVALID", "gives no value for 10FFFF"),
            ("0001..10FFFF; PVALID", "starts at 0001 but 0000"),
            (
                "0000..0010; PVALID\n0012..10FFFF; DISALLOWED",
                "starts at 0012 but 0011",
            ),
            (
                "0000..0010; PVALID\n0010..10FFFF; DISALLOWED",
                "starts at 0010 but 0011",
            ),
            ("0000..10FFFF; CONTEXT0", "unknown category"),
            ("0000..10FFFF PVALID", "expected two fields"),
            (
                "0000..0010; PVALID\n0020..0011; PVALID",
                "ends before it starts",
            ),
        ];
        for (body, expected) in cases {
            let error = parse_idna2008(&idna2008_text(body)).unwrap_err();
            assert!(error.contains(expected), "{body:?}: {error}");
        }

        let wrong_version = "# Idna2008-16.0.0.txt\n0000..10FFFF; PVALID\n";
        assert!(parse_idna2008(wrong_version)
            .unwrap_err()
            .contains("first line"));
    }

    #[test]
    fn iana_versions_come_from_the_pins_in_numeric_order() {
        let digest = "0".repeat(64);
        let pins = Pins::parse(&format!(
            "{digest}  iana/11.0.0/idna-tables-properties.csv\n\
             {digest}  iana/12.0.0/idna-tables-properties.csv\n\
             {digest}  iana/6.3.0/idna-tables-properties.csv\n\
             {digest}  unicode/LICENSE.txt\n"
        ))
        .unwrap();
        assert_eq!(
            iana_table_versions(&pins).unwrap(),
            ["6.3.0", "11.0.0", "12.0.0"]
        );

        for bad in [
            "iana/12.0/idna-tables-properties.csv",
            "iana/12.0.0/other.csv",
            "iana/012.0.0/idna-tables-properties.csv",
            "iana/x.0.0/idna-tables-properties.csv",
        ] {
            let pins = Pins::parse(&format!("{digest}  {bad}\n")).unwrap();
            assert!(iana_table_versions(&pins).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_pinned_sources_build() {
        let built = build(&crate::sources_dir()).unwrap();
        assert_eq!(built.mappings, 6565);
        assert_eq!(built.ranges, 3066);
        assert_eq!(built.data_name, "confusable-domains-data-v1.txt");
        assert_eq!(
            built.manifest_name,
            "confusable-domains-data-v1.manifest.json"
        );

        let data = std::str::from_utf8(&built.data).unwrap();
        assert!(data.starts_with(
            "confusable-domains-data\nformat-version 1\ndataset-version 1\nunicode-version 17.0.0\n[confusables]\n"
        ));
        assert!(data.ends_with("\nEFFFE..10FFFF;DISALLOWED\n"));
        assert!(data
            .bytes()
            .all(|b| b == b'\n' || (0x20..=0x7E).contains(&b)));
        // Header, two section lines, the mappings and the ranges.
        assert_eq!(data.lines().count(), 4 + 1 + 6565 + 1 + 3066);
        assert!(built.data.len() <= MAX_DATA_FILE_SIZE);

        let manifest = std::str::from_utf8(&built.manifest).unwrap();
        assert!(manifest.starts_with("{\n  \"provenance\": {\n    \"dataset_version\": 1,\n"));
        assert!(manifest.ends_with("    \"curated_entries\": 0\n  }\n}\n"));
        assert!(manifest.contains(&format!("\"sha256\": \"{}\"", sha256_hex(&built.data))));
        assert!(manifest.contains(&format!("\"size\": {},", built.data.len())));
        assert!(manifest.contains("\"6.3.0\",\n      \"11.0.0\",\n      \"12.0.0\"\n"));
        assert!(!manifest.contains('\r'));
    }

    #[test]
    fn two_builds_give_the_same_bytes() {
        let sources = crate::sources_dir();
        assert_eq!(build(&sources).unwrap(), build(&sources).unwrap());
    }

    /// A path for a fresh directory under `target/` in the workspace, which
    /// version control ignores. The directory does not exist yet.
    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = crate::workspace_root()
            .join("target")
            .join("xtask-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    /// Copies the directory `from` to `to`, with everything below it.
    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_tree(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), &target).unwrap();
            }
        }
    }

    #[test]
    fn one_changed_byte_in_any_pinned_source_stops_the_build() {
        // Work on a copy; the pinned files themselves are never written to.
        let sources = scratch_dir("tampered-sources");
        copy_tree(&crate::sources_dir(), &sources);
        let untouched = build(&sources).unwrap();
        assert_eq!(untouched, build(&crate::sources_dir()).unwrap());

        // Every pinned file in turn, including those the dataset is not
        // built from. The changed byte is in the first line, which is a
        // comment in the files the dataset is built from: the data they hold
        // is the same, and the build still stops.
        let pins = Pins::read(&sources).unwrap();
        let listed: Vec<String> = pins.paths().map(str::to_string).collect();
        assert!(listed.contains(&confusables_rel()) && listed.contains(&idna2008_rel()));
        assert!(listed.iter().any(|rel| rel.starts_with("iana/")));
        for rel in &listed {
            let path = sources.join(rel);
            let original = fs::read(&path).unwrap();
            let mut changed = original.clone();
            changed[2] ^= 0x01;
            fs::write(&path, &changed).unwrap();
            let error = build(&sources).unwrap_err();
            assert!(
                error.contains(&format!("{rel} does not match SHA256SUMS")),
                "{rel}: {error}"
            );
            fs::write(&path, &original).unwrap();
        }

        // A changed digest in the list itself.
        let sums = sources.join(crate::sources::SUMS_FILE);
        let original = fs::read_to_string(&sums).unwrap();
        let first_digit = if original.starts_with('0') { "1" } else { "0" };
        fs::write(&sums, format!("{first_digit}{}", &original[1..])).unwrap();
        let error = build(&sources).unwrap_err();
        assert!(error.contains("does not match SHA256SUMS"), "{error}");
        fs::write(&sums, &original).unwrap();

        // A file that is not listed, and a listed file that is gone.
        fs::write(sources.join("unlisted.txt"), b"x").unwrap();
        let error = build(&sources).unwrap_err();
        assert!(
            error.contains("unlisted.txt: present but not listed"),
            "{error}"
        );
        fs::remove_file(sources.join("unlisted.txt")).unwrap();

        let licence = sources.join(UNICODE_LICENCE_REL);
        let original = fs::read(&licence).unwrap();
        fs::remove_file(&licence).unwrap();
        let error = build(&sources).unwrap_err();
        assert!(error.contains(UNICODE_LICENCE_REL), "{error}");
        fs::write(&licence, &original).unwrap();

        // With everything put back, the build is what it was.
        assert_eq!(build(&sources).unwrap(), untouched);
        fs::remove_dir_all(&sources).unwrap();
    }

    fn small_build() -> Built {
        Built {
            data_name: "data.txt".to_string(),
            data: DOCUMENTED_EXAMPLE.as_bytes().to_vec(),
            manifest_name: "data.manifest.json".to_string(),
            manifest: b"{}\n".to_vec(),
            mappings: 2,
            ranges: 3,
        }
    }

    #[test]
    fn check_passes_on_what_write_wrote() {
        let dir = scratch_dir("check-ok");
        let built = small_build();
        write(&built, &dir).unwrap();
        check(&built, &dir).unwrap();

        // Signatures next to the two files are part of the dataset.
        fs::write(dir.join("data.txt.minisig"), b"signature").unwrap();
        fs::write(dir.join("data.manifest.json.minisig"), b"signature").unwrap();
        check(&built, &dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn check_reports_a_changed_byte_a_missing_file_and_a_stray_file() {
        let dir = scratch_dir("check-bad");
        let built = small_build();
        write(&built, &dir).unwrap();

        let mut changed = built.data.clone();
        let offset = DOCUMENTED_EXAMPLE.find("0430").unwrap();
        changed[offset] = b'1';
        fs::write(dir.join("data.txt"), &changed).unwrap();
        let error = check(&built, &dir).unwrap_err();
        assert!(
            error.contains(&format!("at byte {offset} (line 7)")),
            "{error}"
        );
        assert!(error.contains(&sha256_hex(&changed)), "{error}");
        assert!(error.contains(&sha256_hex(&built.data)), "{error}");
        assert!(error.contains("build-dataset"), "{error}");

        // A file that is a prefix of the fresh build differs at its own end.
        fs::write(dir.join("data.txt"), &built.data[..10]).unwrap();
        let error = check(&built, &dir).unwrap_err();
        assert!(error.contains("at byte 10 (line 1)"), "{error}");

        fs::write(dir.join("data.txt"), &built.data).unwrap();
        fs::remove_file(dir.join("data.manifest.json")).unwrap();
        let error = check(&built, &dir).unwrap_err();
        assert!(error.contains("the file is missing"), "{error}");

        write(&built, &dir).unwrap();
        fs::write(dir.join("stale.txt"), b"old").unwrap();
        let error = check(&built, &dir).unwrap_err();
        assert!(error.contains("stale.txt"), "{error}");
        assert!(error.contains("not part of the dataset"), "{error}");
        fs::remove_dir_all(&dir).unwrap();
    }
}
