// SPDX-License-Identifier: AGPL-3.0-only

//! A reader for `IdnaTestV2.txt`, the UTS #46 conformance test file.
//!
//! The header of the file defines its format, and this reader follows that
//! header rule by rule:
//!
//! - A hash mark starts a comment, which runs to the end of the line. A line
//!   with nothing before its comment is not a test.
//! - Columns are separated by semicolons. Leading and trailing spaces and
//!   tabs in a column are ignored; no other character is.
//! - Column 1 is the source. Column 2 is the toUnicode value; blank means
//!   the same as the source. Column 3 is the toUnicode status; blank means no
//!   errors. Column 4 is the toAsciiN value; blank means the same as the
//!   toUnicode value. Column 5 is the toAsciiN status; blank means the same
//!   as the toUnicode status, and an explicit `[]` means no errors.
//! - In a value column, `""` is the empty string, which is not the same as a
//!   blank column.
//! - `\uXXXX` and `\x{XXXX}` are escaped characters.
//!
//! Columns 6 and 7 are for transitional processing, which is deprecated and
//! which this project does not implement. They are checked for form and not
//! kept.
//!
//! The header leaves three things open, and the reader decides them as
//! follows. A blank source is an error, because only the other value columns
//! are given a meaning for blank. A backslash that does not start one of the
//! two escapes is an error. A `\u` escape is a UTF-16 code unit, so a high
//! surrogate followed at once by a low one, both written with `\u`, is one
//! supplementary character; any other surrogate, in either notation, stays
//! in the string as a surrogate code point. The file says that some of its
//! source strings are ill-formed in exactly this way.

use std::fmt;

use crate::read_source;

/// The pinned test file, relative to `data/sources`.
pub const IDNA_TEST_V2: &str = "unicode/17.0.0/idna/IdnaTestV2.txt";

/// A string from the test file: a sequence of code points.
///
/// Almost every string in the file is well-formed Unicode. The exception is
/// a string with an escaped surrogate that is not half of a pair. Such a
/// string cannot be a Rust `str`, so the code points are kept as numbers and
/// [`TestString::to_bytes`] gives the bytes to feed to a byte-level entry
/// point.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct TestString {
    code_points: Vec<u32>,
}

impl TestString {
    /// The code points of the string, in order. Each is at most U+10FFFF; a
    /// value from U+D800 to U+DFFF is an unpaired surrogate.
    pub fn code_points(&self) -> &[u32] {
        &self.code_points
    }

    /// Whether the string has no code points.
    pub fn is_empty(&self) -> bool {
        self.code_points.is_empty()
    }

    /// Whether the string has no unpaired surrogate, that is, whether it is
    /// a sequence of Unicode scalar values.
    pub fn is_well_formed(&self) -> bool {
        !self.code_points.iter().copied().any(is_surrogate)
    }

    /// The string as text, or `None` if it has an unpaired surrogate.
    pub fn to_text(&self) -> Option<String> {
        self.code_points
            .iter()
            .map(|&code_point| char::from_u32(code_point))
            .collect()
    }

    /// The string as bytes.
    ///
    /// A well-formed string gives its UTF-8 encoding. An unpaired surrogate
    /// gives the three bytes that the UTF-8 bit layout produces for its code
    /// point (for U+D900: `ED A4 80`). No well-formed UTF-8 contains that
    /// sequence, so the result is ill-formed exactly where the surrogate is.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.code_points.len());
        for &code_point in &self.code_points {
            match char::from_u32(code_point) {
                Some(c) => {
                    let mut buffer = [0; 4];
                    bytes.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
                }
                // Only a surrogate gets here: `unescape` admits nothing above
                // U+10FFFF. The masks keep each value within one byte.
                None => bytes.extend_from_slice(&[
                    0xE0 | ((code_point >> 12) & 0x0F) as u8,
                    0x80 | ((code_point >> 6) & 0x3F) as u8,
                    0x80 | (code_point & 0x3F) as u8,
                ]),
            }
        }
        bytes
    }
}

impl From<&str> for TestString {
    fn from(text: &str) -> Self {
        TestString {
            code_points: text.chars().map(u32::from).collect(),
        }
    }
}

/// Printable ASCII as it is, and every other code point as `\u{…}`, so that
/// a failure message shows invisible characters and surrogates.
impl fmt::Debug for TestString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("\"")?;
        for &code_point in &self.code_points {
            match char::from_u32(code_point) {
                Some(c) if (' '..='~').contains(&c) && c != '"' && c != '\\' => {
                    write!(f, "{c}")?;
                }
                _ => write!(f, "\\u{{{code_point:04X}}}")?,
            }
        }
        f.write_str("\"")
    }
}

/// One test of `IdnaTestV2.txt`, with the blank columns already replaced by
/// what the header says they stand for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdnaTest {
    /// The 1-based number of the line in the file.
    pub line: usize,
    /// Column 1: the string to process.
    pub source: TestString,
    /// Column 2: the result of toUnicode, including when it reports an error.
    /// See [`Self::matches_to_unicode`] for the comparison rule.
    pub to_unicode: TestString,
    /// Column 3: the status codes of toUnicode. Empty means no error.
    pub to_unicode_status: Vec<String>,
    /// Column 4: the result of toASCII without transitional processing. It
    /// is meaningful as an exact value only when `to_ascii_n_status` is
    /// empty.
    pub to_ascii_n: TestString,
    /// Column 5: the status codes of that toASCII. Empty means no error.
    pub to_ascii_n_status: Vec<String>,
}

impl IdnaTest {
    /// Whether toUnicode must report an error for this source.
    pub fn to_unicode_expects_error(&self) -> bool {
        !self.to_unicode_status.is_empty()
    }

    /// Compares the returned string to column 2, independently of the
    /// returned status. On an error row, U+FFFD in the *actual* string can
    /// stand for one expected character. A success must match exactly.
    ///
    /// An unpaired surrogate is not a character Rust can return. Its three
    /// bytes from [`TestString::to_bytes`] are three separate ill-formed
    /// UTF-8 subparts, so the byte API must show exactly three U+FFFDs there.
    pub fn matches_to_unicode(&self, actual: &str) -> bool {
        let mut chars = actual.chars();
        for &expected in self.to_unicode.code_points() {
            let Some(c) = chars.next() else {
                return false;
            };
            if u32::from(c) == expected {
                continue;
            }
            if c != char::REPLACEMENT_CHARACTER || !self.to_unicode_expects_error() {
                return false;
            }
            if is_surrogate(expected)
                && !chars.by_ref().take(2).eq([char::REPLACEMENT_CHARACTER; 2])
            {
                return false;
            }
        }
        chars.next().is_none()
    }

    /// Whether toASCII, without transitional processing, must report an
    /// error for this source.
    pub fn to_ascii_n_expects_error(&self) -> bool {
        !self.to_ascii_n_status.is_empty()
    }
}

/// What is wrong with a line of the test file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemKind {
    /// The line does not have seven columns.
    ColumnCount {
        /// The number of columns the line has.
        found: usize,
    },
    /// Column 1 is blank. The header gives a blank source no meaning.
    BlankSource,
    /// A value column has a backslash that does not start `\uXXXX` with four
    /// hexadecimal digits or `\x{…}` with one to six, or the escape names a
    /// value above U+10FFFF.
    BadEscape {
        /// The 1-based column.
        column: usize,
    },
    /// A status column is neither blank nor a bracketed, comma-separated
    /// list of status codes such as `[B5, B6]`.
    BadStatus {
        /// The 1-based column.
        column: usize,
    },
}

/// A line of the test file that does not follow the format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// The 1-based number of the line.
    pub line: usize,
    /// What is wrong with it.
    pub kind: ProblemKind,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match &self.kind {
            ProblemKind::ColumnCount { found } => {
                write!(f, "{found} columns where 7 are expected")
            }
            ProblemKind::BlankSource => f.write_str("the source column is blank"),
            ProblemKind::BadEscape { column } => {
                write!(f, "column {column} has a malformed escape")
            }
            ProblemKind::BadStatus { column } => {
                write!(f, "column {column} is not a status list")
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// Reads the pinned `IdnaTestV2.txt`.
///
/// # Panics
///
/// Panics if the file cannot be read or does not follow its own format.
pub fn read_pinned() -> Vec<IdnaTest> {
    parse(&read_source(IDNA_TEST_V2)).unwrap_or_else(|e| panic!("{IDNA_TEST_V2}: {e}"))
}

/// Parses the text of an `IdnaTestV2.txt` file into its tests, in file
/// order.
pub fn parse(text: &str) -> Result<Vec<IdnaTest>, ParseError> {
    let mut tests = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        if let Some(test) = parse_line(line, raw).map_err(|kind| ParseError { line, kind })? {
            tests.push(test);
        }
    }
    Ok(tests)
}

/// Parses one line. `Ok(None)` is a line that holds no test.
fn parse_line(line: usize, raw: &str) -> Result<Option<IdnaTest>, ProblemKind> {
    let data = raw.split('#').next().unwrap_or("");
    if trim(data).is_empty() {
        return Ok(None);
    }
    let columns: Vec<&str> = data.split(';').map(trim).collect();
    let &[source, to_unicode, to_unicode_status, to_ascii_n, to_ascii_n_status, to_ascii_t, to_ascii_t_status] =
        columns.as_slice()
    else {
        return Err(ProblemKind::ColumnCount {
            found: columns.len(),
        });
    };

    if source.is_empty() {
        return Err(ProblemKind::BlankSource);
    }
    let source = value(source, 1)?;
    let to_unicode = match to_unicode {
        "" => source.clone(),
        field => value(field, 2)?,
    };
    let to_unicode_status = match to_unicode_status {
        "" => Vec::new(),
        field => status(field, 3)?,
    };
    let to_ascii_n = match to_ascii_n {
        "" => to_unicode.clone(),
        field => value(field, 4)?,
    };
    let to_ascii_n_status = match to_ascii_n_status {
        "" => to_unicode_status.clone(),
        field => status(field, 5)?,
    };
    // Transitional processing: checked for form only.
    if !to_ascii_t.is_empty() {
        value(to_ascii_t, 6)?;
    }
    if !to_ascii_t_status.is_empty() {
        status(to_ascii_t_status, 7)?;
    }

    Ok(Some(IdnaTest {
        line,
        source,
        to_unicode,
        to_unicode_status,
        to_ascii_n,
        to_ascii_n_status,
    }))
}

/// Removes the leading and trailing spaces and tabs, and nothing else. The
/// header names exactly these two characters, so a no-break space or an
/// ideographic space at the edge of a column stays part of the value.
fn trim(column: &str) -> &str {
    column.trim_matches([' ', '\t'])
}

fn is_surrogate(code_point: u32) -> bool {
    (0xD800..=0xDFFF).contains(&code_point)
}

/// A value column that is not blank.
fn value(field: &str, column: usize) -> Result<TestString, ProblemKind> {
    unescape(field).ok_or(ProblemKind::BadEscape { column })
}

/// Replaces the escapes in a value column. `None` is a malformed escape.
fn unescape(field: &str) -> Option<TestString> {
    if field == "\"\"" {
        return Some(TestString {
            code_points: Vec::new(),
        });
    }
    let mut code_points: Vec<u32> = Vec::new();
    // Whether the last code point pushed is a high surrogate written as a
    // `\u` escape, which a following `\u` low surrogate completes.
    let mut open_pair = false;
    let mut chars = field.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            code_points.push(u32::from(c));
            open_pair = false;
            continue;
        }
        match chars.next()? {
            'u' => {
                let mut unit = 0;
                for _ in 0..4 {
                    unit = unit * 16 + chars.next()?.to_digit(16)?;
                }
                let high = code_points.last().copied().filter(|_| open_pair);
                match high {
                    Some(high) if (0xDC00..=0xDFFF).contains(&unit) => {
                        code_points.pop();
                        code_points.push(0x10000 + ((high - 0xD800) << 10) + (unit - 0xDC00));
                        open_pair = false;
                    }
                    _ => {
                        code_points.push(unit);
                        open_pair = (0xD800..=0xDBFF).contains(&unit);
                    }
                }
            }
            'x' => {
                if chars.next()? != '{' {
                    return None;
                }
                let mut code_point = 0;
                let mut digits = 0;
                loop {
                    let c = chars.next()?;
                    if c == '}' {
                        break;
                    }
                    code_point = code_point * 16 + c.to_digit(16)?;
                    digits += 1;
                    if digits > 6 {
                        return None;
                    }
                }
                if digits == 0 || code_point > 0x10FFFF {
                    return None;
                }
                code_points.push(code_point);
                open_pair = false;
            }
            _ => return None,
        }
    }
    Some(TestString { code_points })
}

/// A status column that is not blank.
fn status(field: &str, column: usize) -> Result<Vec<String>, ProblemKind> {
    parse_status(field).ok_or(ProblemKind::BadStatus { column })
}

/// Parses `[]` or `[B5, B6]`. `None` is anything else.
fn parse_status(field: &str) -> Option<Vec<String>> {
    let inner = trim(field.strip_prefix('[')?.strip_suffix(']')?);
    if inner.is_empty() {
        return Some(Vec::new());
    }
    inner
        .split(',')
        .map(|code| {
            let code = trim(code);
            is_status_code(code).then(|| code.to_string())
        })
        .collect()
}

/// Whether `code` has the form of the status codes the header lists: one of
/// the letters P, V, U, A, B, C and X, then a number, then optionally an
/// underscore and another number, as in `B5` and `A4_2`.
fn is_status_code(code: &str) -> bool {
    let mut parts = code.split('_');
    let Some(step) = parts.next() else {
        return false;
    };
    let mut step_chars = step.chars();
    let letter_ok = step_chars
        .next()
        .is_some_and(|letter| "PVUABCX".contains(letter));
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    letter_ok
        && is_number(step_chars.as_str())
        && parts.next().is_none_or(is_number)
        && parts.next().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(line: &str) -> IdnaTest {
        let mut tests = parse(line).expect("the line parses");
        assert_eq!(tests.len(), 1, "{line:?}");
        tests.remove(0)
    }

    fn problem(line: &str) -> ProblemKind {
        parse(line).expect_err("the line is rejected").kind
    }

    fn text(string: &TestString) -> String {
        string.to_text().expect("a well-formed string")
    }

    fn codes(list: &[&str]) -> Vec<String> {
        list.iter().map(|code| code.to_string()).collect()
    }

    #[test]
    fn every_column_given() {
        let test = one("Faß.de; faß.de; [B1]; xn--fa-hia.de; [V2, A4_2]; fass.de; [P4] # faß.de");
        assert_eq!(test.line, 1);
        assert_eq!(text(&test.source), "Faß.de");
        assert_eq!(text(&test.to_unicode), "faß.de");
        assert_eq!(test.to_unicode_status, codes(&["B1"]));
        assert_eq!(text(&test.to_ascii_n), "xn--fa-hia.de");
        assert_eq!(test.to_ascii_n_status, codes(&["V2", "A4_2"]));
        assert!(test.to_unicode_expects_error());
        assert!(test.to_ascii_n_expects_error());
    }

    #[test]
    fn a_blank_to_unicode_is_the_source() {
        let test = one("fass.de; ; ; ; ; ;  # fass.de");
        assert_eq!(text(&test.to_unicode), "fass.de");
        assert_eq!(text(&test.to_ascii_n), "fass.de");
        assert!(test.to_unicode_status.is_empty());
        assert!(test.to_ascii_n_status.is_empty());
        assert!(!test.to_unicode_expects_error());
        assert!(!test.to_ascii_n_expects_error());
    }

    #[test]
    fn only_an_actual_replacement_on_an_error_row_is_a_wildcard() {
        let test = one("a\\x{F0000}b; ; [V7]; ; ; ;");
        assert!(test.matches_to_unicode("a\u{F0000}b"));
        assert!(test.matches_to_unicode("a\u{FFFD}b"));
        for wrong in [
            "axb",
            "a\u{FFFD}c",
            "a\u{FFFD}",
            "a\u{FFFD}bc",
            "a\u{FFFD}\u{FFFD}b",
        ] {
            assert!(!test.matches_to_unicode(wrong), "{wrong:?}");
        }
        let two = one("a__b; ; [U1]; ; ; ;");
        assert!(two.matches_to_unicode("a\u{FFFD}\u{FFFD}b"));
        assert!(!two.matches_to_unicode("a\u{FFFD}b"));
        assert!(!one("a\\uFFFDb; ; [V7]; ; ; ;").matches_to_unicode("axb"));
        assert!(!one("axb; ; ; ; ; ;").matches_to_unicode("a\u{FFFD}b"));
        assert!(!one("xn--; \"\"; [P4]; ; ; ;").matches_to_unicode("\u{FFFD}"));
    }

    #[test]
    fn surrogate_comparison_requires_the_lossy_byte_representation_in_place() {
        let test = one("A\\uD900Z; a\\uD900z; [V7]; ; [V7, A3]; ;");
        assert!(test.matches_to_unicode("a\u{FFFD}\u{FFFD}\u{FFFD}z"));
        assert!(!test.matches_to_unicode("a\u{FFFD}z"));
        assert!(!test.matches_to_unicode("a\u{FFFD}x\u{FFFD}z"));
        assert!(!test.matches_to_unicode("a\u{FFFD}\u{FFFD}\u{FFFD}Z"));
        assert!(!test.matches_to_unicode("a\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}z"));
    }

    #[test]
    fn a_blank_to_ascii_is_the_to_unicode_value_not_the_source() {
        let test = one("A.B; a.b; ; ; ; ;");
        assert_eq!(text(&test.source), "A.B");
        assert_eq!(text(&test.to_ascii_n), "a.b");
    }

    #[test]
    fn a_blank_to_ascii_status_is_the_to_unicode_status() {
        let test = one("a; ; [B5, B6]; ; ; ;");
        assert_eq!(test.to_ascii_n_status, codes(&["B5", "B6"]));
    }

    #[test]
    fn an_explicit_empty_list_overrides_the_inherited_status() {
        let test = one("a; ; [X4_2]; ; []; ;");
        assert_eq!(test.to_unicode_status, codes(&["X4_2"]));
        assert!(test.to_ascii_n_status.is_empty());
        let test = one("a; ; []; ; [A4_1]; ;");
        assert!(test.to_unicode_status.is_empty());
        assert_eq!(test.to_ascii_n_status, codes(&["A4_1"]));
    }

    #[test]
    fn two_quotation_marks_are_the_empty_string_in_every_value_column() {
        let test = one("\"\"; ; [X4_2]; ; [A4_1, A4_2]; ;  # ");
        assert!(test.source.is_empty());
        assert!(test.to_unicode.is_empty());
        assert!(test.to_ascii_n.is_empty());

        let test = one("xn--; \"\"; [P4, X4_2]; ; [P4, A4_1, A4_2]; ;");
        assert_eq!(text(&test.source), "xn--");
        assert!(test.to_unicode.is_empty());
        assert!(test.to_ascii_n.is_empty());

        let test = one("\\u200C; ; [C1]; \"\"; [A4_1, A4_2]; ;");
        assert_eq!(test.to_unicode.code_points(), [0x200C]);
        assert!(test.to_ascii_n.is_empty());
    }

    #[test]
    fn quotation_marks_inside_a_longer_value_are_characters() {
        let test = one("a\"\"; ; [U1]; ; ; ;");
        assert_eq!(text(&test.source), "a\"\"");
    }

    #[test]
    fn only_spaces_and_tabs_are_trimmed() {
        let test = one("\t a b \t;\t;\t;\t;\t;\t;\t");
        assert_eq!(text(&test.source), "a b");
        // U+00A0 and U+3000 are white space, but the header does not name
        // them, so they are part of the value.
        let test = one(" \u{A0}a\u{3000} ; ; ; ; ; ;");
        assert_eq!(text(&test.source), "\u{A0}a\u{3000}");
        assert_eq!(text(&test.to_unicode), "\u{A0}a\u{3000}");
    }

    #[test]
    fn a_hash_mark_ends_the_data() {
        let test = one("a; ; ; ; ; ; # b; c; [B1]; # more");
        assert_eq!(text(&test.source), "a");
        assert!(test.to_unicode_status.is_empty());
        // The last column needs no semicolon after it.
        let test = one("a; ; ; ; ; b; [A4_2] # comment");
        assert_eq!(text(&test.source), "a");
    }

    #[test]
    fn comments_and_blank_lines_hold_no_test_and_still_count_as_lines() {
        let tests = parse("# header\n\n   \t# indented comment\na; ; ; ; ; ;\n\nb; ; ; ; ; ;\n")
            .expect("the text parses");
        let lines: Vec<usize> = tests.iter().map(|test| test.line).collect();
        assert_eq!(lines, [4, 6]);
        assert!(parse("").expect("empty text parses").is_empty());
    }

    #[test]
    fn backslash_u_takes_exactly_four_digits() {
        let test = one("a\\u0308\\u200Cb\\u00e9; ; ; ; ; ;");
        assert_eq!(test.source.code_points(), [0x61, 0x308, 0x200C, 0x62, 0xE9]);
        // A fifth digit is an ordinary character.
        let test = one("\\u00410; ; ; ; ; ;");
        assert_eq!(text(&test.source), "A0");
    }

    #[test]
    fn backslash_x_takes_one_to_six_digits_in_braces() {
        let test = one("\\x{A}\\x{1F600}\\x{10FFFF}\\x{00e9}; ; ; ; ; ;");
        assert_eq!(test.source.code_points(), [0xA, 0x1F600, 0x10FFFF, 0xE9]);
    }

    #[test]
    fn a_surrogate_pair_written_with_backslash_u_is_one_character() {
        let test = one("\\uD83D\\uDE00; ; ; ; ; ;");
        assert_eq!(test.source.code_points(), [0x1F600]);
        assert!(test.source.is_well_formed());
        assert_eq!(text(&test.source), "\u{1F600}");
        assert_eq!(test.source.to_bytes(), "\u{1F600}".as_bytes());
    }

    #[test]
    fn an_unpaired_surrogate_is_kept_as_ill_formed_bytes() {
        let test = one("a\\uD900z; ; [V7]; ; [V7, A3]; ;  # az");
        assert_eq!(test.source.code_points(), [0x61, 0xD900, 0x7A]);
        assert!(!test.source.is_well_formed());
        assert_eq!(test.source.to_text(), None);
        let bytes = test.source.to_bytes();
        assert_eq!(bytes, [0x61, 0xED, 0xA4, 0x80, 0x7A]);
        let error = std::str::from_utf8(&bytes).expect_err("the bytes are ill-formed");
        assert_eq!(error.valid_up_to(), 1);
        // The blank columns inherit the ill-formed string unchanged.
        assert_eq!(test.to_unicode, test.source);
        assert_eq!(test.to_ascii_n, test.source);
    }

    #[test]
    fn surrogates_that_do_not_form_a_backslash_u_pair_stay_apart() {
        // A low surrogate alone, and a low one before a high one.
        let test = one("\\uDE00\\uD83D; ; [V7]; ; ; ;");
        assert_eq!(test.source.code_points(), [0xDE00, 0xD83D]);
        // Two high surrogates, then a low one: only the second high pairs.
        let test = one("\\uD83D\\uD83D\\uDE00; ; [V7]; ; ; ;");
        assert_eq!(test.source.code_points(), [0xD83D, 0x1F600]);
        // A character between the two halves.
        let test = one("\\uD83Da\\uDE00; ; [V7]; ; ; ;");
        assert_eq!(test.source.code_points(), [0xD83D, 0x61, 0xDE00]);
        // `\x{…}` names a code point, not a code unit, so it never pairs.
        let test = one("\\x{D83D}\\x{DE00}; ; [V7]; ; ; ;");
        assert_eq!(test.source.code_points(), [0xD83D, 0xDE00]);
        let test = one("\\x{D83D}\\uDE00; ; [V7]; ; ; ;");
        assert_eq!(test.source.code_points(), [0xD83D, 0xDE00]);
        let test = one("\\uD83D\\x{DE00}; ; [V7]; ; ; ;");
        assert_eq!(test.source.code_points(), [0xD83D, 0xDE00]);
        // A raw supplementary character after a high surrogate is itself.
        let test = one("\\uD83D\u{1F600}; ; [V7]; ; ; ;");
        assert_eq!(test.source.code_points(), [0xD83D, 0x1F600]);
    }

    #[test]
    fn each_surrogate_becomes_three_bytes_no_decoder_accepts() {
        for code_point in [0xD800, 0xDBFF, 0xDC00, 0xDFFF] {
            let string = TestString {
                code_points: vec![code_point],
            };
            let bytes = string.to_bytes();
            assert_eq!(bytes.len(), 3);
            assert_eq!(bytes[0], 0xED);
            assert!(std::str::from_utf8(&bytes).is_err(), "U+{code_point:04X}");
            // The bytes carry the code point in the UTF-8 bit layout.
            let decoded = (u32::from(bytes[0] & 0x0F) << 12)
                | (u32::from(bytes[1] & 0x3F) << 6)
                | u32::from(bytes[2] & 0x3F);
            assert_eq!(decoded, code_point);
        }
    }

    #[test]
    fn malformed_escapes_are_rejected() {
        for field in [
            "\\",
            "a\\",
            "\\q",
            "\\\\",
            "\\U0041",
            "\\u",
            "\\u004",
            "\\u00G1",
            "\\x",
            "\\x41",
            "\\x{}",
            "\\x{41",
            "\\x{4G}",
            "\\x{110000}",
            "\\x{0000041}",
            "\\X{41}",
        ] {
            assert_eq!(
                problem(&format!("{field}; ; ; ; ; ;")),
                ProblemKind::BadEscape { column: 1 },
                "{field:?}"
            );
        }
        assert_eq!(
            problem("a; \\q; ; ; ; ;"),
            ProblemKind::BadEscape { column: 2 }
        );
        assert_eq!(
            problem("a; ; ; \\q; ; ;"),
            ProblemKind::BadEscape { column: 4 }
        );
        assert_eq!(
            problem("a; ; ; ; ; \\q;"),
            ProblemKind::BadEscape { column: 6 }
        );
    }

    #[test]
    fn malformed_status_lists_are_rejected() {
        for field in [
            "B1", "[B1", "B1]", "[B1,]", "[,B1]", "[B1,,B2]", "[b1]", "[B]", "[1]", "[Z1]",
            "[B1_]", "[B_1]", "[A4_2_1]", "[B1 B2]", "[A4_x]", "[[B1]]",
        ] {
            assert_eq!(
                problem(&format!("a; ; {field}; ; ; ;")),
                ProblemKind::BadStatus { column: 3 },
                "{field:?}"
            );
        }
        assert_eq!(
            problem("a; ; ; ; nonsense; ;"),
            ProblemKind::BadStatus { column: 5 }
        );
        assert_eq!(
            problem("a; ; ; ; ; ; nonsense"),
            ProblemKind::BadStatus { column: 7 }
        );
    }

    #[test]
    fn status_lists_allow_spaces_around_codes() {
        let test = one("a; ; [ B1 ,\tV6,A4_2 ]; ; [ ]; ;");
        assert_eq!(test.to_unicode_status, codes(&["B1", "V6", "A4_2"]));
        assert!(test.to_ascii_n_status.is_empty());
    }

    #[test]
    fn a_line_must_have_seven_columns() {
        assert_eq!(problem("a; ; ; ; ;"), ProblemKind::ColumnCount { found: 6 });
        assert_eq!(
            problem("a; ; ; ; ; ; ;"),
            ProblemKind::ColumnCount { found: 8 }
        );
        assert_eq!(problem("a"), ProblemKind::ColumnCount { found: 1 });
    }

    #[test]
    fn a_blank_source_is_rejected() {
        assert_eq!(problem("; a; ; ; ; ;"), ProblemKind::BlankSource);
        assert_eq!(problem(" \t ; ; ; ; ; ;"), ProblemKind::BlankSource);
    }

    #[test]
    fn an_error_names_its_line() {
        let error = parse("# comment\na; ; ; ; ; ;\nb; ; nonsense; ; ; ;\n").expect_err("line 3");
        assert_eq!(error.line, 3);
        assert_eq!(error.kind, ProblemKind::BadStatus { column: 3 });
        assert_eq!(error.to_string(), "line 3: column 3 is not a status list");
    }

    #[test]
    fn debug_output_shows_what_cannot_be_seen() {
        let test = one("a\\u200C\\uD900\"\\x{1F600}; ; [V7]; ; ; ;");
        assert_eq!(
            format!("{:?}", test.source),
            "\"a\\u{200C}\\u{D900}\\u{0022}\\u{1F600}\""
        );
    }

    #[test]
    fn a_test_string_from_text_has_its_characters() {
        let string = TestString::from("a\u{E9}\u{1F600}");
        assert_eq!(string.code_points(), [0x61, 0xE9, 0x1F600]);
        assert_eq!(string.to_bytes(), "a\u{E9}\u{1F600}".as_bytes());
    }

    // What follows reads the pinned file. Every number was first counted by
    // a separate script that shares no code with this reader.

    #[test]
    fn the_pinned_file_has_6391_tests() {
        let tests = read_pinned();
        assert_eq!(tests.len(), 6391);
        assert_eq!(tests.first().map(|test| test.line), Some(106));
        assert_eq!(tests.last().map(|test| test.line), Some(6508));
        let mut lines: Vec<usize> = tests.iter().map(|test| test.line).collect();
        lines.dedup();
        assert_eq!(lines.len(), 6391, "each line gives one test");
        assert!(lines.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn the_pinned_file_expects_these_many_errors() {
        let tests = read_pinned();
        let count = |f: fn(&IdnaTest) -> bool| tests.iter().filter(|test| f(test)).count();
        assert_eq!(count(IdnaTest::to_unicode_expects_error), 5730);
        assert_eq!(count(|test| !test.to_unicode_expects_error()), 661);
        assert_eq!(count(IdnaTest::to_ascii_n_expects_error), 5842);
        assert_eq!(count(|test| !test.to_ascii_n_expects_error()), 549);
        // The lines whose only toUnicode status is X4_2, the empty label.
        assert_eq!(count(|test| test.to_unicode_status == ["X4_2"]), 50);
        assert_eq!(
            count(|test| test.to_unicode_status.iter().any(|code| code == "X4_2")),
            271
        );
        // A toASCII result that is expected without error is always ASCII.
        assert_eq!(
            count(|test| !test.to_ascii_n_expects_error()
                && test.to_ascii_n.code_points().iter().any(|&c| c > 0x7F)),
            0
        );
    }

    #[test]
    fn the_pinned_file_has_two_ill_formed_sources() {
        let tests = read_pinned();
        let ill_formed: Vec<&IdnaTest> = tests
            .iter()
            .filter(|test| !test.source.is_well_formed())
            .collect();
        let lines: Vec<usize> = ill_formed.iter().map(|test| test.line).collect();
        assert_eq!(lines, [548, 549]);
        assert_eq!(ill_formed[0].source.code_points(), [0x61, 0xD900, 0x7A]);
        assert_eq!(ill_formed[1].source.code_points(), [0x41, 0xD900, 0x5A]);
        for test in ill_formed {
            assert_eq!(test.to_unicode.code_points(), [0x61, 0xD900, 0x7A]);
            assert_eq!(test.to_unicode_status, codes(&["V7"]));
            assert_eq!(test.to_ascii_n_status, codes(&["V7", "A3"]));
        }
        // No other column of any line is ill-formed.
        assert_eq!(
            tests
                .iter()
                .filter(
                    |test| !test.to_unicode.is_well_formed() || !test.to_ascii_n.is_well_formed()
                )
                .count(),
            2
        );
    }

    #[test]
    fn known_lines_of_the_pinned_file() {
        let tests = read_pinned();
        let at = |line: usize| {
            tests
                .iter()
                .find(|test| test.line == line)
                .unwrap_or_else(|| panic!("no test on line {line}"))
        };

        // fass.de; ; ; ; ; ;
        let test = at(106);
        assert_eq!(text(&test.source), "fass.de");
        assert_eq!(text(&test.to_unicode), "fass.de");
        assert_eq!(text(&test.to_ascii_n), "fass.de");
        assert!(test.to_unicode_status.is_empty() && test.to_ascii_n_status.is_empty());

        // Faß.de; faß.de; ; xn--fa-hia.de; ; fass.de;
        let test = at(108);
        assert_eq!(text(&test.source), "Faß.de");
        assert_eq!(text(&test.to_unicode), "faß.de");
        assert_eq!(text(&test.to_ascii_n), "xn--fa-hia.de");

        // ""; ; [X4_2]; ; [A4_1, A4_2]; ;
        let test = at(204);
        assert!(test.source.is_empty() && test.to_unicode.is_empty());
        assert_eq!(test.to_unicode_status, codes(&["X4_2"]));
        assert_eq!(test.to_ascii_n_status, codes(&["A4_1", "A4_2"]));

        // xn--; ""; [P4, X4_2]; ; [P4, A4_1, A4_2]; ;
        let test = at(550);
        assert_eq!(text(&test.source), "xn--");
        assert!(test.to_unicode.is_empty() && test.to_ascii_n.is_empty());
        assert_eq!(test.to_unicode_status, codes(&["P4", "X4_2"]));

        // a..c; ; [X4_2]; ; [A4_2]; ;
        let test = at(410);
        assert_eq!(text(&test.to_unicode), "a..c");
        assert_eq!(test.to_unicode_status, codes(&["X4_2"]));
        assert_eq!(test.to_ascii_n_status, codes(&["A4_2"]));
    }
}
