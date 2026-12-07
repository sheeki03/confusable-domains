// SPDX-License-Identifier: AGPL-3.0-only

//! The Bidi rule of RFC 5893, applied across the whole name.
//!
//! RFC 5893 section 1.4 defines the terms. "An RTL label is a label that
//! contains at least one character of type R, AL, or AN." "A "Bidi domain
//! name" is a domain name that contains at least one RTL label." Section 2
//! then gives the rule, six conditions that apply "to labels in Bidi domain
//! names": to every label of such a name, and the section adds that "even
//! LTR labels and pure ASCII labels have to be tested". A name with no
//! character of those three classes is not a Bidi domain name, and the rule
//! says nothing about it.
//!
//! The RFC uses "RTL label" in two ways. Section 1.4 defines it by what the
//! label contains, and condition 1 of the rule by how the label begins: "If
//! it has the R or AL property, it is an RTL label; if it has the L
//! property, it is an LTR label." The first decides here whether the rule
//! applies to the name, and the second which conditions apply to a label.
//! For a label that passes condition 1 the two differ only if it begins
//! with L and holds an R, AL or AN, and such a label is invalid under
//! either: as an LTR label it breaks condition 5, which is what is
//! reported, and as an RTL label it would break condition 2.

use icu_properties::props::BidiClass;
use icu_properties::{CodePointMapData, CodePointMapDataBorrowed};

use super::error::{BidiCondition, Idna2008Error};

/// RFC 5891 section 4.2.3.4, with the rule of RFC 5893 section 2.
///
/// `labels` are the labels of one name in their Unicode form: for an
/// A-label, what it decodes to. If any of them has a character of
/// Bidi_Class R, AL or AN, every one of them must satisfy the rule.
pub(super) fn check<'a>(
    labels: impl Iterator<Item = &'a str> + Clone,
) -> Result<(), Idna2008Error> {
    let bidi_class = CodePointMapData::<BidiClass>::new();
    let is_bidi_domain_name = labels.clone().any(|label| {
        label.chars().any(|character| {
            let class = bidi_class.get(character);
            class == BidiClass::RightToLeft
                || class == BidiClass::ArabicLetter
                || class == BidiClass::ArabicNumber
        })
    });
    if !is_bidi_domain_name {
        return Ok(());
    }
    for (index, label) in labels.enumerate() {
        check_label(bidi_class, index, label)?;
    }
    Ok(())
}

/// The six conditions for one label. They are tested in the order the RFC
/// numbers them, and the first that fails is reported.
fn check_label(
    bidi_class: CodePointMapDataBorrowed<'static, BidiClass>,
    index: usize,
    label: &str,
) -> Result<(), Idna2008Error> {
    let class = |character: char| bidi_class.get(character);
    let fail = |condition, code_point| {
        Err(Idna2008Error::Bidi {
            label: index,
            condition,
            code_point,
        })
    };
    // The validation of names never passes an empty label; there is
    // nothing in one to test.
    let Some(first) = label.chars().next() else {
        return Ok(());
    };

    // 1. "The first character must be a character with Bidi property L, R,
    //    or AL. If it has the R or AL property, it is an RTL label; if it
    //    has the L property, it is an LTR label."
    let first_class = class(first);
    let is_rtl = if first_class == BidiClass::RightToLeft || first_class == BidiClass::ArabicLetter
    {
        true
    } else if first_class == BidiClass::LeftToRight {
        false
    } else {
        return fail(BidiCondition::FirstCharacter, first);
    };

    // What both kinds of label may contain besides their letters.
    let is_common = |class: BidiClass| {
        class == BidiClass::EuropeanNumber
            || class == BidiClass::EuropeanSeparator
            || class == BidiClass::CommonSeparator
            || class == BidiClass::EuropeanTerminator
            || class == BidiClass::OtherNeutral
            || class == BidiClass::BoundaryNeutral
            || class == BidiClass::NonspacingMark
    };
    // The last character that is not a nonspacing mark: "the end of the
    // label must be a character … followed by zero or more characters with
    // Bidi property NSM". There always is one, because the first character
    // is not a nonspacing mark.
    let end = label
        .chars()
        .rev()
        .find(|&character| class(character) != BidiClass::NonspacingMark);

    if is_rtl {
        // 2. "In an RTL label, only characters with the Bidi properties R,
        //    AL, AN, EN, ES, CS, ET, ON, BN, or NSM are allowed."
        for character in label.chars() {
            let class = class(character);
            let allowed = class == BidiClass::RightToLeft
                || class == BidiClass::ArabicLetter
                || class == BidiClass::ArabicNumber
                || is_common(class);
            if !allowed {
                return fail(BidiCondition::RtlCharacters, character);
            }
        }
        // 3. "In an RTL label, the end of the label must be a character
        //    with Bidi property R, AL, EN, or AN, followed by zero or more
        //    characters with Bidi property NSM."
        if let Some(end) = end {
            let class = class(end);
            let allowed = class == BidiClass::RightToLeft
                || class == BidiClass::ArabicLetter
                || class == BidiClass::EuropeanNumber
                || class == BidiClass::ArabicNumber;
            if !allowed {
                return fail(BidiCondition::RtlEnd, end);
            }
        }
        // 4. "In an RTL label, if an EN is present, no AN may be present,
        //    and vice versa." The character reported is the first number of
        //    the kind that comes second.
        let mut first_number = None;
        for character in label.chars() {
            let class = class(character);
            if class != BidiClass::EuropeanNumber && class != BidiClass::ArabicNumber {
                continue;
            }
            match first_number {
                None => first_number = Some(class),
                Some(kind) if kind != class => {
                    return fail(BidiCondition::RtlNumbers, character);
                }
                Some(_) => {}
            }
        }
    } else {
        // 5. "In an LTR label, only characters with the Bidi properties L,
        //    EN, ES, CS, ET, ON, BN, or NSM are allowed."
        for character in label.chars() {
            let class = class(character);
            if class != BidiClass::LeftToRight && !is_common(class) {
                return fail(BidiCondition::LtrCharacters, character);
            }
        }
        // 6. "In an LTR label, the end of the label must be a character
        //    with Bidi property L or EN, followed by zero or more
        //    characters with Bidi property NSM."
        if let Some(end) = end {
            let class = class(end);
            if class != BidiClass::LeftToRight && class != BidiClass::EuropeanNumber {
                return fail(BidiCondition::LtrEnd, end);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // One character of each Bidi class the rule names. A unit test checks
    // the classes.

    /// L.
    const L: char = 'a';
    /// R: HEBREW LETTER ALEF.
    const R: char = '\u{5D0}';
    /// AL: ARABIC LETTER ALEF.
    const AL: char = '\u{627}';
    /// AN: ARABIC-INDIC DIGIT ONE.
    const AN: char = '\u{661}';
    /// EN: DIGIT ONE.
    const EN: char = '1';
    /// ES: HYPHEN-MINUS.
    const ES: char = '-';
    /// CS: COMMA.
    const CS: char = ',';
    /// ET: PERCENT SIGN.
    const ET: char = '%';
    /// ON: MIDDLE DOT.
    const ON: char = '\u{B7}';
    /// BN: ZERO WIDTH JOINER.
    const BN: char = '\u{200D}';
    /// NSM: COMBINING GRAVE ACCENT.
    const NSM: char = '\u{300}';
    /// WS: SPACE. Not allowed in any label of a Bidi domain name.
    const WS: char = ' ';
    /// B: LINE FEED. Not allowed either.
    const B: char = '\n';

    fn text(characters: &[char]) -> String {
        characters.iter().collect()
    }

    /// The rule on a name given as its labels.
    fn name(labels: &[&[char]]) -> Result<(), Idna2008Error> {
        let labels: Vec<String> = labels.iter().map(|label| text(label)).collect();
        check(labels.iter().map(String::as_str))
    }

    /// The rule on one label, in a name whose other label makes it a Bidi
    /// domain name. The label under test is label 0.
    fn label(characters: &[char]) -> Result<(), Idna2008Error> {
        name(&[characters, &[R]])
    }

    fn broken(condition: BidiCondition, code_point: char) -> Result<(), Idna2008Error> {
        Err(Idna2008Error::Bidi {
            label: 0,
            condition,
            code_point,
        })
    }

    #[test]
    fn the_test_characters_have_the_classes_they_stand_for() {
        let bidi_class = CodePointMapData::<BidiClass>::new();
        for (character, class) in [
            (L, BidiClass::LeftToRight),
            (R, BidiClass::RightToLeft),
            (AL, BidiClass::ArabicLetter),
            (AN, BidiClass::ArabicNumber),
            (EN, BidiClass::EuropeanNumber),
            (ES, BidiClass::EuropeanSeparator),
            (CS, BidiClass::CommonSeparator),
            (ET, BidiClass::EuropeanTerminator),
            (ON, BidiClass::OtherNeutral),
            (BN, BidiClass::BoundaryNeutral),
            (NSM, BidiClass::NonspacingMark),
            (WS, BidiClass::WhiteSpace),
            (B, BidiClass::ParagraphSeparator),
            // RFC 5893 section 1.4: EN is "0-9, and Extended Arabic-Indic
            // numbers", and AN "encompasses the Arabic-Indic numbers".
            ('\u{6F1}', BidiClass::EuropeanNumber),
            ('\u{660}', BidiClass::ArabicNumber),
        ] {
            assert_eq!(bidi_class.get(character), class, "{character:?}");
        }
    }

    // When the rule applies.

    #[test]
    fn a_name_without_r_al_or_an_is_not_tested() {
        // Each of these labels would break the rule in a Bidi domain name:
        // a digit first, a hyphen last, a separator and white space inside.
        assert_eq!(name(&[&[EN, L], &[L, ES], &[L, CS, WS, L]]), Ok(()));
        assert_eq!(name(&[&[NSM], &[ET]]), Ok(()));
        assert_eq!(name(&[]), Ok(()));
        // An extended Arabic-Indic digit is EN, not AN, so it does not make
        // a name a Bidi domain name.
        assert_eq!(name(&[&['\u{6F1}', L]]), Ok(()));
    }

    #[test]
    fn one_rtl_label_puts_every_label_under_the_rule() {
        // "even LTR labels and pure ASCII labels have to be tested".
        for right_to_left in [R, AL] {
            assert_eq!(
                name(&[&[EN, L], &[right_to_left]]),
                broken(BidiCondition::FirstCharacter, EN),
                "{right_to_left:?}"
            );
        }
        // The label that breaks the rule may come after the RTL label, and
        // the error carries its index.
        assert_eq!(
            name(&[&[L], &[R], &[EN, L]]),
            Err(Idna2008Error::Bidi {
                label: 2,
                condition: BidiCondition::FirstCharacter,
                code_point: EN
            })
        );
        // An AN alone makes its label an RTL label and the name a Bidi
        // domain name, by the definitions of section 1.4.
        assert_eq!(
            name(&[&[EN, L], &[L, AN]]),
            broken(BidiCondition::FirstCharacter, EN)
        );
    }

    #[test]
    fn the_first_label_that_breaks_the_rule_is_reported() {
        assert_eq!(
            name(&[&[R], &[L, ES], &[EN]]),
            Err(Idna2008Error::Bidi {
                label: 1,
                condition: BidiCondition::LtrEnd,
                code_point: ES
            })
        );
    }

    #[test]
    fn names_that_satisfy_the_rule() {
        // RFC 5893 section 3 writes R1.R2.ltr style names: right-to-left
        // and left-to-right labels side by side.
        assert_eq!(name(&[&[R, R], &[AL, AL], &[L, L]]), Ok(()));
        assert_eq!(name(&[&[L], &[R]]), Ok(()));
        assert_eq!(name(&[&[R]]), Ok(()));
        assert_eq!(name(&[&[AL, EN], &[L, EN, L]]), Ok(()));
    }

    // Condition 1.

    #[test]
    fn condition_1_the_first_character_is_l_r_or_al() {
        for first in [L, R, AL] {
            assert_eq!(label(&[first]), Ok(()), "{first:?}");
        }
        for first in [AN, EN, ES, CS, ET, ON, BN, NSM, WS, B] {
            // Followed by a letter of each direction: neither helps.
            assert_eq!(
                label(&[first, L]),
                broken(BidiCondition::FirstCharacter, first),
                "{first:?}"
            );
            assert_eq!(
                label(&[first, R]),
                broken(BidiCondition::FirstCharacter, first),
                "{first:?}"
            );
        }
    }

    #[test]
    fn condition_1_the_strings_with_numbers_of_section_4_3() {
        // "Consider the strings ALEF 5 (HEBREW LETTER ALEF + DIGIT FIVE)
        // and 5 ALEF. … only one of those should be permitted".
        assert_eq!(name(&[&[R, '5']]), Ok(()));
        assert_eq!(
            name(&[&['5', R]]),
            broken(BidiCondition::FirstCharacter, '5')
        );
    }

    // Conditions 2, 3 and 4: RTL labels.

    #[test]
    fn condition_2_what_an_rtl_label_may_contain() {
        for first in [R, AL] {
            for inside in [R, AL, AN, EN, ES, CS, ET, ON, BN, NSM] {
                assert_eq!(
                    label(&[first, inside, first]),
                    Ok(()),
                    "{first:?} {inside:?}"
                );
            }
            for inside in [L, WS, B] {
                assert_eq!(
                    label(&[first, inside, first]),
                    broken(BidiCondition::RtlCharacters, inside),
                    "{first:?} {inside:?}"
                );
            }
        }
        // An L at the end of an RTL label breaks condition 2 before
        // condition 3 is looked at.
        assert_eq!(label(&[R, L]), broken(BidiCondition::RtlCharacters, L));
    }

    #[test]
    fn condition_3_how_an_rtl_label_may_end() {
        for end in [R, AL, EN, AN] {
            assert_eq!(label(&[R, end]), Ok(()), "{end:?}");
            // "followed by zero or more characters with Bidi property NSM".
            assert_eq!(label(&[R, end, NSM]), Ok(()), "{end:?}");
            assert_eq!(label(&[R, end, NSM, NSM]), Ok(()), "{end:?}");
        }
        for end in [ES, CS, ET, ON, BN] {
            assert_eq!(
                label(&[R, end]),
                broken(BidiCondition::RtlEnd, end),
                "{end:?}"
            );
            // The marks after it are passed over to find it.
            assert_eq!(
                label(&[AL, end, NSM, NSM]),
                broken(BidiCondition::RtlEnd, end),
                "{end:?}"
            );
        }
        // A single letter followed only by marks ends in that letter.
        assert_eq!(label(&[R, NSM]), Ok(()));
    }

    #[test]
    fn condition_3_the_words_of_section_4() {
        // Section 4.1: the Dhivehi word for "computer". "Every Dhivehi
        // word therefore ends with a combining mark." The code points are
        // the ones the RFC lists.
        let konpeetaru = "\u{786}\u{7AE}\u{782}\u{7B0}\u{795}\u{7A9}\u{793}\u{7A6}\u{783}\u{7AA}";
        assert_eq!(check([konpeetaru].into_iter()), Ok(()));
        // Section 4.2: the YIVO acronym, "written with the Hebrew letters
        // YOD YOD HIRIQ VAV VAV ALEF QAMATS".
        let yivo = "\u{5D9}\u{5D9}\u{5B4}\u{5D5}\u{5D5}\u{5D0}\u{5B8}";
        assert_eq!(check([yivo].into_iter()), Ok(()));
        // Both in one name, with an ASCII label.
        assert_eq!(check([konpeetaru, yivo, "example"].into_iter()), Ok(()));
    }

    #[test]
    fn condition_4_an_rtl_label_has_one_kind_of_number() {
        assert_eq!(label(&[R, EN, EN]), Ok(()));
        assert_eq!(label(&[R, AN, AN]), Ok(()));
        // The number of the second kind is the character reported.
        assert_eq!(label(&[R, EN, AN]), broken(BidiCondition::RtlNumbers, AN));
        assert_eq!(label(&[R, AN, EN]), broken(BidiCondition::RtlNumbers, EN));
        assert_eq!(
            label(&[AL, AN, R, AN, EN, R]),
            broken(BidiCondition::RtlNumbers, EN)
        );
        // An extended Arabic-Indic digit is an EN.
        assert_eq!(
            label(&[AL, AN, '\u{6F1}']),
            broken(BidiCondition::RtlNumbers, '\u{6F1}')
        );
        assert_eq!(label(&[AL, EN, '\u{6F1}']), Ok(()));
    }

    // Conditions 5 and 6: LTR labels.

    #[test]
    fn condition_5_what_an_ltr_label_may_contain() {
        for inside in [L, EN, ES, CS, ET, ON, BN, NSM] {
            assert_eq!(label(&[L, inside, L]), Ok(()), "{inside:?}");
        }
        for inside in [R, AL, AN, WS, B] {
            assert_eq!(
                label(&[L, inside, L]),
                broken(BidiCondition::LtrCharacters, inside),
                "{inside:?}"
            );
        }
        // A label that begins with L and has an AN: by condition 1 it is
        // an LTR label, and an LTR label may not have an AN.
        assert_eq!(name(&[&[L, AN]]), broken(BidiCondition::LtrCharacters, AN));
    }

    #[test]
    fn condition_6_how_an_ltr_label_may_end() {
        for end in [L, EN] {
            assert_eq!(label(&[L, end]), Ok(()), "{end:?}");
            assert_eq!(label(&[L, end, NSM]), Ok(()), "{end:?}");
            assert_eq!(label(&[L, end, NSM, NSM]), Ok(()), "{end:?}");
        }
        for end in [ES, CS, ET, ON, BN] {
            assert_eq!(
                label(&[L, end]),
                broken(BidiCondition::LtrEnd, end),
                "{end:?}"
            );
            assert_eq!(
                label(&[L, end, NSM]),
                broken(BidiCondition::LtrEnd, end),
                "{end:?}"
            );
        }
        assert_eq!(label(&[L, NSM]), Ok(()));
    }

    #[test]
    fn the_label_123_a_of_section_3_is_disallowed() {
        // Section 3: "the label "123-A" will have a different display order
        // in an RTL context than in an LTR context. (This particular
        // example is, however, disallowed anyway.)" Upper case stands for
        // a right-to-left character there.
        assert_eq!(
            name(&[&['1', '2', '3', '-', R]]),
            broken(BidiCondition::FirstCharacter, '1')
        );
    }

    #[test]
    fn a_digit_label_after_an_rtl_label() {
        // Section 2: the requirements hold "as long as a label that starts
        // with an ASCII digit does not come after a right-to-left label".
        // Such a label breaks condition 1.
        assert_eq!(
            name(&[&[R], &['1', 'a']]),
            Err(Idna2008Error::Bidi {
                label: 1,
                condition: BidiCondition::FirstCharacter,
                code_point: '1'
            })
        );
    }
}
