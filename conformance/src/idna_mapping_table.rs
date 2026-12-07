// SPDX-License-Identifier: AGPL-3.0-only

//! A reader for the IDNA2008 status markers in `IdnaMappingTable.txt`.
//!
//! UTS #46 section 5 defines the file: semicolon-separated fields with a
//! hash mark starting a comment. Field 0 is a code point or a range, field 1
//! is the status, field 2 is the mapping, and field 3 is the IDNA2008
//! status, which is `NV8`, `XV8` or absent. A character marked `NV8` is
//! valid in UTS #46 but excluded by IDNA2008 in every Unicode version; one
//! marked `XV8` is excluded by IDNA2008 in the file's Unicode version.
//!
//! The header of `IdnaTestV2.txt` uses these markers to define the tests an
//! IDNA2008 implementation skips: every line whose toUnicode value has a
//! marked character.
//!
//! Only field 3 is kept. The other fields are checked, so that a file in
//! another shape is refused instead of being read as having no markers: the
//! status is one of the five the specification lists, a marker comes only
//! with the status `valid`, and the lines cover U+0000 to U+10FFFF in
//! ascending order with no gap and no overlap.

use std::fmt;

use crate::read_source;

/// The pinned mapping table, relative to `data/sources`.
pub const IDNA_MAPPING_TABLE: &str = "unicode/17.0.0/idna/IdnaMappingTable.txt";

/// The line of the pinned table's header that states its Unicode version.
pub const VERSION_LINE: &str = "# Version: 17.0.0";

const MAX_CODE_POINT: u32 = 0x10FFFF;

/// The IDNA2008 status of a code point in `IdnaMappingTable.txt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Idna2008Marker {
    /// `NV8`: valid in UTS #46, excluded by IDNA2008 in all versions of
    /// Unicode.
    Nv8,
    /// `XV8`: valid in UTS #46, excluded by IDNA2008 in this version of
    /// Unicode.
    Xv8,
}

/// The marked code points of one `IdnaMappingTable.txt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Idna2008Markers {
    /// Marked ranges as `(first, last, marker)`, ascending and disjoint.
    ranges: Vec<(u32, u32, Idna2008Marker)>,
    /// The number of data lines in the file.
    data_lines: usize,
}

/// A line of the mapping table that does not follow the format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// The 1-based number of the line; for [`ProblemKind::Incomplete`], one
    /// more than the number of lines.
    pub line: usize,
    /// What is wrong with it.
    pub kind: ProblemKind,
}

/// What is wrong with a line of the mapping table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemKind {
    /// The line has fewer than two or more than four fields.
    FieldCount,
    /// Field 0 is not a code point or a `first..last` range in hexadecimal,
    /// or the range runs backwards or beyond U+10FFFF.
    BadCodePoints,
    /// The line does not start at the code point after the previous line's
    /// last one, or the first line does not start at U+0000.
    NotContiguous,
    /// Field 1 is not `valid`, `ignored`, `mapped`, `deviation` or
    /// `disallowed`.
    UnknownStatus,
    /// Field 3 is neither blank, `NV8` nor `XV8`.
    UnknownMarker,
    /// Field 3 has a marker on a line whose status is not `valid`.
    MarkerWithoutValid,
    /// The file ends before U+10FFFF.
    Incomplete,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            ProblemKind::FieldCount => "not two to four fields",
            ProblemKind::BadCodePoints => "field 0 is not a code point or a range",
            ProblemKind::NotContiguous => "does not follow on from the line before",
            ProblemKind::UnknownStatus => "field 1 is not a known status",
            ProblemKind::UnknownMarker => "field 3 is not NV8 or XV8",
            ProblemKind::MarkerWithoutValid => "a marker on a status other than valid",
            ProblemKind::Incomplete => "the table ends before U+10FFFF",
        };
        write!(f, "line {}: {what}", self.line)
    }
}

impl std::error::Error for ParseError {}

impl Idna2008Markers {
    /// Reads the pinned `IdnaMappingTable.txt`, after checking that its
    /// header states Unicode 17.0.0.
    ///
    /// # Panics
    ///
    /// Panics if the file cannot be read, is the table of another Unicode
    /// version or does not follow its format.
    pub fn read_pinned() -> Idna2008Markers {
        let text = read_source(IDNA_MAPPING_TABLE);
        if let Err(problem) = check_version(&text) {
            panic!("{IDNA_MAPPING_TABLE}: {problem}");
        }
        Idna2008Markers::parse(&text).unwrap_or_else(|e| panic!("{IDNA_MAPPING_TABLE}: {e}"))
    }

    /// Parses the text of an `IdnaMappingTable.txt` file.
    pub fn parse(text: &str) -> Result<Idna2008Markers, ParseError> {
        let mut ranges: Vec<(u32, u32, Idna2008Marker)> = Vec::new();
        let mut data_lines = 0;
        // The code point the next data line has to start at.
        let mut next = Some(0);
        let mut line = 0;
        for (index, raw) in text.lines().enumerate() {
            line = index + 1;
            let fail = |kind| ParseError { line, kind };
            let data = raw.split('#').next().unwrap_or("");
            if trim(data).is_empty() {
                continue;
            }
            data_lines += 1;
            let fields: Vec<&str> = data.split(';').map(trim).collect();
            if !(2..=4).contains(&fields.len()) {
                return Err(fail(ProblemKind::FieldCount));
            }
            let (first, last) =
                code_points(fields[0]).ok_or_else(|| fail(ProblemKind::BadCodePoints))?;
            if next != Some(first) {
                return Err(fail(ProblemKind::NotContiguous));
            }
            next = last.checked_add(1).filter(|&n| n <= MAX_CODE_POINT);

            let status = fields[1];
            if !["valid", "ignored", "mapped", "deviation", "disallowed"].contains(&status) {
                return Err(fail(ProblemKind::UnknownStatus));
            }
            let marker = match fields.get(3).copied().unwrap_or("") {
                "" => continue,
                "NV8" => Idna2008Marker::Nv8,
                "XV8" => Idna2008Marker::Xv8,
                _ => return Err(fail(ProblemKind::UnknownMarker)),
            };
            if status != "valid" {
                return Err(fail(ProblemKind::MarkerWithoutValid));
            }
            ranges.push((first, last, marker));
        }
        if next.is_some() {
            return Err(ParseError {
                line: line + 1,
                kind: ProblemKind::Incomplete,
            });
        }
        Ok(Idna2008Markers { ranges, data_lines })
    }

    /// The marker of `code_point`, or `None` if it has none. A value above
    /// U+10FFFF has none.
    pub fn marker(&self, code_point: u32) -> Option<Idna2008Marker> {
        let after = self
            .ranges
            .partition_point(|&(first, _, _)| first <= code_point);
        let &(_, last, marker) = self.ranges.get(after.checked_sub(1)?)?;
        (code_point <= last).then_some(marker)
    }

    /// Whether `code_point` is marked `NV8` or `XV8`.
    pub fn is_marked(&self, code_point: u32) -> bool {
        self.marker(code_point).is_some()
    }

    /// The number of code points that carry `marker`.
    pub fn count(&self, marker: Idna2008Marker) -> usize {
        self.ranges
            .iter()
            .filter(|&&(_, _, m)| m == marker)
            .map(|&(first, last, _)| (last - first) as usize + 1)
            .sum()
    }

    /// The number of data lines in the file, marked or not.
    pub fn data_lines(&self) -> usize {
        self.data_lines
    }
}

/// Checks that `text` is the mapping table of Unicode 17.0.0 by its header:
/// the first line names the file, and exactly one line states a version,
/// which is [`VERSION_LINE`].
///
/// The markers differ from one Unicode version to the next, so a table of
/// another version would give another set of skipped tests.
///
/// # Errors
///
/// A message that says what the header has instead.
pub fn check_version(text: &str) -> Result<(), String> {
    if text.lines().next() != Some("# IdnaMappingTable.txt") {
        return Err("the first line is not `# IdnaMappingTable.txt`".to_string());
    }
    let stated: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("# Version:"))
        .collect();
    if stated == [VERSION_LINE] {
        Ok(())
    } else {
        Err(format!(
            "the header states its version as {stated:?}, and one line `{VERSION_LINE}` is \
             expected"
        ))
    }
}

/// Removes leading and trailing spaces and tabs.
fn trim(field: &str) -> &str {
    field.trim_matches([' ', '\t'])
}

/// Parses `XXXX` or `XXXX..YYYY` into the first and last code point.
fn code_points(field: &str) -> Option<(u32, u32)> {
    let (first, last) = match field.split_once("..") {
        Some((first, last)) => (hex(first)?, hex(last)?),
        None => {
            let code_point = hex(field)?;
            (code_point, code_point)
        }
    };
    (first <= last && last <= MAX_CODE_POINT).then_some((first, last))
}

/// Parses four to six hexadecimal digits, the spelling the file uses.
fn hex(text: &str) -> Option<u32> {
    if !(4..=6).contains(&text.len()) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A complete table in the shape of the real one.
    const SMALL: &str = "\
# IdnaMappingTable.txt
0000..002C    ; valid      ;      ; NV8    # 1.1  <control-0000>..COMMA
002D..002E    ; valid                      # 1.1  HYPHEN-MINUS..FULL STOP
002F          ; valid      ;      ; NV8    # 1.1  SOLIDUS
0030..0040    ; valid

0041          ; mapped     ; 0061          # 1.1  LATIN CAPITAL LETTER A
0042..00AC    ; valid
00AD          ; ignored                    # 1.1  SOFT HYPHEN
00AE..00DE    ; disallowed
00DF          ; deviation  ; 0073 0073     # 1.1  LATIN SMALL LETTER SHARP S
00E0..19D9    ; valid
19DA          ; valid      ;      ; XV8    # 5.2  NEW TAI LUE THAM DIGIT ONE
19DB..10FFFF  ; disallowed
# Total code points: 1114112
";

    fn problem(text: &str) -> (usize, ProblemKind) {
        let error = Idna2008Markers::parse(text).expect_err("the table is rejected");
        (error.line, error.kind)
    }

    /// `SMALL` with its line 7, the `mapped` line, replaced. Line 6 is
    /// blank, which keeps the gap check away from the replaced line when
    /// that line still covers U+0041.
    fn with_line_7(replacement: &str) -> String {
        let mut lines: Vec<&str> = SMALL.lines().collect();
        assert!(lines[6].starts_with("0041 "));
        lines[6] = replacement;
        lines.join("\n")
    }

    #[test]
    fn markers_are_read_from_the_fourth_field() {
        let markers = Idna2008Markers::parse(SMALL).expect("the table parses");
        assert_eq!(markers.data_lines(), 12);
        assert_eq!(markers.marker(0x00), Some(Idna2008Marker::Nv8));
        assert_eq!(markers.marker(0x2C), Some(Idna2008Marker::Nv8));
        assert_eq!(markers.marker(0x2D), None);
        assert_eq!(markers.marker(0x2E), None);
        assert_eq!(markers.marker(0x2F), Some(Idna2008Marker::Nv8));
        assert_eq!(markers.marker(0x30), None);
        assert_eq!(markers.marker(0x41), None);
        assert_eq!(markers.marker(0x19D9), None);
        assert_eq!(markers.marker(0x19DA), Some(Idna2008Marker::Xv8));
        assert_eq!(markers.marker(0x19DB), None);
        assert_eq!(markers.marker(0x10FFFF), None);
        assert_eq!(markers.marker(0x110000), None);
        assert_eq!(markers.marker(u32::MAX), None);
        assert!(markers.is_marked(0x20));
        assert!(!markers.is_marked(0x61));
        assert_eq!(markers.count(Idna2008Marker::Nv8), 0x2D + 1);
        assert_eq!(markers.count(Idna2008Marker::Xv8), 1);
    }

    #[test]
    fn a_table_without_markers_has_none() {
        let markers = Idna2008Markers::parse("0000..10FFFF ; disallowed\n").expect("parses");
        assert_eq!(markers.count(Idna2008Marker::Nv8), 0);
        assert_eq!(markers.count(Idna2008Marker::Xv8), 0);
        assert!(!markers.is_marked(0));
        assert_eq!(markers.data_lines(), 1);
    }

    #[test]
    fn a_table_that_stops_early_is_rejected() {
        assert_eq!(problem(""), (1, ProblemKind::Incomplete));
        assert_eq!(problem("# only a comment\n"), (2, ProblemKind::Incomplete));
        assert_eq!(
            problem("0000..10FFFE ; disallowed\n"),
            (2, ProblemKind::Incomplete)
        );
    }

    #[test]
    fn gaps_overlaps_and_disorder_are_rejected() {
        assert_eq!(
            problem("0001..10FFFF ; disallowed\n"),
            (1, ProblemKind::NotContiguous)
        );
        // A gap: U+0041 is missing.
        assert_eq!(
            problem("0000..0040 ; valid\n0042..10FFFF ; valid\n"),
            (2, ProblemKind::NotContiguous)
        );
        // An overlap: U+0040 twice.
        assert_eq!(
            problem("0000..0040 ; valid\n0040..10FFFF ; valid\n"),
            (2, ProblemKind::NotContiguous)
        );
        // Anything after U+10FFFF.
        assert_eq!(
            problem("0000..10FFFF ; valid\n0000 ; valid\n"),
            (2, ProblemKind::NotContiguous)
        );
    }

    #[test]
    fn malformed_code_points_are_rejected() {
        for field in [
            "41",
            "0000041",
            "004G",
            "0041..",
            "..0041",
            "0041...0042",
            "0042..0041",
            "0041-0042",
            "0041..110000",
            "",
        ] {
            assert_eq!(
                problem(&with_line_7(&format!("{field} ; valid"))),
                (7, ProblemKind::BadCodePoints),
                "{field:?}"
            );
        }
    }

    #[test]
    fn unknown_statuses_and_markers_are_rejected() {
        assert_eq!(
            problem(&with_line_7("0041 ; Valid")),
            (7, ProblemKind::UnknownStatus)
        );
        assert_eq!(
            problem(&with_line_7("0041 ; ")),
            (7, ProblemKind::UnknownStatus)
        );
        assert_eq!(
            problem(&with_line_7("0041 ; valid ; ; NV9")),
            (7, ProblemKind::UnknownMarker)
        );
        assert_eq!(
            problem(&with_line_7("0041 ; valid ; ; nv8")),
            (7, ProblemKind::UnknownMarker)
        );
        // A marker in the mapping field is a mapping, not a marker, and the
        // reader does not look for one there.
        let markers =
            Idna2008Markers::parse(&with_line_7("0041 ; valid ; NV8")).expect("the table parses");
        assert_eq!(markers.marker(0x41), None);
    }

    #[test]
    fn a_marker_needs_the_status_valid() {
        for status in ["ignored", "mapped", "deviation", "disallowed"] {
            assert_eq!(
                problem(&with_line_7(&format!("0041 ; {status} ; ; NV8"))),
                (7, ProblemKind::MarkerWithoutValid),
                "{status}"
            );
        }
    }

    #[test]
    fn the_field_count_is_checked() {
        assert_eq!(problem(&with_line_7("0041")), (7, ProblemKind::FieldCount));
        assert_eq!(
            problem(&with_line_7("0041 ; valid ; ; NV8 ; more")),
            (7, ProblemKind::FieldCount)
        );
    }

    #[test]
    fn an_error_names_its_line() {
        let error = Idna2008Markers::parse(&with_line_7("0041 ; valid ; ; NV9"))
            .expect_err("the table is rejected");
        assert_eq!(error.to_string(), "line 7: field 3 is not NV8 or XV8");
    }

    // What follows reads the pinned file. Every number was first counted by
    // a separate script that shares no code with this reader.

    #[test]
    fn the_version_in_the_header_is_checked() {
        let header =
            |version: &str| format!("# IdnaMappingTable.txt\n# Date: x\n{version}\n{SMALL}");
        assert_eq!(check_version(&header("# Version: 17.0.0")), Ok(()));
        // Another version, no version, two versions, another file.
        for other in [
            header("# Version: 16.0.0"),
            header("# Version: 18.0.0"),
            header("# Version: 17.0.0 "),
            header("# Version:17.0.0"),
            header("#"),
            header("# Version: 17.0.0\n# Version: 17.0.0"),
            header("# Version: 17.0.0\n# Version: 16.0.0"),
            format!("# IdnaTestV2.txt\n# Version: 17.0.0\n{SMALL}"),
            format!("# Version: 17.0.0\n{SMALL}"),
            String::new(),
        ] {
            assert!(check_version(&other).is_err(), "{other:?}");
        }
        // The table itself is the same in each: only the header differs.
        assert!(Idna2008Markers::parse(&header("# Version: 16.0.0")).is_ok());
    }

    #[test]
    fn the_pinned_table_states_unicode_17() {
        let text = read_source(IDNA_MAPPING_TABLE);
        assert_eq!(check_version(&text), Ok(()));
        // The same file with the version line of another release is
        // refused, though every data line still parses.
        assert_eq!(text.matches(VERSION_LINE).count(), 1);
        let edited = text.replace(VERSION_LINE, "# Version: 16.0.0");
        assert!(Idna2008Markers::parse(&edited).is_ok());
        let problem = check_version(&edited).expect_err("another version is refused");
        assert!(problem.contains("# Version: 16.0.0"), "{problem}");
    }

    #[test]
    fn the_pinned_table_marks_9733_code_points() {
        let markers = Idna2008Markers::read_pinned();
        assert_eq!(markers.data_lines(), 9262);
        assert_eq!(markers.count(Idna2008Marker::Nv8), 9732);
        assert_eq!(markers.count(Idna2008Marker::Xv8), 1);

        // Counted one code point at a time, the totals are the same.
        let mut nv8 = 0;
        let mut xv8 = Vec::new();
        for code_point in 0..=MAX_CODE_POINT {
            match markers.marker(code_point) {
                Some(Idna2008Marker::Nv8) => nv8 += 1,
                Some(Idna2008Marker::Xv8) => xv8.push(code_point),
                None => {}
            }
        }
        assert_eq!(nv8, 9732);
        assert_eq!(xv8, [0x19DA]);
    }

    #[test]
    fn known_code_points_of_the_pinned_table() {
        let markers = Idna2008Markers::read_pinned();
        // The example in the header of IdnaTestV2.txt: U+00A2 CENT SIGN.
        assert_eq!(markers.marker(0xA2), Some(Idna2008Marker::Nv8));
        // The first lines of the table.
        assert_eq!(markers.marker(0x2C), Some(Idna2008Marker::Nv8));
        assert_eq!(markers.marker(0x2D), None);
        assert_eq!(markers.marker(0x2F), Some(Idna2008Marker::Nv8));
        assert_eq!(markers.marker(0x30), None);
        assert_eq!(markers.marker(0x41), None);
        assert_eq!(markers.marker(0x61), None);
        // Surrogates are disallowed, not marked.
        assert_eq!(markers.marker(0xD900), None);
    }
}
