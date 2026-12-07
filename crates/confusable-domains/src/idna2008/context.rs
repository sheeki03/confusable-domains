// SPDX-License-Identifier: AGPL-3.0-only

//! The contextual rules of RFC 5892 appendix A: two for the CONTEXTJ
//! characters and seven for the CONTEXTO characters.
//!
//! The appendix writes each rule as pseudo-code that ends in True or False.
//! Three of its conventions matter here:
//!
//! - `Before(cp)` and `After(cp)` are the characters next to the one under
//!   test, in the order the label is stored in. At the start and at the end
//!   of the label they are Undefined, and "if any term of a rule evaluates
//!   to Undefined, further evaluation of the rule immediately terminates".
//!   RFC 5891 section 4.2.3.3 then says that a result that is "negative or
//!   inconclusive" makes the label invalid. So Undefined is a failure.
//! - A rule is evaluated for one occurrence of its character: "cp
//!   represents the code point to be tested". The regular expression of
//!   rule A.1 has U+200C in the middle, and it is matched around the
//!   occurrence under test, not anywhere in the label. A label with two
//!   non-joiners needs both in a valid place.
//! - `Script(cp)` is the Script property, not Script_Extensions.

use icu_properties::props::{CanonicalCombiningClass, JoiningType, Script};
use icu_properties::{CodePointMapData, CodePointMapDataBorrowed};

use crate::dataset::{Dataset, Idna2008Category};

use super::error::Idna2008Error;

/// RFC 5891 section 4.2.3.3: "The Unicode string MUST NOT contain any
/// characters whose validity is context-dependent, unless the validity is
/// positively confirmed by a contextual rule."
///
/// Every character of `label` that `dataset` has as CONTEXTJ or CONTEXTO
/// must have a rule, and the rule must hold where the character stands.
pub(super) fn check(dataset: &Dataset, index: usize, label: &[char]) -> Result<(), Idna2008Error> {
    let properties = Properties::new();
    for (position, &character) in label.iter().enumerate() {
        match dataset.idna2008_category(u32::from(character)) {
            Idna2008Category::ContextJ | Idna2008Category::ContextO => {}
            Idna2008Category::Pvalid
            | Idna2008Category::Disallowed
            | Idna2008Category::Unassigned => continue,
        }
        // "If such a code point is missing a rule, the label is invalid."
        let rule = Rule::of(character).ok_or(Idna2008Error::NoContextRule {
            label: index,
            code_point: character,
        })?;
        if !rule.holds(&properties, label, position) {
            return Err(rule.error(index, character));
        }
    }
    Ok(())
}

/// The nine rules of the appendix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// A.1, U+200C.
    ZeroWidthNonJoiner,
    /// A.2, U+200D.
    ZeroWidthJoiner,
    /// A.3, U+00B7.
    MiddleDot,
    /// A.4, U+0375.
    GreekKeraia,
    /// A.5, U+05F3.
    HebrewGeresh,
    /// A.6, U+05F4.
    HebrewGershayim,
    /// A.7, U+30FB.
    KatakanaMiddleDot,
    /// A.8, U+0660 to U+0669.
    ArabicIndicDigits,
    /// A.9, U+06F0 to U+06F9.
    ExtendedArabicIndicDigits,
}

impl Rule {
    /// The rule whose "Code point" field names `character`.
    fn of(character: char) -> Option<Rule> {
        match character {
            '\u{200C}' => Some(Rule::ZeroWidthNonJoiner),
            '\u{200D}' => Some(Rule::ZeroWidthJoiner),
            '\u{B7}' => Some(Rule::MiddleDot),
            '\u{375}' => Some(Rule::GreekKeraia),
            '\u{5F3}' => Some(Rule::HebrewGeresh),
            '\u{5F4}' => Some(Rule::HebrewGershayim),
            '\u{30FB}' => Some(Rule::KatakanaMiddleDot),
            '\u{660}'..='\u{669}' => Some(Rule::ArabicIndicDigits),
            '\u{6F0}'..='\u{6F9}' => Some(Rule::ExtendedArabicIndicDigits),
            _ => None,
        }
    }

    /// The error for a character that breaks this rule.
    fn error(self, label: usize, code_point: char) -> Idna2008Error {
        match self {
            Rule::ZeroWidthNonJoiner => Idna2008Error::ZeroWidthNonJoiner { label },
            Rule::ZeroWidthJoiner => Idna2008Error::ZeroWidthJoiner { label },
            Rule::MiddleDot => Idna2008Error::MiddleDot { label },
            Rule::GreekKeraia => Idna2008Error::GreekKeraia { label },
            Rule::HebrewGeresh => Idna2008Error::HebrewGeresh { label },
            Rule::HebrewGershayim => Idna2008Error::HebrewGershayim { label },
            Rule::KatakanaMiddleDot => Idna2008Error::KatakanaMiddleDot { label },
            Rule::ArabicIndicDigits => Idna2008Error::ArabicIndicDigit { label, code_point },
            Rule::ExtendedArabicIndicDigits => {
                Idna2008Error::ExtendedArabicIndicDigit { label, code_point }
            }
        }
    }

    /// Whether the rule gives True for the character at `position` of
    /// `label`.
    fn holds(self, properties: &Properties, label: &[char], position: usize) -> bool {
        let before = position
            .checked_sub(1)
            .and_then(|index| label.get(index))
            .copied();
        let after = label.get(position + 1).copied();
        match self {
            // A.1:
            //   False;
            //   If Canonical_Combining_Class(Before(cp)) .eq. Virama Then True;
            //   If RegExpMatch((Joining_Type:{L,D})(Joining_Type:T)*\u200C
            //     (Joining_Type:T)*(Joining_Type:{R,D})) Then True;
            Rule::ZeroWidthNonJoiner => {
                // Before(cp) is Undefined for the first character, and that
                // ends the rule.
                let Some(before) = before else {
                    return false;
                };
                properties.is_virama(before) || properties.joins_across(label, position)
            }
            // A.2:
            //   False;
            //   If Canonical_Combining_Class(Before(cp)) .eq. Virama Then True;
            Rule::ZeroWidthJoiner => before.is_some_and(|before| properties.is_virama(before)),
            // A.3:
            //   False;
            //   If Before(cp) .eq. U+006C And After(cp) .eq. U+006C Then True;
            Rule::MiddleDot => before == Some('l') && after == Some('l'),
            // A.4:
            //   False;
            //   If Script(After(cp)) .eq. Greek Then True;
            Rule::GreekKeraia => {
                after.is_some_and(|after| properties.script.get(after) == Script::Greek)
            }
            // A.5 and A.6:
            //   False;
            //   If Script(Before(cp)) .eq. Hebrew Then True;
            Rule::HebrewGeresh | Rule::HebrewGershayim => {
                before.is_some_and(|before| properties.script.get(before) == Script::Hebrew)
            }
            // A.7:
            //   False;
            //   For All Characters:
            //     If Script(cp) .in. {Hiragana, Katakana, Han} Then True;
            //   End For;
            Rule::KatakanaMiddleDot => label.iter().any(|&character| {
                let script = properties.script.get(character);
                script == Script::Hiragana || script == Script::Katakana || script == Script::Han
            }),
            // A.8:
            //   True;
            //   For All Characters:
            //     If cp .in. 06F0..06F9 Then False;
            //   End For;
            Rule::ArabicIndicDigits => !label
                .iter()
                .any(|character| ('\u{6F0}'..='\u{6F9}').contains(character)),
            // A.9:
            //   True;
            //   For All Characters:
            //     If cp .in. 0660..0669 Then False;
            //   End For;
            Rule::ExtendedArabicIndicDigits => !label
                .iter()
                .any(|character| ('\u{660}'..='\u{669}').contains(character)),
        }
    }
}

/// The three Unicode properties the rules read, from ICU4X.
struct Properties {
    combining_class: CodePointMapDataBorrowed<'static, CanonicalCombiningClass>,
    joining_type: CodePointMapDataBorrowed<'static, JoiningType>,
    script: CodePointMapDataBorrowed<'static, Script>,
}

impl Properties {
    fn new() -> Properties {
        Properties {
            combining_class: CodePointMapData::<CanonicalCombiningClass>::new(),
            joining_type: CodePointMapData::<JoiningType>::new(),
            script: CodePointMapData::<Script>::new(),
        }
    }

    /// Whether `character` has Canonical_Combining_Class Virama, which is
    /// class 9.
    fn is_virama(&self, character: char) -> bool {
        self.combining_class.get(character) == CanonicalCombiningClass::Virama
    }

    /// The regular expression of rule A.1, matched around the non-joiner at
    /// `position`:
    ///
    /// ```text
    /// (Joining_Type:{L,D})(Joining_Type:T)*\u200C(Joining_Type:T)*(Joining_Type:{R,D})
    /// ```
    ///
    /// Going back from the non-joiner past any transparent characters, the
    /// first other character joins on its left side (L) or on both (D);
    /// going forward the same way, the first other character joins on its
    /// right side (R) or on both.
    fn joins_across(&self, label: &[char], position: usize) -> bool {
        let is_transparent =
            |character: &&char| self.joining_type.get(**character) == JoiningType::Transparent;
        let before = label
            .get(..position)
            .and_then(|characters| characters.iter().rev().find(|c| !is_transparent(c)));
        let after = label
            .get(position + 1..)
            .and_then(|characters| characters.iter().find(|c| !is_transparent(c)));
        let (Some(&before), Some(&after)) = (before, after) else {
            return false;
        };
        let before = self.joining_type.get(before);
        let after = self.joining_type.get(after);
        (before == JoiningType::LeftJoining || before == JoiningType::DualJoining)
            && (after == JoiningType::RightJoining || after == JoiningType::DualJoining)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The characters the tests are built from, with the property each is
    // there for.

    /// DEVANAGARI LETTER KA.
    const KA: char = '\u{915}';
    /// DEVANAGARI SIGN VIRAMA: Canonical_Combining_Class 9.
    const VIRAMA: char = '\u{94D}';
    /// DEVANAGARI LETTER SSA.
    const SSA: char = '\u{937}';
    /// ARABIC LETTER BEH: Joining_Type D.
    const BEH: char = '\u{628}';
    /// ARABIC LETTER ALEF: Joining_Type R.
    const ALEF: char = '\u{627}';
    /// ARABIC FATHA: Joining_Type T.
    const FATHA: char = '\u{64E}';
    /// PHAGS-PA SUPERFIXED LETTER RA: Joining_Type L.
    const SUPERFIXED_RA: char = '\u{A872}';
    /// PHAGS-PA LETTER KA: Joining_Type D.
    const PHAGS_PA_KA: char = '\u{A840}';
    const ZWNJ: char = '\u{200C}';
    const ZWJ: char = '\u{200D}';
    const MIDDLE_DOT: char = '\u{B7}';
    const KERAIA: char = '\u{375}';
    const GERESH: char = '\u{5F3}';
    const GERSHAYIM: char = '\u{5F4}';
    const KATAKANA_MIDDLE_DOT: char = '\u{30FB}';

    fn checked(label: &str) -> Result<(), Idna2008Error> {
        let characters: Vec<char> = label.chars().collect();
        check(Dataset::embedded(), 3, &characters)
    }

    fn text(characters: &[char]) -> String {
        characters.iter().collect()
    }

    #[test]
    fn the_test_characters_have_the_properties_they_stand_for() {
        let properties = Properties::new();
        assert!(properties.is_virama(VIRAMA));
        assert!(!properties.is_virama(KA));
        let joining_type = |c| properties.joining_type.get(c);
        assert_eq!(joining_type(BEH), JoiningType::DualJoining);
        assert_eq!(joining_type(ALEF), JoiningType::RightJoining);
        assert_eq!(joining_type(FATHA), JoiningType::Transparent);
        assert_eq!(joining_type(SUPERFIXED_RA), JoiningType::LeftJoining);
        assert_eq!(joining_type(PHAGS_PA_KA), JoiningType::DualJoining);
        assert_eq!(joining_type('a'), JoiningType::NonJoining);
        // The joiners themselves: the non-joiner does not join, and the
        // joiner causes joining without being transparent.
        assert_eq!(joining_type(ZWNJ), JoiningType::NonJoining);
        assert_eq!(joining_type(ZWJ), JoiningType::JoinCausing);
        // The Script of KATAKANA MIDDLE DOT is Common, as the note in
        // appendix A.7 says, so it does not satisfy its own rule.
        assert_eq!(properties.script.get(KATAKANA_MIDDLE_DOT), Script::Common);
    }

    #[test]
    fn every_context_character_of_the_dataset_has_a_rule() {
        // RFC 5891 section 4.2.3.3: a CONTEXTJ or CONTEXTO code point "MUST
        // have a non-null rule". The dataset has 2 and 25 of them.
        let dataset = Dataset::embedded();
        let mut joiners = Vec::new();
        let mut others = Vec::new();
        for character in '\0'..=char::MAX {
            match dataset.idna2008_category(u32::from(character)) {
                Idna2008Category::ContextJ => joiners.push(character),
                Idna2008Category::ContextO => others.push(character),
                _ => {
                    // And no rule is for a character of another category.
                    assert_eq!(Rule::of(character), None, "{character:?}");
                    continue;
                }
            }
            assert!(Rule::of(character).is_some(), "{character:?}");
        }
        assert_eq!(joiners, [ZWNJ, ZWJ]);
        assert_eq!(others.len(), 25);
    }

    // A.1 ZERO WIDTH NON-JOINER.

    #[test]
    fn a1_non_joiner_after_a_virama() {
        // "immediately following a virama", the appendix's Indic case.
        assert_eq!(checked(&text(&[KA, VIRAMA, ZWNJ, SSA])), Ok(()));
        // At the end of the label too: the first test does not look at
        // what follows.
        assert_eq!(checked(&text(&[KA, VIRAMA, ZWNJ])), Ok(()));
    }

    #[test]
    fn a1_non_joiner_between_joining_letters() {
        // "in a context where it breaks a cursive connection".
        assert_eq!(checked(&text(&[BEH, ZWNJ, BEH])), Ok(()));
        // D before and R after.
        assert_eq!(checked(&text(&[BEH, ZWNJ, ALEF])), Ok(()));
        // L before and D after.
        assert_eq!(checked(&text(&[SUPERFIXED_RA, ZWNJ, PHAGS_PA_KA])), Ok(()));
        // Transparent characters on either side are skipped.
        assert_eq!(checked(&text(&[BEH, FATHA, ZWNJ, BEH])), Ok(()));
        assert_eq!(checked(&text(&[BEH, ZWNJ, FATHA, BEH])), Ok(()));
        assert_eq!(
            checked(&text(&[BEH, FATHA, FATHA, ZWNJ, FATHA, FATHA, ALEF])),
            Ok(())
        );
    }

    #[test]
    fn a1_non_joiner_elsewhere() {
        let rejected = Err(Idna2008Error::ZeroWidthNonJoiner { label: 3 });
        for label in [
            // First in the label: Before(cp) is Undefined.
            text(&[ZWNJ, BEH]),
            text(&[ZWNJ]),
            // Nothing after it to join.
            text(&[BEH, ZWNJ]),
            text(&[BEH, ZWNJ, FATHA]),
            // Between letters that do not join.
            text(&['a', ZWNJ, 'b']),
            text(&[BEH, ZWNJ, 'b']),
            text(&['a', ZWNJ, BEH]),
            // R before: ALEF joins only on its right, towards the letter
            // before it.
            text(&[ALEF, ZWNJ, BEH]),
            // L after: the superfixed letter joins only on its left.
            text(&[PHAGS_PA_KA, ZWNJ, SUPERFIXED_RA]),
            // Only transparent characters before it.
            text(&[FATHA, ZWNJ, BEH]),
            // Two in a row: neither has a joining letter on both sides,
            // because the other non-joiner is not transparent.
            text(&[BEH, ZWNJ, ZWNJ, BEH]),
            // After a virama's base, not after the virama.
            text(&[KA, ZWNJ, VIRAMA, SSA]),
        ] {
            assert_eq!(checked(&label), rejected, "{label:?}");
        }
    }

    #[test]
    fn a1_each_non_joiner_is_tested_where_it_stands() {
        // The first is between joining letters. The second is at the end.
        // A match of the regular expression anywhere in the label would
        // let both through.
        assert_eq!(
            checked(&text(&[BEH, ZWNJ, BEH, ZWNJ])),
            Err(Idna2008Error::ZeroWidthNonJoiner { label: 3 })
        );
        assert_eq!(checked(&text(&[BEH, ZWNJ, BEH, ZWNJ, BEH])), Ok(()));
    }

    // A.2 ZERO WIDTH JOINER.

    #[test]
    fn a2_joiner_after_a_virama() {
        assert_eq!(checked(&text(&[KA, VIRAMA, ZWJ, SSA])), Ok(()));
        assert_eq!(checked(&text(&[KA, VIRAMA, ZWJ])), Ok(()));
    }

    #[test]
    fn a2_joiner_elsewhere() {
        let rejected = Err(Idna2008Error::ZeroWidthJoiner { label: 3 });
        for label in [
            text(&[ZWJ]),
            text(&[ZWJ, KA]),
            text(&[KA, ZWJ, SSA]),
            // Where the non-joiner is allowed and the joiner is not: the
            // second test of rule A.1 is not part of rule A.2.
            text(&[BEH, ZWJ, BEH]),
            text(&['a', ZWJ, 'b']),
            // After the letter, before the virama.
            text(&[KA, ZWJ, VIRAMA]),
        ] {
            assert_eq!(checked(&label), rejected, "{label:?}");
        }
    }

    // A.3 MIDDLE DOT.

    #[test]
    fn a3_middle_dot_between_two_l() {
        // "used to permit the Catalan character ela geminada".
        assert_eq!(checked("col\u{B7}legi"), Ok(()));
        assert_eq!(checked("l\u{B7}l"), Ok(()));
        assert_eq!(checked("l\u{B7}l\u{B7}l"), Ok(()));
    }

    #[test]
    fn a3_middle_dot_elsewhere() {
        let rejected = Err(Idna2008Error::MiddleDot { label: 3 });
        for label in [
            "a\u{B7}l",
            "l\u{B7}a",
            // Before(cp) or After(cp) is Undefined.
            "\u{B7}l",
            "l\u{B7}",
            "\u{B7}",
            // Two dots between the letters: each has an l on one side only.
            "l\u{B7}\u{B7}l",
            // LATIN SMALL LETTER L WITH STROKE is not U+006C.
            "\u{142}\u{B7}\u{142}",
            // Neither is the upper-case letter.
            "L\u{B7}L",
        ] {
            assert_eq!(checked(label), rejected, "{label:?}");
        }
        assert_eq!(MIDDLE_DOT, '\u{B7}');
    }

    // A.4 GREEK LOWER NUMERAL SIGN (KERAIA).

    #[test]
    fn a4_keraia_before_a_greek_character() {
        // "The script of the following character MUST be Greek."
        assert_eq!(checked(&text(&[KERAIA, '\u{3B1}'])), Ok(()));
        assert_eq!(checked(&text(&['a', KERAIA, '\u{3B2}', 'b'])), Ok(()));
        // A Greek character from the Greek Extended block.
        assert_eq!(checked(&text(&[KERAIA, '\u{1F00}'])), Ok(()));
        // The keraia itself has Script Greek, so one may follow another.
        assert_eq!(checked(&text(&[KERAIA, KERAIA, '\u{3B1}'])), Ok(()));
    }

    #[test]
    fn a4_keraia_elsewhere() {
        let rejected = Err(Idna2008Error::GreekKeraia { label: 3 });
        for label in [
            // After(cp) is Undefined.
            text(&[KERAIA]),
            text(&['\u{3B1}', KERAIA]),
            // The following character is not Greek.
            text(&[KERAIA, 'a']),
            text(&['\u{3B1}', KERAIA, 'a']),
            text(&[KERAIA, '1']),
            // GREEK NUMERAL SIGN, the upper keraia, has Script Common.
            text(&[KERAIA, '\u{374}']),
            // A Coptic letter of the Greek and Coptic block: Script Coptic.
            text(&[KERAIA, '\u{3E3}']),
        ] {
            assert_eq!(checked(&label), rejected, "{label:?}");
        }
    }

    // A.5 HEBREW PUNCTUATION GERESH and A.6 HEBREW PUNCTUATION GERSHAYIM.

    #[test]
    fn a5_geresh_after_a_hebrew_character() {
        // "The script of the preceding character MUST be Hebrew."
        assert_eq!(checked(&text(&['\u{5D0}', GERESH])), Ok(()));
        assert_eq!(checked(&text(&['\u{5D0}', GERESH, 'a'])), Ok(()));
        // After a Hebrew point, which has Script Hebrew too.
        assert_eq!(checked(&text(&['\u{5D0}', '\u{5B8}', GERESH])), Ok(()));
    }

    #[test]
    fn a5_geresh_elsewhere() {
        let rejected = Err(Idna2008Error::HebrewGeresh { label: 3 });
        for label in [
            // Before(cp) is Undefined.
            text(&[GERESH]),
            text(&[GERESH, '\u{5D0}']),
            // The preceding character is not Hebrew.
            text(&['a', GERESH]),
            text(&['a', GERESH, '\u{5D0}']),
            text(&['\u{627}', GERESH]),
            // Another geresh: its Script is Hebrew, so only the first one
            // here, which follows a Latin letter, fails.
            text(&['a', GERESH, GERESH]),
        ] {
            assert_eq!(checked(&label), rejected, "{label:?}");
        }
    }

    #[test]
    fn a6_gershayim_after_a_hebrew_character() {
        assert_eq!(checked(&text(&['\u{5D0}', GERSHAYIM, '\u{5D1}'])), Ok(()));
        assert_eq!(checked(&text(&['\u{5D0}', GERSHAYIM])), Ok(()));
    }

    #[test]
    fn a6_gershayim_elsewhere() {
        let rejected = Err(Idna2008Error::HebrewGershayim { label: 3 });
        for label in [
            text(&[GERSHAYIM]),
            text(&[GERSHAYIM, '\u{5D0}']),
            text(&['a', GERSHAYIM]),
            text(&['1', GERSHAYIM, '\u{5D0}']),
        ] {
            assert_eq!(checked(&label), rejected, "{label:?}");
        }
    }

    // A.7 KATAKANA MIDDLE DOT.

    #[test]
    fn a7_katakana_middle_dot_with_kana_or_han() {
        // "at least one character in the label to be in one of those
        // scripts", anywhere in the label.
        for label in [
            // Katakana on both sides.
            "\u{30A2}\u{30FB}\u{30A4}",
            // Hiragana before it.
            "\u{3042}\u{30FB}",
            // Han after it.
            "\u{30FB}\u{4E2D}",
            // Not next to it.
            "a\u{30FB}b\u{30A2}",
            "\u{4E2D}ab\u{30FB}\u{30FB}",
        ] {
            assert_eq!(checked(label), Ok(()), "{label:?}");
        }
    }

    #[test]
    fn a7_katakana_middle_dot_without_them() {
        let rejected = Err(Idna2008Error::KatakanaMiddleDot { label: 3 });
        for label in [
            "\u{30FB}",
            "\u{30FB}\u{30FB}",
            "a\u{30FB}b",
            // KATAKANA-HIRAGANA PROLONGED SOUND MARK has Script Common.
            "\u{30FB}\u{30FC}",
            // HANGUL SYLLABLE GA is none of the three scripts.
            "\u{AC00}\u{30FB}",
        ] {
            assert_eq!(checked(label), rejected, "{label:?}");
        }
    }

    // A.8 ARABIC-INDIC DIGITS and A.9 EXTENDED ARABIC-INDIC DIGITS.

    #[test]
    fn a8_and_a9_digits_of_one_kind() {
        // "Can not be mixed with Extended Arabic-Indic Digits", and the
        // other way round. Each kind alone, and next to European digits,
        // which these two rules say nothing about.
        assert_eq!(checked("\u{660}\u{661}\u{669}"), Ok(()));
        assert_eq!(checked("\u{6F0}\u{6F1}\u{6F9}"), Ok(()));
        assert_eq!(checked("a\u{660}1"), Ok(()));
        assert_eq!(checked("a\u{6F0}1"), Ok(()));
    }

    #[test]
    fn a8_and_a9_digits_of_both_kinds() {
        // The first digit of the label is the one whose rule is evaluated
        // first, so it names the error.
        assert_eq!(
            checked("\u{661}\u{6F1}"),
            Err(Idna2008Error::ArabicIndicDigit {
                label: 3,
                code_point: '\u{661}'
            })
        );
        assert_eq!(
            checked("\u{6F1}\u{661}"),
            Err(Idna2008Error::ExtendedArabicIndicDigit {
                label: 3,
                code_point: '\u{6F1}'
            })
        );
        // Not next to each other.
        assert_eq!(
            checked("\u{660}abc\u{6F9}"),
            Err(Idna2008Error::ArabicIndicDigit {
                label: 3,
                code_point: '\u{660}'
            })
        );
        assert_eq!(
            checked("a\u{6F0}bc\u{669}"),
            Err(Idna2008Error::ExtendedArabicIndicDigit {
                label: 3,
                code_point: '\u{6F0}'
            })
        );
        // Every digit of each kind against every digit of the other, in
        // both orders: the two ranges are ten digits each, from zero to
        // nine.
        for arabic_indic in '\u{660}'..='\u{669}' {
            for extended in '\u{6F0}'..='\u{6F9}' {
                assert_eq!(
                    checked(&text(&[arabic_indic, extended])),
                    Err(Idna2008Error::ArabicIndicDigit {
                        label: 3,
                        code_point: arabic_indic
                    }),
                    "{arabic_indic:?} {extended:?}"
                );
                assert_eq!(
                    checked(&text(&[extended, arabic_indic])),
                    Err(Idna2008Error::ExtendedArabicIndicDigit {
                        label: 3,
                        code_point: extended
                    }),
                    "{extended:?} {arabic_indic:?}"
                );
            }
        }
        // The characters just outside the two ranges are not digits of
        // either kind: U+066A ARABIC PERCENT SIGN and U+06EF, a letter.
        assert_eq!(checked("\u{660}\u{6EF}"), Ok(()));
        assert_eq!(checked("\u{6F0}\u{66A}"), Ok(()));
    }

    // The rules together, and the dataset.

    #[test]
    fn the_first_character_whose_rule_fails_is_reported() {
        assert_eq!(
            checked("l\u{B7}a\u{30FB}"),
            Err(Idna2008Error::MiddleDot { label: 3 })
        );
        assert_eq!(
            checked("\u{30FB}l\u{B7}a"),
            Err(Idna2008Error::KatakanaMiddleDot { label: 3 })
        );
        // The first rule holds, the second does not.
        assert_eq!(
            checked("l\u{B7}l\u{30FB}"),
            Err(Idna2008Error::KatakanaMiddleDot { label: 3 })
        );
    }

    #[test]
    fn labels_without_context_characters_pass() {
        for label in ["", "a", "example", "b\u{FC}cher", "\u{4E2D}\u{6587}"] {
            assert_eq!(checked(label), Ok(()), "{label:?}");
        }
    }

    #[test]
    fn a_context_character_without_a_rule_is_rejected() {
        // A dataset in which the letter q needs a contextual rule, as a
        // later version of the tables could say of some character. There
        // is no rule for q.
        let dataset = Dataset::from_unverified(
            b"confusable-domains-data\n\
              format-version 1\n\
              dataset-version 1\n\
              unicode-version 17.0.0\n\
              [confusables]\n\
              [idna2008]\n\
              0000..0060;DISALLOWED\n\
              0061..0070;PVALID\n\
              0071..0071;CONTEXTO\n\
              0072..007A;PVALID\n\
              007B..00B6;DISALLOWED\n\
              00B7..00B7;PVALID\n\
              00B8..10FFFF;DISALLOWED\n",
        )
        .expect("the dataset parses");
        let with = |label: &str| {
            let characters: Vec<char> = label.chars().collect();
            check(&dataset, 0, &characters)
        };
        assert_eq!(
            with("aqb"),
            Err(Idna2008Error::NoContextRule {
                label: 0,
                code_point: 'q'
            })
        );
        assert_eq!(with("ab"), Ok(()));
        // The same dataset has MIDDLE DOT as PVALID, so its rule is not
        // asked: the category decides whether a rule applies.
        assert_eq!(with("a\u{B7}b"), Ok(()));
        assert_eq!(
            checked("a\u{B7}b"),
            Err(Idna2008Error::MiddleDot { label: 3 })
        );
    }
}
