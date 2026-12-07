// SPDX-License-Identifier: AGPL-3.0-only

//! The error of strict IDNA2008 validation: one variant for each rule.

use std::fmt;

use super::{MAX_LABEL_LEN, MAX_NAME_LEN};

/// Why a name is not valid under strict IDNA2008.
///
/// Each variant is one rule. A name can break several rules at once; the
/// error is the first one found, in the order the
/// [module documentation](super#the-order-of-the-checks) gives.
///
/// Where a variant has a `label` field, it is the index of the label the
/// rule failed on, counted from zero at the left of the name: for
/// `www.example.com`, `www` is label 0. Where it has a `code_point` field,
/// that is the character the rule failed on. For a label that starts with
/// `xn--`, the character is one of the label it decodes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Idna2008Error {
    /// The input is not well-formed UTF-8. Only
    /// [`validate_bytes`](super::validate_bytes) gives this.
    IllFormedUtf8 {
        /// The length in bytes of the longest well-formed prefix: the index
        /// of the first byte that is not part of well-formed UTF-8.
        valid_up_to: usize,
    },
    /// The name is the empty string.
    EmptyName,
    /// A label is empty: the name begins with a dot or has two dots in a
    /// row.
    EmptyLabel {
        /// The index of the empty label.
        label: usize,
    },
    /// The name ends with a dot, which is how the root label is written.
    /// Only the name without that dot can be valid.
    RootLabel,
    /// A label that starts with `xn--`, in either case, is not followed by
    /// valid Punycode, so it does not decode to anything.
    InvalidPunycode {
        /// The index of the label.
        label: usize,
    },
    /// A label that starts with `xn--`, in either case, decodes to a string
    /// with no character outside ASCII, or to the empty string. Only a
    /// label with a non-ASCII character has an `xn--` form (RFC 5890
    /// section 2.3.2.1).
    ALabelAsciiOnly {
        /// The index of the label.
        label: usize,
    },
    /// A label is not in Normalization Form C (RFC 5891 section 4.1).
    NotNfc {
        /// The index of the label.
        label: usize,
    },
    /// A label has a character whose category is DISALLOWED (RFC 5891
    /// section 4.2.2). Upper-case letters are DISALLOWED, in ASCII labels
    /// too: nothing is mapped to lower case. An ASCII character other than
    /// a lower-case letter, a digit or the hyphen is DISALLOWED whatever
    /// the dataset says of it.
    Disallowed {
        /// The index of the label.
        label: usize,
        /// The character. No character before it in the label is
        /// DISALLOWED or UNASSIGNED.
        code_point: char,
    },
    /// A label has a character whose category is UNASSIGNED: a code point
    /// with no character in the Unicode version of the dataset (RFC 5891
    /// section 4.2.2).
    Unassigned {
        /// The index of the label.
        label: usize,
        /// The character. No character before it in the label is
        /// DISALLOWED or UNASSIGNED.
        code_point: char,
    },
    /// A label has hyphens in both its third and its fourth position (RFC
    /// 5891 section 4.2.3.1). Only a valid A-label, which starts with
    /// `xn--`, may have them; what an A-label decodes to may not.
    HyphensInThirdAndFourth {
        /// The index of the label.
        label: usize,
    },
    /// A label begins with a hyphen (RFC 5891 section 4.2.3.1).
    LeadingHyphen {
        /// The index of the label.
        label: usize,
    },
    /// A label ends with a hyphen (RFC 5891 section 4.2.3.1).
    TrailingHyphen {
        /// The index of the label.
        label: usize,
    },
    /// A label begins with a combining mark, a character of
    /// General_Category Mn, Mc or Me (RFC 5891 section 4.2.3.2).
    LeadingCombiningMark {
        /// The index of the label.
        label: usize,
        /// The mark.
        code_point: char,
    },
    /// A character whose category is CONTEXTJ or CONTEXTO has no rule in
    /// RFC 5892 appendix A (RFC 5891 section 4.2.3.3). The dataset compiled
    /// into the crate has no such character; a dataset from a later Unicode
    /// version might.
    NoContextRule {
        /// The index of the label.
        label: usize,
        /// The character without a rule.
        code_point: char,
    },
    /// U+200C ZERO WIDTH NON-JOINER is not where RFC 5892 appendix A.1
    /// allows it: after a virama, or between two characters that join
    /// across it.
    ZeroWidthNonJoiner {
        /// The index of the label.
        label: usize,
    },
    /// U+200D ZERO WIDTH JOINER is not where RFC 5892 appendix A.2 allows
    /// it: after a virama.
    ZeroWidthJoiner {
        /// The index of the label.
        label: usize,
    },
    /// U+00B7 MIDDLE DOT is not where RFC 5892 appendix A.3 allows it:
    /// between two `l`.
    MiddleDot {
        /// The index of the label.
        label: usize,
    },
    /// U+0375 GREEK LOWER NUMERAL SIGN (KERAIA) is not where RFC 5892
    /// appendix A.4 allows it: before a Greek character.
    GreekKeraia {
        /// The index of the label.
        label: usize,
    },
    /// U+05F3 HEBREW PUNCTUATION GERESH is not where RFC 5892 appendix A.5
    /// allows it: after a Hebrew character.
    HebrewGeresh {
        /// The index of the label.
        label: usize,
    },
    /// U+05F4 HEBREW PUNCTUATION GERSHAYIM is not where RFC 5892 appendix
    /// A.6 allows it: after a Hebrew character.
    HebrewGershayim {
        /// The index of the label.
        label: usize,
    },
    /// U+30FB KATAKANA MIDDLE DOT is in a label with no Hiragana, Katakana
    /// or Han character, which RFC 5892 appendix A.7 requires.
    KatakanaMiddleDot {
        /// The index of the label.
        label: usize,
    },
    /// An Arabic-Indic digit, U+0660 to U+0669, is in a label that also has
    /// an Extended Arabic-Indic digit, which RFC 5892 appendix A.8 forbids.
    ArabicIndicDigit {
        /// The index of the label.
        label: usize,
        /// The Arabic-Indic digit.
        code_point: char,
    },
    /// An Extended Arabic-Indic digit, U+06F0 to U+06F9, is in a label that
    /// also has an Arabic-Indic digit, which RFC 5892 appendix A.9 forbids.
    ExtendedArabicIndicDigit {
        /// The index of the label.
        label: usize,
        /// The Extended Arabic-Indic digit.
        code_point: char,
    },
    /// A label is longer than [`MAX_LABEL_LEN`] bytes in its ASCII form
    /// (RFC 5891 section 4.4).
    LabelTooLong {
        /// The index of the label.
        label: usize,
    },
    /// A label that starts with `xn--`, in either case, is not the A-label
    /// of what it decodes to: converting that back gives another string
    /// (RFC 5891 section 4.2.1). This is the error for an A-label with an
    /// upper-case letter in its prefix or among its Punycode digits.
    ALabelNotCanonical {
        /// The index of the label.
        label: usize,
    },
    /// The name has a character of Bidi_Class R, AL or AN, which puts every
    /// label under the Bidi rule of RFC 5893 section 2, and a label breaks
    /// the rule. The label may be one with no such character of its own.
    Bidi {
        /// The index of the first label that breaks the rule.
        label: usize,
        /// The first of the six conditions that the label breaks.
        condition: BidiCondition,
        /// The character that breaks it; [`BidiCondition`] says which
        /// character that is for each condition.
        code_point: char,
    },
    /// The name is longer than [`MAX_NAME_LEN`] bytes in its ASCII form.
    ///
    /// A name with more than that many characters, not counting one dot at
    /// the end, gets this error before anything else about it is looked
    /// at, even if it breaks other rules as well.
    NameTooLong,
}

/// One of the six conditions of the Bidi rule (RFC 5893 section 2).
///
/// The rule applies to every label of a name in which some label has a
/// character of Bidi_Class R, AL or AN. Condition 1 sorts the labels: a
/// label that begins with R or AL is an RTL label, one that begins with L
/// is an LTR label. Conditions 2 to 4 are then for RTL labels and
/// conditions 5 and 6 for LTR labels. They are tested in the order of
/// their numbers.
///
/// Each variant quotes its condition and says which character
/// [`Idna2008Error::Bidi`] reports for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BidiCondition {
    /// Condition 1: "The first character must be a character with Bidi
    /// property L, R, or AL."
    ///
    /// Reported: the first character of the label.
    FirstCharacter,
    /// Condition 2: "In an RTL label, only characters with the Bidi
    /// properties R, AL, AN, EN, ES, CS, ET, ON, BN, or NSM are allowed."
    ///
    /// Reported: the first character of another class.
    RtlCharacters,
    /// Condition 3: "In an RTL label, the end of the label must be a
    /// character with Bidi property R, AL, EN, or AN, followed by zero or
    /// more characters with Bidi property NSM."
    ///
    /// Reported: the last character of the label that is not an NSM.
    RtlEnd,
    /// Condition 4: "In an RTL label, if an EN is present, no AN may be
    /// present, and vice versa."
    ///
    /// Reported: the first number of the kind that comes second in the
    /// label, an AN after an EN or an EN after an AN.
    RtlNumbers,
    /// Condition 5: "In an LTR label, only characters with the Bidi
    /// properties L, EN, ES, CS, ET, ON, BN, or NSM are allowed."
    ///
    /// Reported: the first character of another class.
    LtrCharacters,
    /// Condition 6: "In an LTR label, the end of the label must be a
    /// character with Bidi property L or EN, followed by zero or more
    /// characters with Bidi property NSM."
    ///
    /// Reported: the last character of the label that is not an NSM.
    LtrEnd,
}

impl BidiCondition {
    /// The number RFC 5893 gives the condition, from 1 to 6.
    pub fn number(self) -> u8 {
        match self {
            BidiCondition::FirstCharacter => 1,
            BidiCondition::RtlCharacters => 2,
            BidiCondition::RtlEnd => 3,
            BidiCondition::RtlNumbers => 4,
            BidiCondition::LtrCharacters => 5,
            BidiCondition::LtrEnd => 6,
        }
    }
}

/// A character as `U+XXXX`.
struct CodePoint(char);

impl fmt::Display for CodePoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "U+{:04X}", u32::from(self.0))
    }
}

impl fmt::Display for Idna2008Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use Idna2008Error::*;
        // A rule that names its character in the message.
        let context = |f: &mut fmt::Formatter<'_>, label: usize, character: &str| {
            write!(
                f,
                "the label at index {label} has {character} where its contextual rule does not allow it"
            )
        };
        match *self {
            IllFormedUtf8 { valid_up_to } => write!(
                f,
                "the name is not well-formed UTF-8 after the first {valid_up_to} bytes"
            ),
            EmptyName => f.write_str("the name is empty"),
            EmptyLabel { label } => write!(f, "the label at index {label} is empty"),
            RootLabel => f.write_str("the name ends with a dot"),
            InvalidPunycode { label } => write!(
                f,
                "the label at index {label} starts with xn-- and is not valid Punycode"
            ),
            ALabelAsciiOnly { label } => write!(
                f,
                "the label at index {label} starts with xn-- and decodes to nothing outside ASCII"
            ),
            NotNfc { label } => write!(
                f,
                "the label at index {label} is not in Normalization Form C"
            ),
            Disallowed { label, code_point } => write!(
                f,
                "the label at index {label} has {}, which is DISALLOWED",
                CodePoint(code_point)
            ),
            Unassigned { label, code_point } => write!(
                f,
                "the label at index {label} has {}, which is UNASSIGNED",
                CodePoint(code_point)
            ),
            LeadingHyphen { label } => {
                write!(f, "the label at index {label} begins with a hyphen")
            }
            TrailingHyphen { label } => {
                write!(f, "the label at index {label} ends with a hyphen")
            }
            HyphensInThirdAndFourth { label } => write!(
                f,
                "the label at index {label} has hyphens in its third and fourth positions"
            ),
            LeadingCombiningMark { label, code_point } => write!(
                f,
                "the label at index {label} begins with the combining mark {}",
                CodePoint(code_point)
            ),
            NoContextRule { label, code_point } => write!(
                f,
                "the label at index {label} has {}, which needs a contextual rule and has none",
                CodePoint(code_point)
            ),
            ZeroWidthNonJoiner { label } => context(f, label, "U+200C ZERO WIDTH NON-JOINER"),
            ZeroWidthJoiner { label } => context(f, label, "U+200D ZERO WIDTH JOINER"),
            MiddleDot { label } => context(f, label, "U+00B7 MIDDLE DOT"),
            GreekKeraia { label } => context(f, label, "U+0375 GREEK LOWER NUMERAL SIGN"),
            HebrewGeresh { label } => context(f, label, "U+05F3 HEBREW PUNCTUATION GERESH"),
            HebrewGershayim { label } => {
                context(f, label, "U+05F4 HEBREW PUNCTUATION GERSHAYIM")
            }
            KatakanaMiddleDot { label } => context(f, label, "U+30FB KATAKANA MIDDLE DOT"),
            ArabicIndicDigit { label, code_point } => write!(
                f,
                "the label at index {label} has the Arabic-Indic digit {} and an Extended Arabic-Indic digit",
                CodePoint(code_point)
            ),
            ExtendedArabicIndicDigit { label, code_point } => write!(
                f,
                "the label at index {label} has the Extended Arabic-Indic digit {} and an Arabic-Indic digit",
                CodePoint(code_point)
            ),
            LabelTooLong { label } => write!(
                f,
                "the label at index {label} is longer than {MAX_LABEL_LEN} bytes in its ASCII form"
            ),
            ALabelNotCanonical { label } => write!(
                f,
                "the label at index {label} starts with xn-- and is not the A-label of what it decodes to"
            ),
            Bidi {
                label,
                condition,
                code_point,
            } => write!(
                f,
                "the label at index {label} breaks condition {} of the Bidi rule at {}",
                condition.number(),
                CodePoint(code_point)
            ),
            NameTooLong => write!(
                f,
                "the name is longer than {MAX_NAME_LEN} bytes in its ASCII form"
            ),
        }
    }
}

impl std::error::Error for Idna2008Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variant_has_a_message() {
        use Idna2008Error::*;
        let cases: [(Idna2008Error, &str); 28] = [
            (
                IllFormedUtf8 { valid_up_to: 3 },
                "the name is not well-formed UTF-8 after the first 3 bytes",
            ),
            (EmptyName, "the name is empty"),
            (EmptyLabel { label: 1 }, "the label at index 1 is empty"),
            (RootLabel, "the name ends with a dot"),
            (
                InvalidPunycode { label: 0 },
                "the label at index 0 starts with xn-- and is not valid Punycode",
            ),
            (
                ALabelAsciiOnly { label: 2 },
                "the label at index 2 starts with xn-- and decodes to nothing outside ASCII",
            ),
            (
                NotNfc { label: 0 },
                "the label at index 0 is not in Normalization Form C",
            ),
            (
                Disallowed {
                    label: 0,
                    code_point: 'A',
                },
                "the label at index 0 has U+0041, which is DISALLOWED",
            ),
            (
                Unassigned {
                    label: 3,
                    code_point: '\u{E0080}',
                },
                "the label at index 3 has U+E0080, which is UNASSIGNED",
            ),
            (
                LeadingHyphen { label: 0 },
                "the label at index 0 begins with a hyphen",
            ),
            (
                TrailingHyphen { label: 0 },
                "the label at index 0 ends with a hyphen",
            ),
            (
                HyphensInThirdAndFourth { label: 0 },
                "the label at index 0 has hyphens in its third and fourth positions",
            ),
            (
                LeadingCombiningMark {
                    label: 0,
                    code_point: '\u{301}',
                },
                "the label at index 0 begins with the combining mark U+0301",
            ),
            (
                NoContextRule {
                    label: 0,
                    code_point: 'a',
                },
                "the label at index 0 has U+0061, which needs a contextual rule and has none",
            ),
            (
                ZeroWidthNonJoiner { label: 0 },
                "the label at index 0 has U+200C ZERO WIDTH NON-JOINER where its contextual rule does not allow it",
            ),
            (
                ZeroWidthJoiner { label: 0 },
                "the label at index 0 has U+200D ZERO WIDTH JOINER where its contextual rule does not allow it",
            ),
            (
                MiddleDot { label: 0 },
                "the label at index 0 has U+00B7 MIDDLE DOT where its contextual rule does not allow it",
            ),
            (
                GreekKeraia { label: 0 },
                "the label at index 0 has U+0375 GREEK LOWER NUMERAL SIGN where its contextual rule does not allow it",
            ),
            (
                HebrewGeresh { label: 0 },
                "the label at index 0 has U+05F3 HEBREW PUNCTUATION GERESH where its contextual rule does not allow it",
            ),
            (
                HebrewGershayim { label: 0 },
                "the label at index 0 has U+05F4 HEBREW PUNCTUATION GERSHAYIM where its contextual rule does not allow it",
            ),
            (
                KatakanaMiddleDot { label: 0 },
                "the label at index 0 has U+30FB KATAKANA MIDDLE DOT where its contextual rule does not allow it",
            ),
            (
                ArabicIndicDigit {
                    label: 0,
                    code_point: '\u{660}',
                },
                "the label at index 0 has the Arabic-Indic digit U+0660 and an Extended Arabic-Indic digit",
            ),
            (
                ExtendedArabicIndicDigit {
                    label: 0,
                    code_point: '\u{6F0}',
                },
                "the label at index 0 has the Extended Arabic-Indic digit U+06F0 and an Arabic-Indic digit",
            ),
            (
                LabelTooLong { label: 1 },
                "the label at index 1 is longer than 63 bytes in its ASCII form",
            ),
            (
                ALabelNotCanonical { label: 0 },
                "the label at index 0 starts with xn-- and is not the A-label of what it decodes to",
            ),
            (
                Bidi {
                    label: 1,
                    condition: BidiCondition::FirstCharacter,
                    code_point: '1',
                },
                "the label at index 1 breaks condition 1 of the Bidi rule at U+0031",
            ),
            (
                Bidi {
                    label: 0,
                    condition: BidiCondition::LtrEnd,
                    code_point: '\u{5D0}',
                },
                "the label at index 0 breaks condition 6 of the Bidi rule at U+05D0",
            ),
            (
                NameTooLong,
                "the name is longer than 253 bytes in its ASCII form",
            ),
        ];
        for (error, message) in cases {
            assert_eq!(error.to_string(), message);
            let as_error: &dyn std::error::Error = &error;
            assert!(as_error.source().is_none());
        }
    }

    #[test]
    fn the_conditions_are_numbered_as_in_the_rfc() {
        use BidiCondition::*;
        let numbers: Vec<u8> = [
            FirstCharacter,
            RtlCharacters,
            RtlEnd,
            RtlNumbers,
            LtrCharacters,
            LtrEnd,
        ]
        .into_iter()
        .map(BidiCondition::number)
        .collect();
        assert_eq!(numbers, [1, 2, 3, 4, 5, 6]);
    }
}
