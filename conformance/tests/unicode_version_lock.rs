// SPDX-License-Identifier: AGPL-3.0-only

//! The Unicode version lock: every source of character data in use is
//! Unicode 17.0.0.
//!
//! Character data reaches the library from three places: the ICU4X data
//! crates, which the `idna` crate and the library read; the dataset, which
//! is built from the pinned Unicode files; and a small table of bracket
//! pairs inside the `unicode-bidi` crate. Nothing in the type system ties
//! them to one Unicode version. A dependency that moved to another version
//! would compile, and results would change without notice. This suite makes
//! such a move a test failure.
//!
//! Three hard assertions:
//!
//! 1. **General_Category against the dataset, for all 1,114,112 code
//!    points.** The code points ICU4X reports as General_Category Unassigned
//!    are exactly the code points the dataset has as UNASSIGNED, plus the 66
//!    noncharacters. RFC 5892 section 2.10 defines UNASSIGNED as
//!    General_Category Cn and not Noncharacter_Code_Point, so noncharacters
//!    are Cn in Unicode and DISALLOWED in the dataset. Every version of
//!    Unicode assigns code points the one before left unassigned, so data
//!    from two different versions cannot pass.
//! 2. **The bracket pairs of `unicode-bidi` against `BidiBrackets.txt`.**
//!    For every character, what `unicode-bidi` says about it as a paired
//!    bracket equals what the pinned file says.
//! 3. **The dataset states its Unicode version as `17.0.0`.**
//!
//! The mapping and normalisation data that the `idna` crate reads is locked
//! by the `uts46_idna_test_v2` suite, which passes on the 17.0.0 test file
//! only with 17.0.0 data.

use std::collections::BTreeMap;

use conformance::{read_source, record};
use confusable_domains::dataset::{Dataset, Idna2008Category};
use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::props::{BidiClass, GeneralCategory, NoncharacterCodePoint};
use icu_properties::{CodePointMapData, CodePointSetData};
use unicode_bidi::data_source::BidiDataSource;

const UNICODE_VERSION: &str = "17.0.0";
const BIDI_BRACKETS: &str = "unicode/17.0.0/ucd/BidiBrackets.txt";

const LAST_CODE_POINT: u32 = 0x10FFFF;

/// Whether `code_point` is one of the 66 noncharacters. The Unicode
/// Standard fixes them for good: U+FDD0 to U+FDEF, and the last two code
/// points of each of the 17 planes.
fn is_noncharacter(code_point: u32) -> bool {
    (0xFDD0..=0xFDEF).contains(&code_point) || code_point & 0xFFFE == 0xFFFE
}

/// One line of `BidiBrackets.txt`: the bracket a character is paired with,
/// and whether the character is the opening one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Bracket {
    paired: char,
    is_open: bool,
}

/// Reads `BidiBrackets.txt`: three fields separated by semicolons, which are
/// a code point, the code point of its paired bracket, and `o` for an
/// opening or `c` for a closing bracket. A hash mark starts a comment.
fn read_bidi_brackets(text: &str) -> BTreeMap<char, Bracket> {
    let scalar = |field: &str| {
        u32::from_str_radix(field, 16)
            .ok()
            .and_then(char::from_u32)
            .unwrap_or_else(|| panic!("not a character: {field:?}"))
    };
    let mut brackets = BTreeMap::new();
    for line in text.lines() {
        let data = line.split('#').next().unwrap_or("").trim();
        if data.is_empty() {
            continue;
        }
        let fields: Vec<&str> = data.split(';').map(str::trim).collect();
        let &[character, paired, kind] = fields.as_slice() else {
            panic!("unexpected line: {line:?}");
        };
        let bracket = Bracket {
            paired: scalar(paired),
            is_open: match kind {
                "o" => true,
                "c" => false,
                other => panic!("unexpected bracket type {other:?}: {line:?}"),
            },
        };
        let previous = brackets.insert(scalar(character), bracket);
        assert!(previous.is_none(), "listed twice: {line:?}");
    }
    // The file lists both halves of every pair, each naming the other.
    for (&character, bracket) in &brackets {
        assert_eq!(
            brackets.get(&bracket.paired),
            Some(&Bracket {
                paired: character,
                is_open: !bracket.is_open
            }),
            "{character:?} and {:?} do not name each other",
            bracket.paired
        );
    }
    brackets
}

fn hex(code_points: &[u32]) -> String {
    let shown: Vec<String> = code_points
        .iter()
        .take(8)
        .map(|code_point| format!("U+{code_point:04X}"))
        .collect();
    let more = if code_points.len() > shown.len() {
        ", …"
    } else {
        ""
    };
    format!("{}{more}", shown.join(", "))
}

#[test]
fn unicode_version_lock() {
    let dataset = Dataset::embedded();

    // 3. What the dataset says of itself.
    assert_eq!(
        dataset.unicode_version(),
        UNICODE_VERSION,
        "the Unicode version the dataset states"
    );

    // 1. General_Category Unassigned in ICU4X against UNASSIGNED in the
    // dataset, code point by code point.
    let general_category = CodePointMapData::<GeneralCategory>::new();
    let noncharacter_property = CodePointSetData::new::<NoncharacterCodePoint>();

    let mut code_points = 0;
    let mut icu4x_unassigned = 0;
    let mut dataset_unassigned = 0;
    let mut noncharacters = 0;
    let mut controls = 0;
    let mut surrogates = 0;
    let mut private_use = 0;
    // Code points one side has assigned and the other has not.
    let mut assigned_only_in_icu4x = Vec::new();
    let mut assigned_only_in_dataset = Vec::new();
    let mut noncharacter_mismatches = Vec::new();
    for code_point in 0..=LAST_CODE_POINT {
        code_points += 1;
        let category = general_category.get32(code_point);
        let unassigned_in_icu4x = category == GeneralCategory::Unassigned;
        let unassigned_in_dataset =
            dataset.idna2008_category(code_point) == Idna2008Category::Unassigned;
        let noncharacter = is_noncharacter(code_point);

        icu4x_unassigned += usize::from(unassigned_in_icu4x);
        dataset_unassigned += usize::from(unassigned_in_dataset);
        noncharacters += usize::from(noncharacter);
        controls += usize::from(category == GeneralCategory::Control);
        surrogates += usize::from(category == GeneralCategory::Surrogate);
        private_use += usize::from(category == GeneralCategory::PrivateUse);

        // A noncharacter is Cn in Unicode, has the Noncharacter_Code_Point
        // property, and is DISALLOWED, not UNASSIGNED, in IDNA2008.
        if noncharacter_property.contains32(code_point) != noncharacter
            || (noncharacter
                && (!unassigned_in_icu4x
                    || dataset.idna2008_category(code_point) != Idna2008Category::Disallowed))
        {
            noncharacter_mismatches.push(code_point);
        }

        // RFC 5892 section 2.10.
        let expected_unassigned = unassigned_in_icu4x && !noncharacter;
        match (expected_unassigned, unassigned_in_dataset) {
            (false, true) => assigned_only_in_icu4x.push(code_point),
            (true, false) => assigned_only_in_dataset.push(code_point),
            _ => {}
        }
    }
    assert_eq!(code_points, 1_114_112, "code points compared");
    assert!(
        noncharacter_mismatches.is_empty(),
        "noncharacters are not what the Unicode Standard fixes: {}",
        hex(&noncharacter_mismatches)
    );
    assert_eq!(noncharacters, 66);
    assert!(
        assigned_only_in_icu4x.is_empty() && assigned_only_in_dataset.is_empty(),
        "ICU4X and the dataset are not the same Unicode version. \
         {} code points are assigned in the ICU4X data and UNASSIGNED in the dataset ({}); \
         {} are unassigned in the ICU4X data and not UNASSIGNED in the dataset ({}). \
         The first number is not zero when ICU4X is the newer of the two, \
         the second when the dataset is.",
        assigned_only_in_icu4x.len(),
        hex(&assigned_only_in_icu4x),
        assigned_only_in_dataset.len(),
        hex(&assigned_only_in_dataset),
    );
    // The size of each set in Unicode 17.0.0. The dataset's 814,664 is the
    // number of UNASSIGNED code points in the pinned Idna2008.txt, which the
    // dataset_matches_sources suite asserts as well.
    assert_eq!(dataset_unassigned, 814_664);
    assert_eq!(icu4x_unassigned, 814_664 + 66);
    // What is left after the unassigned code points, the 65 control codes,
    // the 2,048 surrogates and the 137,468 private-use code points is the
    // number of graphic and format characters, which is the figure the
    // Unicode Standard gives as the size of a version: 159,801 for 17.0.
    assert_eq!(controls, 65);
    assert_eq!(surrogates, 2048);
    assert_eq!(private_use, 137_468);
    let characters = code_points - icu4x_unassigned - controls - surrogates - private_use;
    assert_eq!(characters, 159_801);

    // 2. The bracket pairs of unicode-bidi against BidiBrackets.txt.
    let text = read_source(BIDI_BRACKETS);
    assert!(
        text.starts_with("# BidiBrackets-17.0.0.txt\n"),
        "not BidiBrackets.txt 17.0.0"
    );
    let brackets = read_bidi_brackets(&text);
    assert_eq!(brackets.len(), 128, "brackets in BidiBrackets.txt");
    let pairs = brackets.values().filter(|bracket| bracket.is_open).count();
    assert_eq!(pairs, 64, "bracket pairs in BidiBrackets.txt");

    // The data source the library hands to unicode-bidi: ICU4X's Bidi_Class.
    // It does not supply bracket data, so unicode-bidi answers from its own
    // table, which is the table under test.
    let data_source = CodePointMapData::<BidiClass>::new();
    // UAX #9 matches brackets under canonical equivalence, and unicode-bidi
    // does that by reporting the opening bracket of a pair in its canonical
    // form. The pinned file has no such column; ICU4X's canonical
    // decomposition supplies it.
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let canonical = |character: char| {
        let mut buffer = [0; 4];
        let decomposed = nfd.normalize(character.encode_utf8(&mut buffer));
        let mut characters = decomposed.chars();
        match (characters.next(), characters.next()) {
            (Some(single), None) => single,
            _ => character,
        }
    };

    let mut characters_compared = 0;
    let mut bracket_mismatches = Vec::new();
    let mut openings_with_another_canonical_form = Vec::new();
    for character in '\0'..=char::MAX {
        characters_compared += 1;
        let actual = data_source
            .bidi_matched_opening_bracket(character)
            .map(|matched| (matched.opening, matched.is_open));
        let expected = brackets.get(&character).map(|bracket| {
            let opening = if bracket.is_open {
                character
            } else {
                bracket.paired
            };
            if bracket.is_open && canonical(opening) != opening {
                openings_with_another_canonical_form.push(u32::from(opening));
            }
            (canonical(opening), bracket.is_open)
        });
        if actual != expected {
            bracket_mismatches.push(u32::from(character));
        }
    }
    assert_eq!(characters_compared, 0x110000 - 0x800, "scalar values");
    assert!(
        bracket_mismatches.is_empty(),
        "unicode-bidi and BidiBrackets.txt {UNICODE_VERSION} disagree on {} characters: {}",
        bracket_mismatches.len(),
        hex(&bracket_mismatches)
    );
    // U+2329 LEFT-POINTING ANGLE BRACKET, whose canonical form is U+3008,
    // is the one opening bracket that canonical equivalence changes.
    assert_eq!(openings_with_another_canonical_form, [0x2329]);
    assert_eq!(canonical('\u{2329}'), '\u{3008}');

    record(
        "unicode_version_lock",
        &[
            ("unicode_version", &dataset.unicode_version()),
            ("code_points", &code_points),
            ("icu4x_unassigned", &icu4x_unassigned),
            ("noncharacters", &noncharacters),
            ("dataset_unassigned", &dataset_unassigned),
            ("assigned_only_in_icu4x", &assigned_only_in_icu4x.len()),
            ("assigned_only_in_dataset", &assigned_only_in_dataset.len()),
            ("graphic_and_format_characters", &characters),
            ("bidi_brackets", &brackets.len()),
            ("bidi_bracket_pairs", &pairs),
            ("bidi_bracket_mismatches", &bracket_mismatches.len()),
        ],
    );
}
