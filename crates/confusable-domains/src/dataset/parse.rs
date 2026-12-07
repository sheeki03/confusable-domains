// SPDX-License-Identifier: AGPL-3.0-only

//! The strict parser for dataset format version 1.
//!
//! `docs/dataset-format.md` in the repository defines the format. The parser
//! accepts the one valid spelling of a dataset and nothing else. It never
//! repairs its input, it reads each byte once, and the memory it uses is
//! bounded by the size limit on the input.

use super::error::DatasetError;
use super::{
    Dataset, Idna2008Category, MappingEntry, RangeEntry, FORMAT_VERSION, MAX_CODE_POINT,
    MAX_DATA_LEN, MAX_PROTOTYPE_CODE_POINTS,
};

/// The first line of every data file.
const MAGIC: &str = "confusable-domains-data";
const FORMAT_PREFIX: &str = "format-version ";
const DATASET_PREFIX: &str = "dataset-version ";
const UNICODE_PREFIX: &str = "unicode-version ";
const CONFUSABLES_SECTION: &str = "[confusables]";
const IDNA2008_SECTION: &str = "[idna2008]";

/// Parses `data` as a format version 1 dataset.
pub(super) fn parse(data: &[u8]) -> Result<Dataset, DatasetError> {
    if data.len() > MAX_DATA_LEN {
        return Err(DatasetError::TooLarge {
            len: data.len(),
            limit: MAX_DATA_LEN,
        });
    }
    let mut lines = Lines::new(data);

    // The header: four lines in a fixed order.
    let (_, magic) = lines.required()?;
    if magic != MAGIC {
        return Err(DatasetError::BadMagic);
    }
    let (_, line) = lines.required()?;
    let format_version = line
        .strip_prefix(FORMAT_PREFIX)
        .and_then(parse_number)
        .ok_or(DatasetError::InvalidFormatVersion)?;
    if format_version != FORMAT_VERSION {
        return Err(DatasetError::UnsupportedFormatVersion {
            found: format_version,
        });
    }
    let (_, line) = lines.required()?;
    let dataset_version = line
        .strip_prefix(DATASET_PREFIX)
        .and_then(parse_number)
        .ok_or(DatasetError::InvalidDatasetVersion)?;
    let (_, line) = lines.required()?;
    let unicode_version = line
        .strip_prefix(UNICODE_PREFIX)
        .filter(|version| is_unicode_version(version))
        .ok_or(DatasetError::InvalidUnicodeVersion)?
        .to_owned();

    // The confusables section.
    let (number, line) = lines.required()?;
    if line != CONFUSABLES_SECTION {
        return Err(if line.starts_with('[') {
            misplaced_section(line, number)
        } else {
            DatasetError::MissingSection { line: number }
        });
    }
    let mut mappings: Vec<MappingEntry> = Vec::new();
    let mut targets = String::new();
    let mut previous_source: Option<char> = None;
    loop {
        let (number, line) = lines.required()?;
        if line == IDNA2008_SECTION {
            break;
        }
        if line.starts_with('[') {
            return Err(misplaced_section(line, number));
        }
        let source = parse_mapping(line, number, &mut targets)?;
        match previous_source {
            Some(previous) if source == previous => {
                return Err(DatasetError::DuplicateMapping { line: number })
            }
            Some(previous) if source < previous => {
                return Err(DatasetError::MappingOutOfOrder { line: number })
            }
            _ => {}
        }
        previous_source = Some(source);
        mappings.push(MappingEntry {
            source,
            end: targets.len(),
        });
    }

    // The IDNA2008 section: ranges that cover 0000 to 10FFFF exactly once.
    let mut ranges: Vec<RangeEntry> = Vec::new();
    // The code point the next range has to start at.
    let mut next: u32 = 0;
    let mut previous_category: Option<Idna2008Category> = None;
    while next <= MAX_CODE_POINT {
        let (number, line) = lines.required()?;
        if line.starts_with('[') {
            return Err(misplaced_section(line, number));
        }
        let (first, last, category) = parse_range(line, number)?;
        if first > last {
            return Err(DatasetError::ReversedRange { line: number });
        }
        if first > next {
            return Err(DatasetError::RangeGap { line: number });
        }
        if first < next {
            return Err(DatasetError::RangeOverlap { line: number });
        }
        if previous_category == Some(category) {
            return Err(DatasetError::UnmergedRanges { line: number });
        }
        previous_category = Some(category);
        ranges.push(RangeEntry { first, category });
        // `last` is at most 10FFFF, so this cannot overflow.
        next = last.saturating_add(1);
    }

    if !lines.at_end() {
        return Err(DatasetError::TrailingData {
            line: lines.next_number(),
        });
    }

    Ok(Dataset {
        format_version,
        dataset_version,
        unicode_version,
        mappings,
        targets,
        ranges,
    })
}

/// Reads the input one line at a time and applies the byte-level rules.
struct Lines<'a> {
    rest: &'a [u8],
    /// The number of lines returned so far.
    count: usize,
}

impl<'a> Lines<'a> {
    fn new(data: &'a [u8]) -> Self {
        Lines {
            rest: data,
            count: 0,
        }
    }

    /// Whether every byte has been read.
    fn at_end(&self) -> bool {
        self.rest.is_empty()
    }

    /// The 1-based number of the line that would be read next.
    fn next_number(&self) -> usize {
        self.count.saturating_add(1)
    }

    /// The next line without its line feed, or `UnexpectedEnd` if the input
    /// is used up.
    fn required(&mut self) -> Result<(usize, &'a str), DatasetError> {
        if self.rest.is_empty() {
            return Err(DatasetError::UnexpectedEnd);
        }
        let number = self.next_number();
        let mut parts = self.rest.splitn(2, |&byte| byte == b'\n');
        let (Some(bytes), Some(rest)) = (parts.next(), parts.next()) else {
            return Err(DatasetError::MissingFinalNewline { line: number });
        };
        for &byte in bytes {
            if byte == b'\r' {
                return Err(DatasetError::CarriageReturn { line: number });
            }
            if !(0x20..=0x7E).contains(&byte) {
                return Err(DatasetError::InvalidByte { line: number, byte });
            }
        }
        if bytes.is_empty() {
            return Err(DatasetError::EmptyLine { line: number });
        }
        if bytes.last() == Some(&b' ') {
            return Err(DatasetError::TrailingSpace { line: number });
        }
        // Every byte is printable ASCII here, so this conversion succeeds.
        let text = std::str::from_utf8(bytes).map_err(|error| DatasetError::InvalidByte {
            line: number,
            byte: bytes.get(error.valid_up_to()).copied().unwrap_or(0),
        })?;
        self.rest = rest;
        self.count = number;
        Ok((number, text))
    }
}

/// The error for a line that starts with `[` where no section may start: a
/// section the format defines is repeated or out of order, and any other
/// name is unknown.
fn misplaced_section(line: &str, number: usize) -> DatasetError {
    if line == CONFUSABLES_SECTION || line == IDNA2008_SECTION {
        DatasetError::UnexpectedSection { line: number }
    } else {
        DatasetError::UnknownSection { line: number }
    }
}

/// Parses a decimal number from 1 to 4294967295 with no leading zero.
fn parse_number(text: &str) -> Option<u32> {
    let canonical = !text.is_empty()
        && text.len() <= 10
        && text.bytes().all(|byte| byte.is_ascii_digit())
        && !text.starts_with('0');
    if !canonical {
        return None;
    }
    // Ten digits fit in a u64; the conversion rejects what a u32 cannot hold.
    let mut value: u64 = 0;
    for byte in text.bytes() {
        value = value * 10 + u64::from(byte - b'0');
    }
    u32::try_from(value).ok()
}

/// Whether `text` is three numbers from 0 to 999 with no leading zero,
/// separated by full stops.
fn is_unicode_version(text: &str) -> bool {
    let mut components = 0;
    for component in text.split('.') {
        components += 1;
        let canonical = !component.is_empty()
            && component.len() <= 3
            && component.bytes().all(|byte| byte.is_ascii_digit())
            && (component.len() == 1 || !component.starts_with('0'));
        if !canonical || components > 3 {
            return false;
        }
    }
    components == 3
}

/// Parses a code point in its one valid spelling: upper-case hexadecimal,
/// padded to four digits and no further, at most 10FFFF.
///
/// `malformed` is the error for a token that is not a hexadecimal number at
/// all; it depends on the kind of line the token is on.
fn parse_code_point(
    token: &str,
    line: usize,
    malformed: DatasetError,
) -> Result<u32, DatasetError> {
    if token.is_empty() || !token.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(malformed);
    }
    if token.bytes().any(|byte| byte.is_ascii_lowercase()) {
        return Err(DatasetError::LowercaseHex { line });
    }
    // The token can be long, so the value saturates instead of overflowing.
    let mut value: u32 = 0;
    for byte in token.bytes() {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            _ => byte - b'A' + 10,
        };
        value = value.saturating_mul(16).saturating_add(u32::from(digit));
    }
    if value > MAX_CODE_POINT {
        return Err(DatasetError::CodePointOutOfRange { line });
    }
    let canonical = token.len() == 4 || (token.len() > 4 && !token.starts_with('0'));
    if !canonical {
        return Err(DatasetError::NonCanonicalCodePoint { line });
    }
    Ok(value)
}

/// Parses one mapping line, appends its target to `targets` and returns its
/// source.
fn parse_mapping(line: &str, number: usize, targets: &mut String) -> Result<char, DatasetError> {
    let malformed = DatasetError::InvalidMapping { line: number };
    let surrogate = DatasetError::SurrogateInMapping { line: number };

    let (source, target) = line.split_once(';').ok_or(malformed.clone())?;
    let source = parse_code_point(source, number, malformed.clone())?;
    let source = char::from_u32(source).ok_or(surrogate.clone())?;

    let mut length = 0;
    let mut only = None;
    for token in target.split(' ') {
        let code_point = parse_code_point(token, number, malformed.clone())?;
        let code_point = char::from_u32(code_point).ok_or(surrogate.clone())?;
        length += 1;
        if length > MAX_PROTOTYPE_CODE_POINTS {
            return Err(DatasetError::TargetTooLong { line: number });
        }
        only = (length == 1).then_some(code_point);
        targets.push(code_point);
    }
    if only == Some(source) {
        return Err(DatasetError::IdentityMapping { line: number });
    }
    Ok(source)
}

/// Parses one range line into its first code point, last code point and
/// category.
fn parse_range(line: &str, number: usize) -> Result<(u32, u32, Idna2008Category), DatasetError> {
    let malformed = DatasetError::InvalidRange { line: number };

    let (span, category) = line.split_once(';').ok_or(malformed.clone())?;
    let (first, last) = span.split_once("..").ok_or(malformed.clone())?;
    let first = parse_code_point(first, number, malformed.clone())?;
    let last = parse_code_point(last, number, malformed)?;
    let category = Idna2008Category::from_name(category)
        .ok_or(DatasetError::UnknownCategory { line: number })?;
    Ok((first, last, category))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A complete, valid dataset with invented content: the example in
    /// `docs/dataset-format.md`, with a third mapping and two more ranges.
    const SMALL: &str = "confusable-domains-data\n\
        format-version 1\n\
        dataset-version 7\n\
        unicode-version 17.0.0\n\
        [confusables]\n\
        0153;006F 0065\n\
        0430;0061\n\
        1F600;0031 10FFFD\n\
        [idna2008]\n\
        0000..002C;DISALLOWED\n\
        002D..002D;PVALID\n\
        002E..D7FF;CONTEXTO\n\
        D800..10FFFE;UNASSIGNED\n\
        10FFFF..10FFFF;CONTEXTJ\n";

    fn parse_str(text: &str) -> Result<Dataset, DatasetError> {
        parse(text.as_bytes())
    }

    /// `SMALL` with the first occurrence of `from` replaced by `to`.
    fn changed(from: &str, to: &str) -> String {
        assert!(SMALL.contains(from), "{from:?} is not in the sample");
        SMALL.replacen(from, to, 1)
    }

    fn rejects(text: &str, expected: DatasetError) {
        assert_eq!(parse_str(text), Err(expected), "input: {text:?}");
    }

    #[test]
    fn parses_a_valid_dataset() {
        let dataset = parse_str(SMALL).unwrap();
        assert_eq!(dataset.format_version(), 1);
        assert_eq!(dataset.dataset_version(), 7);
        assert_eq!(dataset.unicode_version(), "17.0.0");
        assert_eq!(dataset.mapping_count(), 3);
        assert_eq!(dataset.range_count(), 5);

        assert_eq!(dataset.prototype('\u{153}'), Some("oe"));
        assert_eq!(dataset.prototype('\u{430}'), Some("a"));
        assert_eq!(dataset.prototype('\u{1F600}'), Some("1\u{10FFFD}"));
        assert_eq!(dataset.prototype('a'), None);
        assert_eq!(dataset.prototype('\u{152}'), None);
        assert_eq!(dataset.prototype('\u{154}'), None);
        assert_eq!(dataset.prototype('\u{10FFFF}'), None);

        use Idna2008Category::*;
        for (code_point, expected) in [
            (0x0000, Disallowed),
            (0x002C, Disallowed),
            (0x002D, Pvalid),
            (0x002E, ContextO),
            (0xD7FF, ContextO),
            (0xD800, Unassigned),
            (0xDFFF, Unassigned),
            (0x10FFFE, Unassigned),
            (0x10FFFF, ContextJ),
            // Not code points: the answer does not come from the last range.
            (0x110000, Disallowed),
            (u32::MAX, Disallowed),
        ] {
            assert_eq!(
                dataset.idna2008_category(code_point),
                expected,
                "{code_point:#X}"
            );
        }
    }

    #[test]
    fn parses_the_documented_example() {
        // The example file in section 9 of `docs/dataset-format.md`. A test in
        // `xtask` checks that the document still shows exactly this text.
        let example = "confusable-domains-data\n\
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
        let dataset = parse_str(example).unwrap();
        assert_eq!(dataset.format_version(), 1);
        assert_eq!(dataset.dataset_version(), 1);
        assert_eq!(dataset.unicode_version(), "17.0.0");
        // What the document says the example means.
        assert_eq!(dataset.prototype('\u{153}'), Some("\u{6F}\u{65}"));
        assert_eq!(dataset.prototype('\u{430}'), Some("\u{61}"));
        assert_eq!(dataset.mapping_count(), 2);
        for code_point in 0..=MAX_CODE_POINT {
            let expected = if code_point == 0x2D {
                Idna2008Category::Pvalid
            } else {
                Idna2008Category::Disallowed
            };
            assert_eq!(dataset.idna2008_category(code_point), expected);
        }
    }

    #[test]
    fn accepts_an_empty_confusables_section_and_a_single_range() {
        let text = "confusable-domains-data\nformat-version 1\ndataset-version 4294967295\n\
                    unicode-version 0.10.999\n[confusables]\n[idna2008]\n0000..10FFFF;PVALID\n";
        let dataset = parse_str(text).unwrap();
        assert_eq!(dataset.dataset_version(), u32::MAX);
        assert_eq!(dataset.unicode_version(), "0.10.999");
        assert_eq!(dataset.mapping_count(), 0);
        assert_eq!(dataset.range_count(), 1);
        assert_eq!(dataset.prototype('a'), None);
        assert_eq!(
            dataset.idna2008_category(0x10FFFF),
            Idna2008Category::Pvalid
        );
    }

    #[test]
    fn accepts_the_longest_target_the_format_allows() {
        let target = ["0061"; MAX_PROTOTYPE_CODE_POINTS].join(" ");
        let dataset = parse_str(&changed("0430;0061", &format!("0430;{target}"))).unwrap();
        assert_eq!(
            dataset.prototype('\u{430}'),
            Some("a".repeat(MAX_PROTOTYPE_CODE_POINTS).as_str())
        );
        let too_long = format!("0430;{target} 0061");
        rejects(
            &changed("0430;0061", &too_long),
            DatasetError::TargetTooLong { line: 7 },
        );
    }

    #[test]
    fn rejects_input_above_the_size_limit() {
        let mut data = SMALL.as_bytes().to_vec();
        data.resize(MAX_DATA_LEN + 1, b'\n');
        assert_eq!(
            parse(&data),
            Err(DatasetError::TooLarge {
                len: MAX_DATA_LEN + 1,
                limit: MAX_DATA_LEN
            })
        );
        // At the limit the size check passes and the content is judged.
        data.truncate(MAX_DATA_LEN);
        assert_eq!(parse(&data), Err(DatasetError::TrailingData { line: 15 }));
    }

    #[test]
    fn rejects_truncated_input() {
        rejects("", DatasetError::UnexpectedEnd);
        // Cut at every line boundary: the file ends too early.
        let mut end = 0;
        while let Some(offset) = SMALL[end..].find('\n') {
            end += offset + 1;
            if end < SMALL.len() {
                rejects(&SMALL[..end], DatasetError::UnexpectedEnd);
            }
        }
        // Cut anywhere else: the last line has no line feed.
        for end in 1..SMALL.len() {
            if SMALL.as_bytes()[end - 1] != b'\n' {
                let line = 1 + SMALL[..end].matches('\n').count();
                rejects(&SMALL[..end], DatasetError::MissingFinalNewline { line });
            }
        }
    }

    #[test]
    fn rejects_byte_level_problems() {
        rejects(
            &SMALL.replace('\n', "\r\n"),
            DatasetError::CarriageReturn { line: 1 },
        );
        rejects(
            &changed("0430;0061\n", "0430;0061\r\n"),
            DatasetError::CarriageReturn { line: 7 },
        );
        rejects(
            &changed("0153;006F 0065", "0153;006F\t0065"),
            DatasetError::InvalidByte {
                line: 6,
                byte: 0x09,
            },
        );
        rejects(
            &changed("[confusables]", "[confus\u{0}ables]"),
            DatasetError::InvalidByte {
                line: 5,
                byte: 0x00,
            },
        );
        rejects(
            &changed("0430;0061", "0430;0061\u{7F}"),
            DatasetError::InvalidByte {
                line: 7,
                byte: 0x7F,
            },
        );
        // U+00E9 in UTF-8: the first of its two bytes is reported.
        rejects(
            &changed("0430;0061", "0430;\u{E9}"),
            DatasetError::InvalidByte {
                line: 7,
                byte: 0xC3,
            },
        );
        // A byte order mark.
        rejects(
            &format!("\u{FEFF}{SMALL}"),
            DatasetError::InvalidByte {
                line: 1,
                byte: 0xEF,
            },
        );
        // Bytes that are not UTF-8 at all.
        let mut data = SMALL.as_bytes().to_vec();
        data[0] = 0xFF;
        assert_eq!(
            parse(&data),
            Err(DatasetError::InvalidByte {
                line: 1,
                byte: 0xFF
            })
        );

        rejects(
            &changed("[confusables]\n", "[confusables]\n\n"),
            DatasetError::EmptyLine { line: 6 },
        );
        rejects(&format!("\n{SMALL}"), DatasetError::EmptyLine { line: 1 });
        rejects(
            &changed("0430;0061\n", "0430;0061 \n"),
            DatasetError::TrailingSpace { line: 7 },
        );
        rejects(
            &changed("format-version 1\n", "format-version 1 \n"),
            DatasetError::TrailingSpace { line: 2 },
        );
        rejects(
            &changed("[idna2008]\n", "[idna2008] \n"),
            DatasetError::TrailingSpace { line: 9 },
        );
    }

    #[test]
    fn rejects_trailing_data() {
        for extra in ["\n", " ", "x", "0000..10FFFF;PVALID\n", "\r\n", "\u{E9}"] {
            rejects(
                &format!("{SMALL}{extra}"),
                DatasetError::TrailingData { line: 15 },
            );
        }
    }

    #[test]
    fn rejects_a_bad_header() {
        rejects(
            &changed("confusable-domains-data\n", "confusable-domains-data2\n"),
            DatasetError::BadMagic,
        );
        rejects(
            &changed("confusable-domains-data\n", "Confusable-domains-data\n"),
            DatasetError::BadMagic,
        );
        rejects(
            &changed("confusable-domains-data\n", " confusable-domains-data\n"),
            DatasetError::BadMagic,
        );
        // A missing first line makes the format line the first line.
        rejects(
            &changed("confusable-domains-data\n", ""),
            DatasetError::BadMagic,
        );

        for bad in [
            "format-version 01",
            "format-version 0",
            "format-version +1",
            "format-version 1.0",
            "format-version  1",
            "format-version: 1",
            "format-version",
            "Format-version 1",
            "format-version 4294967296",
            "format-version 99999999999",
            "dataset-version 7",
        ] {
            rejects(
                &changed("format-version 1", bad),
                DatasetError::InvalidFormatVersion,
            );
        }
        for (text, found) in [("2", 2), ("10", 10), ("4294967295", u32::MAX)] {
            rejects(
                &changed("format-version 1", &format!("format-version {text}")),
                DatasetError::UnsupportedFormatVersion { found },
            );
        }

        for bad in [
            "dataset-version 0",
            "dataset-version 07",
            "dataset-version 4294967296",
            "dataset-version -1",
            "dataset-version 7a",
            "dataset-version",
            "dataset_version 7",
            "unicode-version 17.0.0",
        ] {
            rejects(
                &changed("dataset-version 7", bad),
                DatasetError::InvalidDatasetVersion,
            );
        }

        for bad in [
            "unicode-version 17.0",
            "unicode-version 17.0.0.0",
            "unicode-version 17",
            "unicode-version 017.0.0",
            "unicode-version 17.00.0",
            "unicode-version 17.0.1000",
            "unicode-version 17..0",
            "unicode-version .0.0",
            "unicode-version 17.0.",
            "unicode-version 17.0.x",
            "unicode-version v17.0.0",
            "unicode-version",
            "unicode 17.0.0",
            "[confusables]",
        ] {
            rejects(
                &changed("unicode-version 17.0.0", bad),
                DatasetError::InvalidUnicodeVersion,
            );
        }
    }

    #[test]
    fn rejects_section_problems() {
        rejects(
            &changed("[confusables]\n", ""),
            DatasetError::MissingSection { line: 5 },
        );
        rejects(
            &changed("[confusables]\n", "confusables\n"),
            DatasetError::MissingSection { line: 5 },
        );
        rejects(
            &changed("[confusables]", "[Confusables]"),
            DatasetError::UnknownSection { line: 5 },
        );
        rejects(
            &changed("[confusables]", "[scripts]"),
            DatasetError::UnknownSection { line: 5 },
        );
        rejects(
            &changed("[confusables]", "[confusables"),
            DatasetError::UnknownSection { line: 5 },
        );
        // The sections in the wrong order.
        rejects(
            &changed("[confusables]\n", "[idna2008]\n"),
            DatasetError::UnexpectedSection { line: 5 },
        );
        // A section repeated.
        rejects(
            &changed("0430;0061\n", "0430;0061\n[confusables]\n"),
            DatasetError::UnexpectedSection { line: 8 },
        );
        rejects(
            &changed("002D..002D;PVALID\n", "002D..002D;PVALID\n[idna2008]\n"),
            DatasetError::UnexpectedSection { line: 12 },
        );
        rejects(
            &changed("002D..002D;PVALID\n", "002D..002D;PVALID\n[confusables]\n"),
            DatasetError::UnexpectedSection { line: 12 },
        );
        // An unknown section, in either place.
        rejects(
            &changed("0430;0061\n", "0430;0061\n[extra]\n"),
            DatasetError::UnknownSection { line: 8 },
        );
        rejects(
            &changed("[idna2008]", "[idna2008 ]"),
            DatasetError::UnknownSection { line: 9 },
        );
        rejects(
            &changed("002D..002D;PVALID\n", "002D..002D;PVALID\n[extra]\n"),
            DatasetError::UnknownSection { line: 12 },
        );
        // Without the second section line the ranges read as mappings.
        rejects(
            &changed("[idna2008]\n", ""),
            DatasetError::InvalidMapping { line: 9 },
        );
    }

    #[test]
    fn rejects_code_points_that_are_not_in_their_one_spelling() {
        for (from, to, expected) in [
            // Lower case.
            (
                "0153;006F 0065",
                "0153;006f 0065",
                DatasetError::LowercaseHex { line: 6 },
            ),
            (
                "1F600;0031",
                "1f600;0031",
                DatasetError::LowercaseHex { line: 8 },
            ),
            (
                "002E..D7FF;",
                "002E..d7ff;",
                DatasetError::LowercaseHex { line: 12 },
            ),
            // Too few digits, or zeros beyond four digits.
            (
                "0430;0061",
                "430;0061",
                DatasetError::NonCanonicalCodePoint { line: 7 },
            ),
            (
                "0430;0061",
                "0430;61",
                DatasetError::NonCanonicalCodePoint { line: 7 },
            ),
            (
                "0430;0061",
                "00430;0061",
                DatasetError::NonCanonicalCodePoint { line: 7 },
            ),
            (
                "0430;0061",
                "0430;000061",
                DatasetError::NonCanonicalCodePoint { line: 7 },
            ),
            (
                "0430;0061",
                "0430;00000061",
                DatasetError::NonCanonicalCodePoint { line: 7 },
            ),
            (
                "1F600;0031",
                "01F600;0031",
                DatasetError::NonCanonicalCodePoint { line: 8 },
            ),
            (
                "0000..002C;",
                "0..002C;",
                DatasetError::NonCanonicalCodePoint { line: 10 },
            ),
            (
                "0000..002C;",
                "0000..02C;",
                DatasetError::NonCanonicalCodePoint { line: 10 },
            ),
            // Above the last code point.
            (
                "0430;0061",
                "0430;110000",
                DatasetError::CodePointOutOfRange { line: 7 },
            ),
            (
                "0430;0061",
                "0430;FFFFFFFFFFFFFFFFFFFF",
                DatasetError::CodePointOutOfRange { line: 7 },
            ),
            (
                "1F600;0031",
                "1F6000;0031",
                DatasetError::CodePointOutOfRange { line: 8 },
            ),
            (
                "10FFFF..10FFFF;",
                "10FFFF..110000;",
                DatasetError::CodePointOutOfRange { line: 14 },
            ),
        ] {
            rejects(&changed(from, to), expected);
        }
    }

    #[test]
    fn rejects_malformed_mappings() {
        for to in [
            "0430",
            "0430;",
            ";0061",
            "0430 0061",
            "0430; 0061",
            "0430 ;0061",
            "0430;0061;0062",
            "0430;0061  0062",
            "0430;0061,0062",
            "0430;U+0061",
            "0430;0x61",
            "0430;006G",
            "0430..0431;0061",
            " 0430;0061",
            "a",
        ] {
            rejects(
                &changed("0430;0061", to),
                DatasetError::InvalidMapping { line: 7 },
            );
        }
    }

    #[test]
    fn rejects_mappings_that_break_a_rule() {
        rejects(
            &changed("0430;0061", "D800;0061"),
            DatasetError::SurrogateInMapping { line: 7 },
        );
        rejects(
            &changed("0430;0061", "0430;DFFF"),
            DatasetError::SurrogateInMapping { line: 7 },
        );
        rejects(
            &changed("0430;0061", "0430;0061 DBFF 0062"),
            DatasetError::SurrogateInMapping { line: 7 },
        );
        rejects(
            &changed("0430;0061", "0430;0430"),
            DatasetError::IdentityMapping { line: 7 },
        );
        // A target that starts with the source but goes on is a real mapping.
        assert!(parse_str(&changed("0430;0061", "0430;0430 0061")).is_ok());

        rejects(
            &changed("0430;0061", "0153;0061"),
            DatasetError::DuplicateMapping { line: 7 },
        );
        rejects(
            &changed("0430;0061", "0152;0061"),
            DatasetError::MappingOutOfOrder { line: 7 },
        );
        // Order is numeric, not textual: 1F600 comes after FFFF.
        rejects(
            &changed("1F600;0031 10FFFD", "FFFF;0031\n1F600;0031\nFFFE;0031"),
            DatasetError::MappingOutOfOrder { line: 10 },
        );
        assert!(parse_str(&changed("1F600;0031 10FFFD", "FFFF;0031\n1F600;0031")).is_ok());
    }

    #[test]
    fn rejects_malformed_ranges() {
        for to in [
            "002D;PVALID",
            "002D..002D",
            "002D..002D PVALID",
            "002D..002D ;PVALID",
            "002D...002D;PVALID",
            "002D.002D;PVALID",
            "002D-002D;PVALID",
            "..002D;PVALID",
            "002D..;PVALID",
            "002D..002G;PVALID",
            " 002D..002D;PVALID",
        ] {
            rejects(
                &changed("002D..002D;PVALID", to),
                DatasetError::InvalidRange { line: 11 },
            );
        }
        for to in [
            "002D..002D;",
            "002D..002D; PVALID",
            "002D..002D;pvalid",
            "002D..002D;Pvalid",
            "002D..002D;CONTEXT0",
            "002D..002D;VALID",
            "002D..002D;PVALID;PVALID",
            "002D..002D;PVALID,",
        ] {
            rejects(
                &changed("002D..002D;PVALID", to),
                DatasetError::UnknownCategory { line: 11 },
            );
        }
    }

    #[test]
    fn rejects_ranges_that_break_a_rule() {
        rejects(
            &changed("002E..D7FF", "D7FF..002E"),
            DatasetError::ReversedRange { line: 12 },
        );
        // A gap: one code point has no category.
        rejects(
            &changed("002E..D7FF", "002F..D7FF"),
            DatasetError::RangeGap { line: 12 },
        );
        rejects(
            &changed("0000..002C", "0001..002C"),
            DatasetError::RangeGap { line: 10 },
        );
        // An overlap: one code point has two categories.
        rejects(
            &changed("002E..D7FF", "002D..D7FF"),
            DatasetError::RangeOverlap { line: 12 },
        );
        // A repeated range.
        rejects(
            &changed(
                "002D..002D;PVALID\n",
                "002D..002D;PVALID\n002D..002D;CONTEXTJ\n",
            ),
            DatasetError::RangeOverlap { line: 12 },
        );
        // Ranges out of order.
        rejects(
            &changed(
                "002D..002D;PVALID\n002E..D7FF;CONTEXTO\n",
                "002E..D7FF;CONTEXTO\n002D..002D;PVALID\n",
            ),
            DatasetError::RangeGap { line: 11 },
        );
        // Neighbours with the same category have to be one range.
        rejects(
            &changed("002D..002D;PVALID", "002D..002D;DISALLOWED"),
            DatasetError::UnmergedRanges { line: 11 },
        );
        rejects(
            &changed("002E..D7FF;CONTEXTO", "002E..D7FF;UNASSIGNED"),
            DatasetError::UnmergedRanges { line: 13 },
        );
        // The ranges stop before the last code point.
        rejects(
            &changed("10FFFF..10FFFF;CONTEXTJ\n", ""),
            DatasetError::UnexpectedEnd,
        );
    }

    /// The format gives every content one spelling. So a different byte
    /// string must either be rejected or parse to different content.
    #[test]
    fn no_single_byte_edit_gives_a_second_spelling() {
        let original = parse_str(SMALL).unwrap();
        let bytes = SMALL.as_bytes();
        let mut accepted = 0;

        let mut consider = |candidate: &[u8]| {
            if let Ok(dataset) = parse(candidate) {
                accepted += 1;
                assert_ne!(
                    dataset,
                    original,
                    "a second spelling of the same content: {:?}",
                    String::from_utf8_lossy(candidate)
                );
            }
        };

        for position in 0..bytes.len() {
            // Replace the byte with every other value.
            for value in 0..=255u8 {
                if value != bytes[position] {
                    let mut candidate = bytes.to_vec();
                    candidate[position] = value;
                    consider(&candidate);
                }
            }
            // Delete the byte.
            let mut candidate = bytes.to_vec();
            candidate.remove(position);
            consider(&candidate);
        }
        for position in 0..=bytes.len() {
            // Insert every value before the byte.
            for value in 0..=255u8 {
                let mut candidate = bytes.to_vec();
                candidate.insert(position, value);
                consider(&candidate);
            }
        }
        // Some edits give a valid file with other content, for example a
        // changed digit. The test is only meaningful if that happens.
        assert!(accepted > 0);
    }
}
