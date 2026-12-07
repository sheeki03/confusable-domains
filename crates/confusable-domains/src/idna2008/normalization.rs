// SPDX-License-Identifier: AGPL-3.0-only

//! Normalization Form C and the leading combining mark.

use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::props::{GeneralCategory, GeneralCategoryGroup};
use icu_properties::CodePointMapData;

use super::error::Idna2008Error;

/// RFC 5891 section 4.1: the string "MUST be in Unicode and in
/// Normalization Form C".
///
/// The label is only tested. It is never normalised: a label in another
/// form is an error, not something to repair.
pub(super) fn check_nfc(index: usize, label: &str) -> Result<(), Idna2008Error> {
    if ComposingNormalizerBorrowed::new_nfc().is_normalized(label) {
        Ok(())
    } else {
        Err(Idna2008Error::NotNfc { label: index })
    }
}

/// RFC 5891 section 4.2.3.2: "The Unicode string MUST NOT begin with a
/// combining mark or combining character".
///
/// A combining mark is a character of General_Category Mn, Mc or Me, which
/// is how the Unicode Standard defines the term the RFC refers to.
pub(super) fn check_leading_mark(index: usize, label: &[char]) -> Result<(), Idna2008Error> {
    let Some(&first) = label.first() else {
        return Ok(());
    };
    let general_category = CodePointMapData::<GeneralCategory>::new();
    if GeneralCategoryGroup::Mark.contains(general_category.get(first)) {
        return Err(Idna2008Error::LeadingCombiningMark {
            label: index,
            code_point: first,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leading_mark(label: &str) -> Result<(), Idna2008Error> {
        let characters: Vec<char> = label.chars().collect();
        check_leading_mark(2, &characters)
    }

    #[test]
    fn composed_text_is_in_nfc() {
        for label in [
            "",
            "abc",
            "b\u{FC}cher",
            // LATIN SMALL LETTER A WITH GRAVE, composed.
            "\u{E0}",
            // A base and a mark that have no composed form stay as they are.
            "q\u{301}",
            // A Hangul syllable.
            "\u{AC00}",
            // HEBREW LETTER YOD, HEBREW POINT HIRIQ. The composed form
            // U+FB1D is excluded from composition, so this is the NFC form.
            "\u{5D9}\u{5B4}",
        ] {
            assert_eq!(check_nfc(0, label), Ok(()), "{label:?}");
        }
    }

    #[test]
    fn text_that_normalisation_would_change_is_not_in_nfc() {
        let rejected = Err(Idna2008Error::NotNfc { label: 5 });
        for label in [
            // LATIN SMALL LETTER A, COMBINING GRAVE ACCENT: composes to U+00E0.
            "a\u{300}",
            "bu\u{308}cher",
            // Two conjoining jamo that compose to the syllable U+AC00.
            "\u{1100}\u{1161}",
            // ANGSTROM SIGN is a singleton: its NFC form is U+00C5.
            "\u{212B}",
            // The composed form that composition excludes.
            "\u{FB1D}",
            // Two marks out of canonical order: the dot below (class 220)
            // belongs before the grave accent (class 230).
            "q\u{300}\u{323}",
        ] {
            assert_eq!(check_nfc(5, label), rejected, "{label:?}");
        }
        // The same two marks in canonical order.
        assert_eq!(check_nfc(5, "q\u{323}\u{300}"), Ok(()));
    }

    #[test]
    fn a_label_may_not_begin_with_a_combining_mark() {
        // One mark of each of the three kinds: nonspacing (Mn), spacing
        // (Mc) and enclosing (Me).
        for mark in ['\u{301}', '\u{903}', '\u{20DD}'] {
            assert_eq!(
                leading_mark(&format!("{mark}a")),
                Err(Idna2008Error::LeadingCombiningMark {
                    label: 2,
                    code_point: mark
                }),
                "{mark:?}"
            );
            // The same mark is fine anywhere else.
            assert_eq!(leading_mark(&format!("a{mark}")), Ok(()), "{mark:?}");
            // Alone, it is the first character.
            assert!(leading_mark(&mark.to_string()).is_err(), "{mark:?}");
        }
    }

    #[test]
    fn other_characters_may_begin_a_label() {
        for label in [
            "a", "1", "-", "\u{FC}",  // A modifier letter (Lm) is not a mark.
            "\u{2B0}", // Neither is ZERO WIDTH JOINER (Cf).
            "\u{200D}", "",
        ] {
            assert_eq!(leading_mark(label), Ok(()), "{label:?}");
        }
    }
}
