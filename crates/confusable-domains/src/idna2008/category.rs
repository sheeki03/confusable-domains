// SPDX-License-Identifier: AGPL-3.0-only

//! The category check: no DISALLOWED and no UNASSIGNED character.

use crate::dataset::{Dataset, Idna2008Category};

use super::error::Idna2008Error;

/// RFC 5891 section 4.2.2: "The candidate Unicode string MUST NOT contain
/// characters that appear in the "DISALLOWED" and "UNASSIGNED" lists
/// specified in the Tables document".
///
/// The category of each character is the one `dataset` gives it, with one
/// exception that no dataset can change: an ASCII character that is not in
/// the LDH category of RFC 5892 section 2.5 is DISALLOWED. See [`is_ldh`].
/// A character that is CONTEXTJ or CONTEXTO passes here; whether its rule
/// is satisfied is the business of [`super::context`].
pub(super) fn check(dataset: &Dataset, index: usize, label: &[char]) -> Result<(), Idna2008Error> {
    for &character in label {
        if character.is_ascii() && !is_ldh(character) {
            return Err(Idna2008Error::Disallowed {
                label: index,
                code_point: character,
            });
        }
        match dataset.idna2008_category(u32::from(character)) {
            Idna2008Category::Disallowed => {
                return Err(Idna2008Error::Disallowed {
                    label: index,
                    code_point: character,
                });
            }
            Idna2008Category::Unassigned => {
                return Err(Idna2008Error::Unassigned {
                    label: index,
                    code_point: character,
                });
            }
            Idna2008Category::Pvalid | Idna2008Category::ContextJ | Idna2008Category::ContextO => {}
        }
    }
    Ok(())
}

/// Whether `character` is in the LDH category of RFC 5892 section 2.5:
/// U+002D, U+0030 to U+0039 and U+0061 to U+007A, which are the hyphen, the
/// digits and the lower-case letters.
///
/// These are the only ASCII characters a label can hold. The algorithm of
/// RFC 5892 gives every other ASCII character the value DISALLOWED, and it
/// does so for every Unicode version, because nothing about ASCII changes
/// between versions. A correct dataset therefore says the same, and the
/// embedded one does. The check is made here as well so that the ASCII form
/// of a valid name is letters, digits, hyphens and dots with any dataset
/// the parser accepts, a wrong one included.
fn is_ldh(character: char) -> bool {
    matches!(character, '-' | '0'..='9' | 'a'..='z')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(label: &str) -> Result<(), Idna2008Error> {
        let characters: Vec<char> = label.chars().collect();
        check(Dataset::embedded(), 1, &characters)
    }

    fn disallowed(code_point: char) -> Result<(), Idna2008Error> {
        Err(Idna2008Error::Disallowed {
            label: 1,
            code_point,
        })
    }

    fn unassigned(code_point: char) -> Result<(), Idna2008Error> {
        Err(Idna2008Error::Unassigned {
            label: 1,
            code_point,
        })
    }

    #[test]
    fn of_ascii_only_lower_case_letters_digits_and_the_hyphen_pass() {
        // RFC 5892 section 2.5: the LDH category is {002D, 0030..0039,
        // 0061..007A}. Every other ASCII character is DISALLOWED.
        for character in '\0'..='\u{7F}' {
            let expected = if matches!(character, '-' | '0'..='9' | 'a'..='z') {
                Ok(())
            } else {
                disallowed(character)
            };
            assert_eq!(checked(&character.to_string()), expected, "{character:?}");
        }
    }

    #[test]
    fn no_dataset_can_allow_another_ascii_character() {
        // A dataset in which every code point is PVALID, and one in which
        // every code point is CONTEXTO. Of ASCII, the 37 LDH characters
        // get the category the dataset gives them, and the other 91 are
        // DISALLOWED all the same.
        for category in ["PVALID", "CONTEXTO"] {
            let text = format!(
                "confusable-domains-data\nformat-version 1\ndataset-version 1\n\
                 unicode-version 17.0.0\n[confusables]\n[idna2008]\n\
                 0000..10FFFF;{category}\n"
            );
            let dataset = Dataset::from_unverified(text.as_bytes()).expect("the dataset parses");
            let mut passed = 0;
            let mut refused = 0;
            for character in '\0'..='\u{7F}' {
                let result = check(&dataset, 1, &[character]);
                if is_ldh(character) {
                    assert_eq!(result, Ok(()), "{category} {character:?}");
                    passed += 1;
                } else {
                    assert_eq!(result, disallowed(character), "{category} {character:?}");
                    refused += 1;
                }
            }
            assert_eq!((passed, refused), (37, 91));
            // Above ASCII the dataset decides.
            assert_eq!(check(&dataset, 1, &['\u{80}', 'A']), disallowed('A'));
            assert_eq!(check(&dataset, 1, &['\u{80}', '\u{C4}', '\u{378}']), Ok(()));
        }
    }

    #[test]
    fn a_dataset_can_still_refuse_an_ldh_character() {
        // The check in code only takes away. A dataset that has the letter
        // q as DISALLOWED, or as UNASSIGNED, is obeyed.
        for (category, expected) in [
            ("DISALLOWED", disallowed('q')),
            ("UNASSIGNED", unassigned('q')),
        ] {
            let text = format!(
                "confusable-domains-data\nformat-version 1\ndataset-version 1\n\
                 unicode-version 17.0.0\n[confusables]\n[idna2008]\n\
                 0000..0070;PVALID\n0071..0071;{category}\n0072..10FFFF;PVALID\n"
            );
            let dataset = Dataset::from_unverified(text.as_bytes()).expect("the dataset parses");
            assert_eq!(check(&dataset, 1, &['a', 'q']), expected);
            assert_eq!(check(&dataset, 1, &['a', 'r']), Ok(()));
        }
    }

    #[test]
    fn characters_that_rfc_5892_lists_as_exceptions() {
        // RFC 5892 section 2.6 gives some characters a value by name. Two
        // that it makes PVALID although case folding changes them: LATIN
        // SMALL LETTER SHARP S and GREEK SMALL LETTER FINAL SIGMA.
        assert_eq!(checked("\u{DF}"), Ok(()));
        assert_eq!(checked("\u{3C2}"), Ok(()));
        // And one that it makes DISALLOWED although it is a letter: ARABIC
        // TATWEEL.
        assert_eq!(checked("\u{640}"), disallowed('\u{640}'));
    }

    #[test]
    fn characters_that_need_a_rule_pass_this_check() {
        // CONTEXTJ and CONTEXTO: the two joiners, MIDDLE DOT, an
        // Arabic-Indic digit, KATAKANA MIDDLE DOT.
        for character in ['\u{200C}', '\u{200D}', '\u{B7}', '\u{660}', '\u{30FB}'] {
            assert_eq!(checked(&character.to_string()), Ok(()), "{character:?}");
        }
    }

    #[test]
    fn disallowed_characters_are_named() {
        // An upper-case letter, a symbol, a space, a full-width letter, a
        // conjoining jamo, a noncharacter, a private-use character.
        for character in [
            'A', '\u{C4}', '\u{2764}', ' ', '\u{FF41}', '\u{1100}', '\u{FFFE}', '\u{E000}',
        ] {
            assert_eq!(
                checked(&format!("a{character}b")),
                disallowed(character),
                "{character:?}"
            );
        }
    }

    #[test]
    fn unassigned_code_points_are_named() {
        // U+0378 has never been assigned. U+0558 is assigned in Unicode
        // 18.0 and not in 17.0, the version of the dataset.
        for character in ['\u{378}', '\u{558}', '\u{E0080}'] {
            assert_eq!(
                checked(&format!("a{character}b")),
                unassigned(character),
                "{character:?}"
            );
        }
        // U+088F is new in Unicode 17.0, so it has a category of its own.
        assert_ne!(checked("\u{88F}"), unassigned('\u{88F}'));
    }

    #[test]
    fn the_first_bad_character_is_the_one_reported() {
        assert_eq!(checked("ab\u{378}A"), unassigned('\u{378}'));
        assert_eq!(checked("abA\u{378}"), disallowed('A'));
    }

    #[test]
    fn the_categories_come_from_the_dataset_passed_in() {
        // A dataset in which the letters a to m are DISALLOWED and
        // everything above ASCII is PVALID.
        let dataset = Dataset::from_unverified(
            b"confusable-domains-data\n\
              format-version 1\n\
              dataset-version 1\n\
              unicode-version 17.0.0\n\
              [confusables]\n\
              [idna2008]\n\
              0000..006D;DISALLOWED\n\
              006E..007A;PVALID\n\
              007B..007F;DISALLOWED\n\
              0080..10FFFF;PVALID\n",
        )
        .expect("the dataset parses");
        let with = |label: &str| {
            let characters: Vec<char> = label.chars().collect();
            check(&dataset, 0, &characters)
        };
        assert_eq!(with("nop"), Ok(()));
        assert_eq!(
            with("nap"),
            Err(Idna2008Error::Disallowed {
                label: 0,
                code_point: 'a'
            })
        );
        // Unassigned in Unicode, PVALID in this dataset.
        assert_eq!(with("n\u{378}"), Ok(()));
        assert_eq!(checked("n\u{378}"), unassigned('\u{378}'));
    }
}
