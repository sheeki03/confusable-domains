// SPDX-License-Identifier: AGPL-3.0-only

//! The IDNA derived property of RFC 5892, code point by code point.
//!
//! RFC 5892 gives every code point one of five values: PVALID, CONTEXTJ,
//! CONTEXTO, DISALLOWED or UNASSIGNED. The library takes the value from its
//! dataset. This suite compares that value, for all 1,114,112 code points
//! from U+0000 to U+10FFFF, surrogates included, with three other sources
//! that share nothing with the dataset build:
//!
//! 1. **`Idna2008.txt` 17.0.0**, the table the Unicode Consortium publishes,
//!    read here by code written for this suite.
//! 2. **A derivation from the RFC itself.** Section 2 of RFC 5892 defines
//!    ten categories of code points in terms of Unicode properties, and
//!    section 3 gives the algorithm that turns them into the value. Both are
//!    written out below, over the property data of ICU4X, which is
//!    Unicode 17.0.0. The two lists the RFC gives as code points, Exceptions
//!    and BackwardCompatible, are copied from its text.
//! 3. **Three of the tables IANA publishes**, those for Unicode 6.3.0,
//!    11.0.0 and 12.0.0. The one for 12.0.0 is IANA's newest; it has none
//!    for a later version. An older table can only speak for the code points
//!    that were assigned in its version, so the comparison covers every code
//!    point the table does not mark UNASSIGNED. That the value of an
//!    assigned code point never changed from one version to the next is the
//!    stability RFC 5892 was designed for, and this is the check that it
//!    held up to 17.0.0.
//!
//! Hard assertions, all with exact counts:
//!
//! - 1,114,112 code points are compared with each source, 2,048 of them
//!   surrogates.
//! - The list of differences is empty.
//! - Each of the eleven branches of the algorithm in section 3 decides a
//!   stated number of code points. Ten of them decide at least one, so none
//!   of those is dead code here; the eleventh is BackwardCompatible, whose
//!   set is empty.
//! - Each of the ten categories of section 2 holds a stated number of code
//!   points when it is taken on its own. The algorithm consults a category
//!   only for the code points no earlier branch has decided, so this is what
//!   checks the rest of each definition.
//! - Each IANA table has a stated number of rows and of code points in each
//!   category, and covers every code point exactly once. The 6.3.0 table has
//!   three columns and the other two have four.
//!
//! Every count was first made by a separate script, with other code and
//! another implementation of the Unicode properties, before it was written
//! down here.
//!
//! Source: P. Faltstrom, Ed., "The Unicode Code Points and
//! Internationalized Domain Names for Applications (IDNA)", RFC 5892,
//! August 2010. <https://www.rfc-editor.org/rfc/rfc5892>
//!
//! The categories and the algorithm are quoted from sections 2 and 3 of
//! that document, each next to the code that follows it. The Exceptions set
//! and the table of its values, in section 2.6, are copied whole. A table of
//! values is a code component of an IETF document, and this one is used
//! under the notice the IETF Trust provides for that:
//!
//! > Copyright (c) 2010 IETF Trust and the persons identified as authors of
//! > the code.  All rights reserved.
//! >
//! > Redistribution and use in source and binary forms, with or without
//! > modification, is permitted pursuant to, and subject to the license
//! > terms contained in, the Simplified BSD License set forth in Section
//! > 4.c of the IETF Trust's Legal Provisions Relating to IETF Documents
//! > (http://trustee.ietf.org/license-info).

use std::collections::BTreeMap;

use conformance::{read_source, record};
use confusable_domains::dataset::{Dataset, Idna2008Category};
use icu_casemap::CaseMapperBorrowed;
use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::props::{
    DefaultIgnorableCodePoint, GeneralCategory, HangulSyllableType, JoinControl,
    NoncharacterCodePoint, WhiteSpace,
};
use icu_properties::{
    CodePointMapData, CodePointMapDataBorrowed, CodePointSetData, CodePointSetDataBorrowed,
};

const IDNA2008: &str = "unicode/17.0.0/idna/Idna2008.txt";

/// The number of code points: U+0000 to U+10FFFF.
const CODE_POINTS: usize = 0x110000;

// ---------------------------------------------------------------------------
// RFC 5892 sections 2 and 3, written out.
// ---------------------------------------------------------------------------

/// Section 2.6, Exceptions (F), the set as the RFC prints it:
/// "F: cp is in {00B7, 00DF, …, 30FB}".
const EXCEPTIONS_SET: [u32; 41] = [
    0x00B7, 0x00DF, 0x0375, 0x03C2, 0x05F3, 0x05F4, 0x0640, 0x0660, //
    0x0661, 0x0662, 0x0663, 0x0664, 0x0665, 0x0666, 0x0667, 0x0668, //
    0x0669, 0x06F0, 0x06F1, 0x06F2, 0x06F3, 0x06F4, 0x06F5, 0x06F6, //
    0x06F7, 0x06F8, 0x06F9, 0x06FD, 0x06FE, 0x07FA, 0x0F0B, 0x3007, //
    0x302E, 0x302F, 0x3031, 0x3032, 0x3033, 0x3034, 0x3035, 0x303B, //
    0x30FB,
];

/// Section 2.6 again: the table under the set, which gives each exception
/// its value, in the four groups and the order the RFC prints them.
const EXCEPTIONS_VALUES: [(u32, Idna2008Category); 41] = {
    use Idna2008Category::{ContextO, Disallowed, Pvalid};
    [
        // "PVALID -- Would otherwise have been DISALLOWED"
        (0x00DF, Pvalid), // LATIN SMALL LETTER SHARP S
        (0x03C2, Pvalid), // GREEK SMALL LETTER FINAL SIGMA
        (0x06FD, Pvalid), // ARABIC SIGN SINDHI AMPERSAND
        (0x06FE, Pvalid), // ARABIC SIGN SINDHI POSTPOSITION MEN
        (0x0F0B, Pvalid), // TIBETAN MARK INTERSYLLABIC TSHEG
        (0x3007, Pvalid), // IDEOGRAPHIC NUMBER ZERO
        // "CONTEXTO -- Would otherwise have been DISALLOWED"
        (0x00B7, ContextO), // MIDDLE DOT
        (0x0375, ContextO), // GREEK LOWER NUMERAL SIGN (KERAIA)
        (0x05F3, ContextO), // HEBREW PUNCTUATION GERESH
        (0x05F4, ContextO), // HEBREW PUNCTUATION GERSHAYIM
        (0x30FB, ContextO), // KATAKANA MIDDLE DOT
        // "CONTEXTO -- Would otherwise have been PVALID"
        (0x0660, ContextO), // ARABIC-INDIC DIGIT ZERO
        (0x0661, ContextO), // ARABIC-INDIC DIGIT ONE
        (0x0662, ContextO), // ARABIC-INDIC DIGIT TWO
        (0x0663, ContextO), // ARABIC-INDIC DIGIT THREE
        (0x0664, ContextO), // ARABIC-INDIC DIGIT FOUR
        (0x0665, ContextO), // ARABIC-INDIC DIGIT FIVE
        (0x0666, ContextO), // ARABIC-INDIC DIGIT SIX
        (0x0667, ContextO), // ARABIC-INDIC DIGIT SEVEN
        (0x0668, ContextO), // ARABIC-INDIC DIGIT EIGHT
        (0x0669, ContextO), // ARABIC-INDIC DIGIT NINE
        (0x06F0, ContextO), // EXTENDED ARABIC-INDIC DIGIT ZERO
        (0x06F1, ContextO), // EXTENDED ARABIC-INDIC DIGIT ONE
        (0x06F2, ContextO), // EXTENDED ARABIC-INDIC DIGIT TWO
        (0x06F3, ContextO), // EXTENDED ARABIC-INDIC DIGIT THREE
        (0x06F4, ContextO), // EXTENDED ARABIC-INDIC DIGIT FOUR
        (0x06F5, ContextO), // EXTENDED ARABIC-INDIC DIGIT FIVE
        (0x06F6, ContextO), // EXTENDED ARABIC-INDIC DIGIT SIX
        (0x06F7, ContextO), // EXTENDED ARABIC-INDIC DIGIT SEVEN
        (0x06F8, ContextO), // EXTENDED ARABIC-INDIC DIGIT EIGHT
        (0x06F9, ContextO), // EXTENDED ARABIC-INDIC DIGIT NINE
        // "DISALLOWED -- Would otherwise have been PVALID"
        (0x0640, Disallowed), // ARABIC TATWEEL
        (0x07FA, Disallowed), // NKO LAJANYALAN
        (0x302E, Disallowed), // HANGUL SINGLE DOT TONE MARK
        (0x302F, Disallowed), // HANGUL DOUBLE DOT TONE MARK
        (0x3031, Disallowed), // VERTICAL KANA REPEAT MARK
        (0x3032, Disallowed), // VERTICAL KANA REPEAT WITH VOICED SOUND MARK
        (0x3033, Disallowed), // VERTICAL KANA REPEAT MARK UPPER HALF
        (0x3034, Disallowed), // VERTICAL KANA REPEAT WITH VOICED SOUND MARK UPPER HALF
        (0x3035, Disallowed), // VERTICAL KANA REPEAT MARK LOWER HALF
        (0x303B, Disallowed), // VERTICAL IDEOGRAPHIC ITERATION MARK
    ]
};

/// Section 2.7, BackwardCompatible (G): "G: cp is in {}". The set is empty
/// in the RFC. That it is still empty is part of what this suite checks:
/// the tables IANA made for later Unicode versions agree with a derivation
/// that leaves it so.
const BACKWARD_COMPATIBLE: [(u32, Idna2008Category); 0] = [];

/// Section 2.4, IgnorableBlocks (D): the blocks Combining Diacritical Marks
/// for Symbols, Musical Symbols and Ancient Greek Musical Notation. ICU4X
/// does not have the Block property, so their extents are written out. They
/// are the ones `Blocks.txt` gives for Unicode 17.0.0.
const IGNORABLE_BLOCKS: [(u32, u32); 3] =
    [(0x20D0, 0x20FF), (0x1D100, 0x1D1FF), (0x1D200, 0x1D24F)];

/// The branch of the algorithm in section 3 that decides a code point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Branch {
    Exceptions,
    BackwardCompatible,
    Unassigned,
    Ldh,
    JoinControl,
    Unstable,
    IgnorableProperties,
    IgnorableBlocks,
    OldHangulJamo,
    LetterDigits,
    Otherwise,
}

/// The Unicode properties the categories of section 2 are defined over, all
/// from ICU4X.
struct Properties {
    general_category: CodePointMapDataBorrowed<'static, GeneralCategory>,
    hangul_syllable_type: CodePointMapDataBorrowed<'static, HangulSyllableType>,
    default_ignorable: CodePointSetDataBorrowed<'static>,
    white_space: CodePointSetDataBorrowed<'static>,
    noncharacter: CodePointSetDataBorrowed<'static>,
    join_control: CodePointSetDataBorrowed<'static>,
    nfkc: ComposingNormalizerBorrowed<'static>,
    case_mapper: CaseMapperBorrowed<'static>,
}

impl Properties {
    fn new() -> Properties {
        Properties {
            general_category: CodePointMapData::<GeneralCategory>::new(),
            hangul_syllable_type: CodePointMapData::<HangulSyllableType>::new(),
            default_ignorable: CodePointSetData::new::<DefaultIgnorableCodePoint>(),
            white_space: CodePointSetData::new::<WhiteSpace>(),
            noncharacter: CodePointSetData::new::<NoncharacterCodePoint>(),
            join_control: CodePointSetData::new::<JoinControl>(),
            nfkc: ComposingNormalizerBorrowed::new_nfkc(),
            case_mapper: CaseMapperBorrowed::new(),
        }
    }

    /// Section 2.1, LetterDigits (A):
    /// "General_Category(cp) is in {Ll, Lu, Lo, Nd, Lm, Mn, Mc}".
    fn letter_digits(&self, code_point: u32) -> bool {
        matches!(
            self.general_category.get32(code_point),
            GeneralCategory::LowercaseLetter
                | GeneralCategory::UppercaseLetter
                | GeneralCategory::OtherLetter
                | GeneralCategory::DecimalNumber
                | GeneralCategory::ModifierLetter
                | GeneralCategory::NonspacingMark
                | GeneralCategory::SpacingMark
        )
    }

    /// Section 2.2, Unstable (B): "toNFKC(toCaseFold(toNFKC(cp))) != cp".
    ///
    /// toCaseFold is the full case folding of section 3.13 of the Unicode
    /// Standard. A surrogate code point is not a character: it has no
    /// decomposition and no case folding, so the three operations leave it
    /// as it is.
    fn unstable(&self, code_point: u32) -> bool {
        let Some(character) = char::from_u32(code_point) else {
            return false;
        };
        let mut buffer = [0; 4];
        let original: &str = character.encode_utf8(&mut buffer);
        let normalized = self.nfkc.normalize(original);
        let folded = self.case_mapper.fold_string(&normalized);
        let normalized_again = self.nfkc.normalize(&folded);
        normalized_again != original
    }

    /// Section 2.3, IgnorableProperties (C):
    /// "Default_Ignorable_Code_Point(cp) = True or White_Space(cp) = True or
    /// Noncharacter_Code_Point(cp) = True".
    fn ignorable_properties(&self, code_point: u32) -> bool {
        self.default_ignorable.contains32(code_point)
            || self.white_space.contains32(code_point)
            || self.noncharacter.contains32(code_point)
    }

    /// Section 2.4, IgnorableBlocks (D).
    fn ignorable_blocks(&self, code_point: u32) -> bool {
        IGNORABLE_BLOCKS
            .iter()
            .any(|&(first, last)| (first..=last).contains(&code_point))
    }

    /// Section 2.5, LDH (E): "cp is in {002D, 0030..0039, 0061..007A}".
    fn ldh(&self, code_point: u32) -> bool {
        code_point == 0x002D
            || (0x0030..=0x0039).contains(&code_point)
            || (0x0061..=0x007A).contains(&code_point)
    }

    /// Section 2.6, Exceptions (F): the value of the code point in the
    /// table, if it is listed.
    fn exception(&self, code_point: u32) -> Option<Idna2008Category> {
        EXCEPTIONS_VALUES
            .iter()
            .find(|&&(listed, _)| listed == code_point)
            .map(|&(_, value)| value)
    }

    /// Section 2.7, BackwardCompatible (G).
    fn backward_compatible(&self, code_point: u32) -> Option<Idna2008Category> {
        BACKWARD_COMPATIBLE
            .iter()
            .find(|&&(listed, _)| listed == code_point)
            .map(|&(_, value)| value)
    }

    /// Section 2.8, JoinControl (H): "Join_Control(cp) = True".
    fn join_control(&self, code_point: u32) -> bool {
        self.join_control.contains32(code_point)
    }

    /// Section 2.9, OldHangulJamo (I):
    /// "Hangul_Syllable_Type(cp) is in {L, V, T}".
    fn old_hangul_jamo(&self, code_point: u32) -> bool {
        let syllable_type = self.hangul_syllable_type.get32(code_point);
        syllable_type == HangulSyllableType::LeadingJamo
            || syllable_type == HangulSyllableType::VowelJamo
            || syllable_type == HangulSyllableType::TrailingJamo
    }

    /// Section 2.10, Unassigned (J): "General_Category(cp) is in {Cn} and
    /// Noncharacter_Code_Point(cp) = False".
    fn unassigned(&self, code_point: u32) -> bool {
        self.general_category.get32(code_point) == GeneralCategory::Unassigned
            && !self.noncharacter.contains32(code_point)
    }

    /// The first step of section 2: the categories the code point is in.
    fn categories(&self, code_point: u32) -> Categories {
        Categories {
            letter_digits: self.letter_digits(code_point),
            unstable: self.unstable(code_point),
            ignorable_properties: self.ignorable_properties(code_point),
            ignorable_blocks: self.ignorable_blocks(code_point),
            ldh: self.ldh(code_point),
            exception: self.exception(code_point),
            backward_compatible: self.backward_compatible(code_point),
            join_control: self.join_control(code_point),
            old_hangul_jamo: self.old_hangul_jamo(code_point),
            unassigned: self.unassigned(code_point),
        }
    }
}

/// The categories of section 2 that one code point is in. "These categories
/// are not mutually exclusive", as the section says.
struct Categories {
    /// A.
    letter_digits: bool,
    /// B.
    unstable: bool,
    /// C.
    ignorable_properties: bool,
    /// D.
    ignorable_blocks: bool,
    /// E.
    ldh: bool,
    /// F, with the value the table gives.
    exception: Option<Idna2008Category>,
    /// G, with the value the table gives.
    backward_compatible: Option<Idna2008Category>,
    /// H.
    join_control: bool,
    /// I.
    old_hangul_jamo: bool,
    /// J.
    unassigned: bool,
}

impl Categories {
    /// Whether the code point is in each category, under the letter the RFC
    /// gives the category.
    fn memberships(&self) -> [(char, bool); 10] {
        [
            ('A', self.letter_digits),
            ('B', self.unstable),
            ('C', self.ignorable_properties),
            ('D', self.ignorable_blocks),
            ('E', self.ldh),
            ('F', self.exception.is_some()),
            ('G', self.backward_compatible.is_some()),
            ('H', self.join_control),
            ('I', self.old_hangul_jamo),
            ('J', self.unassigned),
        ]
    }

    /// The second step, section 3, "Calculation of the Derived Property":
    /// the algorithm, line for line, with the branch that decided.
    fn derive(&self) -> (Branch, Idna2008Category) {
        use Idna2008Category::{ContextJ, Disallowed, Pvalid, Unassigned};
        // If .cp. .in. Exceptions Then Exceptions(cp);
        if let Some(value) = self.exception {
            (Branch::Exceptions, value)
        // Else If .cp. .in. BackwardCompatible Then BackwardCompatible(cp);
        } else if let Some(value) = self.backward_compatible {
            (Branch::BackwardCompatible, value)
        // Else If .cp. .in. Unassigned Then UNASSIGNED;
        } else if self.unassigned {
            (Branch::Unassigned, Unassigned)
        // Else If .cp. .in. LDH Then PVALID;
        } else if self.ldh {
            (Branch::Ldh, Pvalid)
        // Else If .cp. .in. JoinControl Then CONTEXTJ;
        } else if self.join_control {
            (Branch::JoinControl, ContextJ)
        // Else If .cp. .in. Unstable Then DISALLOWED;
        } else if self.unstable {
            (Branch::Unstable, Disallowed)
        // Else If .cp. .in. IgnorableProperties Then DISALLOWED;
        } else if self.ignorable_properties {
            (Branch::IgnorableProperties, Disallowed)
        // Else If .cp. .in. IgnorableBlocks Then DISALLOWED;
        } else if self.ignorable_blocks {
            (Branch::IgnorableBlocks, Disallowed)
        // Else If .cp. .in. OldHangulJamo Then DISALLOWED;
        } else if self.old_hangul_jamo {
            (Branch::OldHangulJamo, Disallowed)
        // Else If .cp. .in. LetterDigits Then PVALID;
        } else if self.letter_digits {
            (Branch::LetterDigits, Pvalid)
        // Else DISALLOWED;
        } else {
            (Branch::Otherwise, Disallowed)
        }
    }
}

// ---------------------------------------------------------------------------
// Readers for the published tables.
// ---------------------------------------------------------------------------

fn category(name: &str, context: &str) -> Idna2008Category {
    Idna2008Category::from_name(name)
        .unwrap_or_else(|| panic!("unknown category {name:?}: {context:?}"))
}

fn hex(text: &str, context: &str) -> u32 {
    assert!(
        (4..=6).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "not a code point {text:?}: {context:?}"
    );
    u32::from_str_radix(text, 16).unwrap_or_else(|_| panic!("not a code point: {context:?}"))
}

/// A table that gives every code point one category, built from ranges that
/// must come in ascending order and leave no gap.
struct Table {
    categories: Vec<Idna2008Category>,
    ranges: usize,
}

impl Table {
    fn new() -> Table {
        Table {
            categories: Vec::with_capacity(CODE_POINTS),
            ranges: 0,
        }
    }

    fn push(&mut self, first: u32, last: u32, value: Idna2008Category, context: &str) {
        assert_eq!(
            first as usize,
            self.categories.len(),
            "a gap or an overlap before {context:?}"
        );
        assert!(
            first <= last && (last as usize) < CODE_POINTS,
            "a bad range: {context:?}"
        );
        self.categories
            .resize(self.categories.len() + (last - first) as usize + 1, value);
        self.ranges += 1;
    }

    fn finish(self, name: &str) -> Table {
        assert_eq!(
            self.categories.len(),
            CODE_POINTS,
            "{name} stops before U+10FFFF"
        );
        self
    }

    fn get(&self, code_point: u32) -> Idna2008Category {
        self.categories[code_point as usize]
    }

    fn count(&self, value: Idna2008Category) -> usize {
        self.categories.iter().filter(|&&c| c == value).count()
    }
}

/// Reads `Idna2008.txt`: two fields separated by a semicolon, a code point
/// or a `first..last` range and then the category; a hash mark starts a
/// comment.
fn read_idna2008(text: &str) -> Table {
    let mut table = Table::new();
    for line in text.lines() {
        let data = line.split('#').next().unwrap_or("").trim();
        if data.is_empty() {
            continue;
        }
        let fields: Vec<&str> = data.split(';').map(str::trim).collect();
        let &[span, name] = fields.as_slice() else {
            panic!("not two fields: {line:?}");
        };
        let (first, last) = match span.split_once("..") {
            Some((first, last)) => (hex(first, line), hex(last, line)),
            None => (hex(span, line), hex(span, line)),
        };
        table.push(first, last, category(name, line), line);
    }
    table.finish("Idna2008.txt")
}

/// Splits one line of a CSV file into its fields, as RFC 4180 defines them:
/// commas separate fields; a field written in double quotes may hold commas,
/// and two double quotes inside it stand for one.
fn csv_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut rest = line;
    loop {
        let mut field = String::new();
        if let Some(mut quoted) = rest.strip_prefix('"') {
            loop {
                let end = quoted
                    .find('"')
                    .unwrap_or_else(|| panic!("a quote is not closed: {line:?}"));
                field.push_str(&quoted[..end]);
                quoted = &quoted[end + 1..];
                match quoted.strip_prefix('"') {
                    Some(after_escaped_quote) => {
                        field.push('"');
                        quoted = after_escaped_quote;
                    }
                    None => break,
                }
            }
            rest = quoted;
        } else {
            let end = rest.find(',').unwrap_or(rest.len());
            assert!(
                !rest[..end].contains('"'),
                "a quote inside an unquoted field: {line:?}"
            );
            field.push_str(&rest[..end]);
            rest = &rest[end..];
        }
        fields.push(field);
        match rest.strip_prefix(',') {
            Some(after_comma) => rest = after_comma,
            None => {
                assert!(rest.is_empty(), "text after a closing quote: {line:?}");
                return fields;
            }
        }
    }
}

/// What a published IANA table has to look like, and how it compares.
struct IanaTable {
    /// The Unicode version the table was made for.
    version: &'static str,
    /// The header row. The 6.3.0 table has no Status column.
    header: &'static [&'static str],
    /// The number of rows after the header.
    rows: usize,
    pvalid: usize,
    contextj: usize,
    contexto: usize,
    disallowed: usize,
    unassigned: usize,
}

const IANA_TABLES: [IanaTable; 3] = [
    IanaTable {
        version: "6.3.0",
        header: &["Codepoint", "Property", "Description"],
        rows: 2470,
        pvalid: 97_946,
        contextj: 2,
        contexto: 25,
        disallowed: 151_796,
        unassigned: 864_343,
    },
    IanaTable {
        version: "11.0.0",
        header: &["Codepoint", "Property", "Status", "Description"],
        rows: 2837,
        pvalid: 122_734,
        contextj: 2,
        contexto: 25,
        disallowed: 154_260,
        unassigned: 837_091,
    },
    IanaTable {
        version: "12.0.0",
        header: &["Codepoint", "Property", "Status", "Description"],
        rows: 2869,
        pvalid: 123_006,
        contextj: 2,
        contexto: 25,
        disallowed: 154_542,
        unassigned: 836_537,
    },
];

/// Reads an IANA `idna-tables-properties.csv`: a header row, then one row
/// for a code point or a `first-last` range with its property value. Lines
/// end with CR LF. The Description column is not used, and the Status
/// column, where there is one, is empty in every row.
fn read_iana(expected: &IanaTable) -> Table {
    let path = format!("iana/{}/idna-tables-properties.csv", expected.version);
    let text = read_source(&path);
    // Every line ends with CR LF, the last one included, and there is no
    // other CR or LF.
    let mut lines: Vec<&str> = text.split('\n').collect();
    assert_eq!(lines.pop(), Some(""), "{path}: no final line end");
    let lines: Vec<&str> = lines
        .into_iter()
        .map(|line| {
            let line = line
                .strip_suffix('\r')
                .unwrap_or_else(|| panic!("{path}: a line does not end with CR LF: {line:?}"));
            assert!(!line.contains('\r'), "{path}: a stray CR: {line:?}");
            line
        })
        .collect();

    let (header, rows) = lines
        .split_first()
        .unwrap_or_else(|| panic!("{path}: empty"));
    assert_eq!(csv_fields(header), expected.header, "{path}: the header");
    let columns = expected.header.len();
    let status_column = expected.header.iter().position(|&name| name == "Status");

    let mut table = Table::new();
    for line in rows {
        let fields = csv_fields(line);
        assert_eq!(fields.len(), columns, "{path}: columns in {line:?}");
        let span = fields[0].as_str();
        let (first, last) = match span.split_once('-') {
            Some((first, last)) => (hex(first, line), hex(last, line)),
            None => (hex(span, line), hex(span, line)),
        };
        if let Some(status_column) = status_column {
            assert_eq!(fields[status_column], "", "{path}: a status in {line:?}");
        }
        table.push(first, last, category(&fields[1], line), line);
    }
    let table = table.finish(&path);
    assert_eq!(table.ranges, expected.rows, "{path}: rows");
    table
}

fn show(code_point: u32) -> String {
    format!("U+{code_point:04X}")
}

#[test]
fn the_exceptions_table_lists_the_exceptions_set() {
    // RFC 5892 section 2.6 states the exceptions twice: as a set, and as a
    // table of values. Both are copied above, and they must name the same
    // 41 code points, each once.
    let mut from_set = EXCEPTIONS_SET.to_vec();
    assert!(
        from_set.windows(2).all(|pair| pair[0] < pair[1]),
        "the set is printed in ascending order, each code point once"
    );
    let mut from_values: Vec<u32> = EXCEPTIONS_VALUES.iter().map(|&(cp, _)| cp).collect();
    from_values.sort_unstable();
    from_set.sort_unstable();
    assert_eq!(from_values, from_set);
    assert_eq!(from_values.len(), 41);

    let count = |value| {
        EXCEPTIONS_VALUES
            .iter()
            .filter(|&&(_, listed)| listed == value)
            .count()
    };
    assert_eq!(count(Idna2008Category::Pvalid), 6);
    assert_eq!(count(Idna2008Category::ContextO), 25);
    assert_eq!(count(Idna2008Category::Disallowed), 10);

    assert!(BACKWARD_COMPATIBLE.is_empty());
}

#[test]
fn csv_fields_follow_rfc_4180() {
    let fields = |line| csv_fields(line);
    assert_eq!(
        fields("002D,PVALID,HYPHEN-MINUS"),
        ["002D", "PVALID", "HYPHEN-MINUS"]
    );
    // An empty field, as in the Status column.
    assert_eq!(
        fields("002D,PVALID,,HYPHEN-MINUS"),
        ["002D", "PVALID", "", "HYPHEN-MINUS"]
    );
    assert_eq!(fields("a,,"), ["a", "", ""]);
    assert_eq!(fields(""), [""]);
    // A quoted field keeps its commas. This is a row of the 6.3.0 table.
    assert_eq!(
        fields(
            "3400-4DB5,PVALID,\"<CJK IDEOGRAPH EXTENSION A, FIRST>..<CJK IDEOGRAPH EXTENSION A, LAST>\""
        ),
        [
            "3400-4DB5",
            "PVALID",
            "<CJK IDEOGRAPH EXTENSION A, FIRST>..<CJK IDEOGRAPH EXTENSION A, LAST>"
        ]
    );
    assert_eq!(fields("\"a,b\",c"), ["a,b", "c"]);
    assert_eq!(fields("\"a\"\"b\",\"\""), ["a\"b", ""]);
}

#[test]
#[should_panic(expected = "a quote is not closed")]
fn csv_fields_refuse_an_open_quote() {
    csv_fields("a,\"b");
}

#[test]
#[should_panic(expected = "text after a closing quote")]
fn csv_fields_refuse_text_after_a_closing_quote() {
    csv_fields("\"a\"b,c");
}

#[test]
#[should_panic(expected = "a gap or an overlap")]
fn a_table_with_a_gap_is_refused() {
    let mut table = Table::new();
    table.push(0, 0x2C, Idna2008Category::Disallowed, "first");
    table.push(0x2E, 0x2F, Idna2008Category::Disallowed, "second");
}

#[test]
#[should_panic(expected = "stops before U+10FFFF")]
fn a_table_that_stops_early_is_refused() {
    let mut table = Table::new();
    table.push(0, 0x10FFFE, Idna2008Category::Disallowed, "only");
    table.finish("example");
}

#[test]
fn rfc5892_derived_property() {
    let dataset = Dataset::embedded();
    assert_eq!(dataset.unicode_version(), "17.0.0");

    let idna2008_text = read_source(IDNA2008);
    assert!(
        idna2008_text.starts_with("# Idna2008-17.0.0.txt\n"),
        "not Idna2008.txt 17.0.0"
    );
    let idna2008 = read_idna2008(&idna2008_text);
    assert_eq!(idna2008.ranges, 3066, "ranges in Idna2008.txt");

    let iana: Vec<(&IanaTable, Table)> = IANA_TABLES
        .iter()
        .map(|expected| (expected, read_iana(expected)))
        .collect();
    for (expected, table) in &iana {
        let version = expected.version;
        assert_eq!(
            table.count(Idna2008Category::Pvalid),
            expected.pvalid,
            "{version}"
        );
        assert_eq!(
            table.count(Idna2008Category::ContextJ),
            expected.contextj,
            "{version}"
        );
        assert_eq!(
            table.count(Idna2008Category::ContextO),
            expected.contexto,
            "{version}"
        );
        assert_eq!(
            table.count(Idna2008Category::Disallowed),
            expected.disallowed,
            "{version}"
        );
        assert_eq!(
            table.count(Idna2008Category::Unassigned),
            expected.unassigned,
            "{version}"
        );
    }

    let properties = Properties::new();

    let mut code_points = 0;
    let mut surrogates = 0;
    let mut differences: Vec<String> = Vec::new();
    let mut decided_by: BTreeMap<Branch, usize> = BTreeMap::new();
    let mut members: BTreeMap<char, usize> = BTreeMap::new();
    // Per IANA table: the code points compared, and those the table has as
    // UNASSIGNED that have a character today.
    let mut iana_compared = [0usize; 3];
    let mut iana_assigned_since = [0usize; 3];

    for code_point in 0..=0x10FFFF_u32 {
        code_points += 1;
        surrogates += usize::from((0xD800..=0xDFFF).contains(&code_point));
        let actual = dataset.idna2008_category(code_point);

        // 1. Idna2008.txt.
        let published = idna2008.get(code_point);
        if actual != published {
            differences.push(format!(
                "{}: the crate has {actual}, Idna2008.txt has {published}",
                show(code_point)
            ));
        }

        // 2. The derivation from RFC 5892 sections 2 and 3.
        let categories = properties.categories(code_point);
        let (branch, derived) = categories.derive();
        *decided_by.entry(branch).or_default() += 1;
        for (letter, is_member) in categories.memberships() {
            *members.entry(letter).or_default() += usize::from(is_member);
        }
        if actual != derived {
            differences.push(format!(
                "{}: the crate has {actual}, the derivation gives {derived} by {branch:?}",
                show(code_point)
            ));
        }

        // 3. Each IANA table, where it does not say UNASSIGNED.
        for (index, (expected, table)) in iana.iter().enumerate() {
            let then = table.get(code_point);
            if then == Idna2008Category::Unassigned {
                iana_assigned_since[index] += usize::from(actual != Idna2008Category::Unassigned);
                continue;
            }
            iana_compared[index] += 1;
            if actual != then {
                differences.push(format!(
                    "{}: the crate has {actual}, the IANA table for {} has {then}",
                    show(code_point),
                    expected.version
                ));
            }
        }
    }

    assert_eq!(code_points, 1_114_112, "code points compared");
    assert_eq!(surrogates, 2048, "surrogates compared");
    assert!(
        differences.is_empty(),
        "{} differences, the first of them: {:#?}",
        differences.len(),
        differences.iter().take(20).collect::<Vec<_>>()
    );

    // The branch of section 3 that decides each code point. With no
    // difference above, these are also properties of Unicode 17.0.0.
    let decided = |branch| decided_by.get(&branch).copied().unwrap_or(0);
    assert_eq!(decided(Branch::Exceptions), 41);
    assert_eq!(decided(Branch::BackwardCompatible), 0);
    assert_eq!(decided(Branch::Unassigned), 814_664);
    assert_eq!(decided(Branch::Ldh), 37);
    assert_eq!(decided(Branch::JoinControl), 2);
    assert_eq!(decided(Branch::Unstable), 6409);
    assert_eq!(decided(Branch::IgnorableProperties), 477);
    assert_eq!(decided(Branch::IgnorableBlocks), 315);
    assert_eq!(decided(Branch::OldHangulJamo), 355);
    assert_eq!(decided(Branch::LetterDigits), 143_165);
    assert_eq!(decided(Branch::Otherwise), 148_647);
    assert_eq!(decided_by.values().sum::<usize>(), 1_114_112);

    // The size of each category of section 2 on its own. A category is
    // larger than the number of code points its branch decides wherever an
    // earlier branch takes some of its members: of the 357 conjoining jamo,
    // the two fillers U+115F and U+1160 are default ignorable, so
    // IgnorableProperties decides them. D is the three blocks whole: 48,
    // 256 and 80 code points.
    let size = |letter| members.get(&letter).copied().unwrap_or(0);
    assert_eq!(size('A'), 148_941, "LetterDigits");
    assert_eq!(size('B'), 6411, "Unstable");
    assert_eq!(size('C'), 4265, "IgnorableProperties");
    assert_eq!(size('D'), 384, "IgnorableBlocks");
    assert_eq!(size('E'), 37, "LDH");
    assert_eq!(size('F'), 41, "Exceptions");
    assert_eq!(size('G'), 0, "BackwardCompatible");
    assert_eq!(size('H'), 2, "JoinControl");
    assert_eq!(size('I'), 357, "OldHangulJamo");
    assert_eq!(size('J'), 814_664, "Unassigned");

    // What each IANA table could be compared on: every code point but its
    // UNASSIGNED ones. The second number is how many of those have been
    // given a character since, which is why they are left out: the table
    // has nothing to say about them.
    assert_eq!(iana_compared, [249_769, 277_021, 277_575]);
    assert_eq!(iana_assigned_since, [49_679, 22_427, 21_873]);
    for (index, (expected, _)) in iana.iter().enumerate() {
        assert_eq!(
            iana_compared[index] + expected.unassigned,
            1_114_112,
            "{}",
            expected.version
        );
    }

    record(
        "rfc5892_derived_property",
        &[
            ("unicode_version", &dataset.unicode_version()),
            ("code_points", &code_points),
            ("surrogates", &surrogates),
            ("differences", &differences.len()),
            ("idna2008_txt_ranges", &idna2008.ranges),
            ("decided_by_exceptions", &decided(Branch::Exceptions)),
            (
                "decided_by_backward_compatible",
                &decided(Branch::BackwardCompatible),
            ),
            ("decided_by_unassigned", &decided(Branch::Unassigned)),
            ("decided_by_ldh", &decided(Branch::Ldh)),
            ("decided_by_join_control", &decided(Branch::JoinControl)),
            ("decided_by_unstable", &decided(Branch::Unstable)),
            (
                "decided_by_ignorable_properties",
                &decided(Branch::IgnorableProperties),
            ),
            (
                "decided_by_ignorable_blocks",
                &decided(Branch::IgnorableBlocks),
            ),
            (
                "decided_by_old_hangul_jamo",
                &decided(Branch::OldHangulJamo),
            ),
            ("decided_by_letter_digits", &decided(Branch::LetterDigits)),
            ("decided_by_otherwise", &decided(Branch::Otherwise)),
            ("letter_digits", &size('A')),
            ("unstable", &size('B')),
            ("ignorable_properties", &size('C')),
            ("ignorable_blocks", &size('D')),
            ("ldh", &size('E')),
            ("exceptions", &size('F')),
            ("backward_compatible", &size('G')),
            ("join_control", &size('H')),
            ("old_hangul_jamo", &size('I')),
            ("unassigned", &size('J')),
            ("iana_6.3.0_rows", &IANA_TABLES[0].rows),
            ("iana_6.3.0_compared", &iana_compared[0]),
            ("iana_6.3.0_unassigned_skipped", &IANA_TABLES[0].unassigned),
            ("iana_11.0.0_rows", &IANA_TABLES[1].rows),
            ("iana_11.0.0_compared", &iana_compared[1]),
            ("iana_11.0.0_unassigned_skipped", &IANA_TABLES[1].unassigned),
            ("iana_12.0.0_rows", &IANA_TABLES[2].rows),
            ("iana_12.0.0_compared", &iana_compared[2]),
            ("iana_12.0.0_unassigned_skipped", &IANA_TABLES[2].unassigned),
        ],
    );
}
