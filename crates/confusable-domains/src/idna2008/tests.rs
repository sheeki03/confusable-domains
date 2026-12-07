// SPDX-License-Identifier: AGPL-3.0-only

//! Tests of the validation as a whole: what a valid name looks like in its
//! two forms, each rule as it shows through the public functions, and the
//! order in which the rules are applied.
//!
//! The tests of each rule on its own, with the examples from the RFC text,
//! are in the file that implements the rule.

use std::collections::BTreeMap;

use super::*;
use crate::punycode;

/// The A-label of `unicode`, valid or not.
fn a_label(unicode: &str) -> String {
    format!(
        "xn--{}",
        punycode::encode(unicode).expect("the label encodes")
    )
}

fn valid(ascii: &str, unicode: &str) -> Result<ValidName, Idna2008Error> {
    Ok(ValidName {
        ascii: ascii.to_string(),
        unicode: unicode.to_string(),
    })
}

/// A label of `count` times U+00FC. Its A-label is `xn--`, three digits for
/// the first letter and one for each of the others.
fn u_umlauts(count: usize) -> String {
    "\u{FC}".repeat(count)
}

// Valid names and their two forms.

#[test]
fn an_ascii_name_is_both_of_its_forms() {
    for name in [
        "example.com",
        "a",
        "a-b.c1",
        "123.456",
        "a--b.c",
        "0",
        "x.y.z",
    ] {
        assert_eq!(validate(name), valid(name, name), "{name:?}");
    }
}

#[test]
fn a_name_with_a_u_label_gets_its_a_label() {
    assert_eq!(
        validate("b\u{FC}cher.example"),
        valid("xn--bcher-kva.example", "b\u{FC}cher.example")
    );
    // RFC 5892 section 2.6 makes U+00DF and U+03C2 PVALID, so they are
    // kept, not folded to "ss" and to U+03C3.
    assert_eq!(
        validate("fa\u{DF}.de"),
        valid("xn--fa-hia.de", "fa\u{DF}.de")
    );
    assert_eq!(
        validate("\u{3B2}\u{3CC}\u{3BB}\u{3BF}\u{3C2}"),
        valid("xn--nxasmm1c", "\u{3B2}\u{3CC}\u{3BB}\u{3BF}\u{3C2}")
    );
}

#[test]
fn a_name_with_an_a_label_gets_its_u_label() {
    assert_eq!(
        validate("xn--bcher-kva.example"),
        valid("xn--bcher-kva.example", "b\u{FC}cher.example")
    );
    // RFC 3492 section 7.1, sample (O).
    assert_eq!(
        validate("xn--2-u9tlzr9756bt3uc0v"),
        valid(
            "xn--2-u9tlzr9756bt3uc0v",
            "\u{3072}\u{3068}\u{3064}\u{5C4B}\u{6839}\u{306E}\u{4E0B}2"
        )
    );
}

#[test]
fn the_labels_of_a_name_may_be_in_different_forms() {
    assert_eq!(
        validate("xn--bcher-kva.b\u{FC}cher.example"),
        valid(
            "xn--bcher-kva.xn--bcher-kva.example",
            "b\u{FC}cher.b\u{FC}cher.example"
        )
    );
}

/// Valid names in their Unicode form, one for each kind of rule that has
/// to hold for them.
const VALID_NAMES: [&str; 14] = [
    "example.com",
    "b\u{FC}cher.example",
    // The Catalan ela geminada: MIDDLE DOT between two l.
    "col\u{B7}legi.cat",
    // Greek with a final sigma, and a keraia before a Greek letter.
    "\u{3B2}\u{3CC}\u{3BB}\u{3BF}\u{3C2}.\u{375}\u{3B1}",
    // Hebrew with a geresh and with gershayim.
    "\u{5D0}\u{5F3}.\u{5D0}\u{5F4}\u{5D1}",
    // Kana and Han with the KATAKANA MIDDLE DOT.
    "\u{30A2}\u{30FB}\u{30A4}.\u{4E2D}\u{30FB}",
    // Devanagari with a joiner and with a non-joiner after a virama.
    "\u{915}\u{94D}\u{200D}\u{937}.\u{915}\u{94D}\u{200C}\u{937}",
    // Persian with a non-joiner between two joining letters.
    "\u{645}\u{6CC}\u{200C}\u{62E}\u{648}\u{627}\u{647}\u{645}",
    // Arabic with Arabic-Indic digits, and with the extended ones.
    "\u{627}\u{661}\u{662}.\u{627}\u{6F1}\u{6F2}",
    // RFC 5893 section 4.1: the Dhivehi word for "computer".
    "\u{786}\u{7AE}\u{782}\u{7B0}\u{795}\u{7A9}\u{793}\u{7A6}\u{783}\u{7AA}",
    // RFC 5893 section 4.2: the YIVO acronym.
    "\u{5D9}\u{5D9}\u{5B4}\u{5D5}\u{5D5}\u{5D0}\u{5B8}",
    // RFC 5893 section 4.3: ALEF 5.
    "\u{5D0}5.example",
    // A right-to-left label between left-to-right ones.
    "www.\u{5D0}\u{5D1}.example",
    // A base letter and a mark with no composed form.
    "q\u{301}.example",
];

#[test]
fn names_from_several_scripts_are_valid() {
    for name in VALID_NAMES {
        let validated = validate(name).unwrap_or_else(|error| panic!("{name:?}: {error}"));
        assert_eq!(validated.unicode(), name, "{name:?}");
    }
}

#[test]
fn either_form_of_a_valid_name_validates_to_the_same_name() {
    // RFC 5890 section 2.3.2.1: an A-label "must be capable of being
    // produced by conversion from a U-label", and the U-label from the
    // A-label.
    for name in VALID_NAMES {
        let validated = validate(name).expect("the name is valid");
        assert_eq!(
            validate(validated.ascii()).as_ref(),
            Ok(&validated),
            "{name:?}"
        );
        assert_eq!(
            validate(validated.unicode()).as_ref(),
            Ok(&validated),
            "{name:?}"
        );
    }
}

#[test]
fn the_ascii_form_is_lower_case_letters_digits_hyphens_and_dots() {
    for name in VALID_NAMES {
        let validated = validate(name).expect("the name is valid");
        let ascii = validated.ascii();
        assert!(
            ascii
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.')),
            "{ascii:?}"
        );
        assert!(ascii.len() <= MAX_NAME_LEN);
        assert_eq!(
            ascii.split('.').count(),
            validated.unicode().split('.').count()
        );
        for label in ascii.split('.') {
            assert!((1..=MAX_LABEL_LEN).contains(&label.len()), "{label:?}");
        }
    }
}

// The name: empty, empty labels, the root label, the separator.

#[test]
fn the_empty_name_is_rejected() {
    assert_eq!(validate(""), Err(Idna2008Error::EmptyName));
}

#[test]
fn an_empty_label_is_rejected() {
    for (name, label) in [
        (".", 0),
        ("..", 0),
        (".a", 0),
        (".a.", 0),
        ("a..b", 1),
        ("a..", 1),
        ("a.b..c", 2),
        ("a...", 1),
    ] {
        assert_eq!(
            validate(name),
            Err(Idna2008Error::EmptyLabel { label }),
            "{name:?}"
        );
    }
}

#[test]
fn a_dot_at_the_end_is_rejected() {
    for name in ["a.", "a.b.", "example.com.", "b\u{FC}cher.example."] {
        assert_eq!(validate(name), Err(Idna2008Error::RootLabel), "{name:?}");
    }
    // The same names without the dot are valid.
    for name in ["a", "a.b", "example.com", "b\u{FC}cher.example"] {
        assert!(validate(name).is_ok(), "{name:?}");
    }
}

#[test]
fn only_the_full_stop_separates_labels() {
    // IDEOGRAPHIC FULL STOP, FULLWIDTH FULL STOP and HALFWIDTH IDEOGRAPHIC
    // FULL STOP are mapped to a dot by UTS #46. Nothing is mapped here:
    // each is a DISALLOWED character inside one label.
    for dot in ['\u{3002}', '\u{FF0E}', '\u{FF61}'] {
        assert_eq!(
            validate(&format!("a{dot}b")),
            Err(Idna2008Error::Disallowed {
                label: 0,
                code_point: dot
            }),
            "{dot:?}"
        );
    }
}

// ASCII labels.

#[test]
fn upper_case_ascii_is_rejected() {
    assert_eq!(
        validate("Example.com"),
        Err(Idna2008Error::Disallowed {
            label: 0,
            code_point: 'E'
        })
    );
    assert_eq!(
        validate("example.COM"),
        Err(Idna2008Error::Disallowed {
            label: 1,
            code_point: 'C'
        })
    );
}

#[test]
fn an_ascii_label_holds_letters_digits_and_hyphens_only() {
    for (name, code_point) in [
        ("_tcp.example", '_'),
        ("a b", ' '),
        ("a_b", '_'),
        ("a@b", '@'),
        ("a/b", '/'),
        ("a:b", ':'),
        ("caf\u{7F}", '\u{7F}'),
        ("\0", '\0'),
    ] {
        assert_eq!(
            validate(name),
            Err(Idna2008Error::Disallowed {
                label: 0,
                code_point
            }),
            "{name:?}"
        );
    }
}

#[test]
fn the_hyphen_restrictions_apply_to_ascii_labels() {
    assert_eq!(
        validate("-a.example"),
        Err(Idna2008Error::LeadingHyphen { label: 0 })
    );
    assert_eq!(
        validate("example.a-"),
        Err(Idna2008Error::TrailingHyphen { label: 1 })
    );
    assert_eq!(
        validate("-"),
        Err(Idna2008Error::LeadingHyphen { label: 0 })
    );
    // RFC 5890 section 2.3.1: a label with "--" in the third and fourth
    // positions is reserved, and of the reserved labels only those that
    // begin with "xn--" can be valid.
    for name in ["ab--c", "ab--", "12--34.example", "xm--a"] {
        assert_eq!(
            validate(name),
            Err(Idna2008Error::HyphensInThirdAndFourth { label: 0 }),
            "{name:?}"
        );
    }
}

// Labels with non-ASCII characters.

#[test]
fn the_rules_of_a_u_label_show_through() {
    use Idna2008Error::*;
    for (name, error) in [
        // Section 4.1.
        ("a\u{300}", NotNfc { label: 0 }),
        ("example.bu\u{308}cher", NotNfc { label: 1 }),
        // Section 4.2.2.
        (
            "\u{FC}\u{2764}",
            Disallowed {
                label: 0,
                code_point: '\u{2764}',
            },
        ),
        (
            "\u{FC}\u{378}",
            Unassigned {
                label: 0,
                code_point: '\u{378}',
            },
        ),
        // Section 4.2.3.1.
        ("ab--\u{FC}", HyphensInThirdAndFourth { label: 0 }),
        ("xn--\u{FC}", HyphensInThirdAndFourth { label: 0 }),
        ("-\u{FC}", LeadingHyphen { label: 0 }),
        ("\u{FC}-", TrailingHyphen { label: 0 }),
        // Section 4.2.3.2: DEVANAGARI SIGN VISARGA before a letter.
        (
            "\u{903}\u{915}",
            LeadingCombiningMark {
                label: 0,
                code_point: '\u{903}',
            },
        ),
        (
            "a.\u{301}q",
            LeadingCombiningMark {
                label: 1,
                code_point: '\u{301}',
            },
        ),
        // Section 4.2.3.3.
        ("a\u{B7}b", MiddleDot { label: 0 }),
        ("a.a\u{200D}b", ZeroWidthJoiner { label: 1 }),
        ("a\u{200C}b", ZeroWidthNonJoiner { label: 0 }),
        ("\u{375}a", GreekKeraia { label: 0 }),
        ("a\u{5F3}", HebrewGeresh { label: 0 }),
        ("a\u{5F4}", HebrewGershayim { label: 0 }),
        ("a\u{30FB}", KatakanaMiddleDot { label: 0 }),
        (
            "\u{627}\u{661}\u{6F1}",
            ArabicIndicDigit {
                label: 0,
                code_point: '\u{661}',
            },
        ),
        (
            "\u{627}\u{6F1}\u{661}",
            ExtendedArabicIndicDigit {
                label: 0,
                code_point: '\u{6F1}',
            },
        ),
    ] {
        assert_eq!(validate(name), Err(error), "{name:?}");
    }
}

// Labels that begin with xn--.

#[test]
fn an_a_label_must_be_lower_case() {
    // RFC 5891 section 4.2.1: "the registry MUST ensure that the A-label
    // form is in lowercase".
    for name in [
        "XN--bcher-kva",
        "Xn--bcher-kva",
        "xn--bcher-KVA",
        "xn--bcher-kvA",
    ] {
        assert_eq!(
            validate(name),
            Err(Idna2008Error::ALabelNotCanonical { label: 0 }),
            "{name:?}"
        );
    }
    // Upper case before the last hyphen is part of what the label decodes
    // to, and is DISALLOWED there.
    assert_eq!(
        validate("xn--Bcher-kva"),
        Err(Idna2008Error::Disallowed {
            label: 0,
            code_point: 'B'
        })
    );
    assert_eq!(
        validate("XN--BCHER-KVA"),
        Err(Idna2008Error::Disallowed {
            label: 0,
            code_point: 'B'
        })
    );
}

#[test]
fn an_a_label_must_decode() {
    for name in [
        "xn--bcher-kv",
        "xn--bcher-kv!",
        "xn---",
        "a.xn--99999999999",
    ] {
        let label = name.split('.').count() - 1;
        assert_eq!(
            validate(name),
            Err(Idna2008Error::InvalidPunycode { label }),
            "{name:?}"
        );
    }
}

#[test]
fn an_a_label_must_stand_for_a_non_ascii_label() {
    // RFC 5890 section 2.3.1 calls these "Fake A-labels".
    for name in ["xn--", "xn--abc-", "xn--a-b-", "example.xn--"] {
        let label = name.split('.').count() - 1;
        assert_eq!(
            validate(name),
            Err(Idna2008Error::ALabelAsciiOnly { label }),
            "{name:?}"
        );
    }
}

#[test]
fn what_an_a_label_decodes_to_must_be_a_u_label() {
    use Idna2008Error::*;
    // Each label here is the true Punycode encoding, with the prefix, of a
    // string that is not a U-label. The error is the one that string gets.
    for (unicode, error) in [
        ("a\u{300}", NotNfc { label: 0 }),
        (
            "\u{FC}\u{2764}",
            Disallowed {
                label: 0,
                code_point: '\u{2764}',
            },
        ),
        (
            "B\u{FC}cher",
            Disallowed {
                label: 0,
                code_point: 'B',
            },
        ),
        (
            "\u{FC}\u{378}",
            Unassigned {
                label: 0,
                code_point: '\u{378}',
            },
        ),
        ("ab--\u{FC}", HyphensInThirdAndFourth { label: 0 }),
        // An A-label inside an A-label.
        ("xn--\u{FC}", HyphensInThirdAndFourth { label: 0 }),
        ("-\u{FC}", LeadingHyphen { label: 0 }),
        ("\u{FC}-", TrailingHyphen { label: 0 }),
        (
            "\u{903}\u{915}",
            LeadingCombiningMark {
                label: 0,
                code_point: '\u{903}',
            },
        ),
        ("a\u{B7}b", MiddleDot { label: 0 }),
        ("a\u{200D}b", ZeroWidthJoiner { label: 0 }),
    ] {
        let label = a_label(unicode);
        assert_eq!(validate(&label), Err(error), "{label:?} for {unicode:?}");
        // The string itself gets the same error.
        assert_eq!(validate(unicode), Err(error), "{unicode:?}");
    }
    // A control character, from the shortest label there is: "a" is the
    // Punycode of U+0080.
    assert_eq!(
        validate("xn--a"),
        Err(Disallowed {
            label: 0,
            code_point: '\u{80}'
        })
    );
}

#[test]
fn an_a_label_with_a_contextual_character_in_place_is_valid() {
    for unicode in [
        "\u{915}\u{94D}\u{200D}\u{937}",
        "col\u{B7}legi",
        "\u{30A2}\u{30FB}\u{30A4}",
    ] {
        let label = a_label(unicode);
        assert_eq!(validate(&label), valid(&label, unicode), "{unicode:?}");
    }
}

// Lengths.

#[test]
fn an_ascii_label_may_have_63_bytes() {
    let longest = "a".repeat(63);
    assert_eq!(validate(&longest), valid(&longest, &longest));
    assert_eq!(
        validate(&"a".repeat(64)),
        Err(Idna2008Error::LabelTooLong { label: 0 })
    );
    assert_eq!(
        validate(&format!("a.b.{}", "a".repeat(64))),
        Err(Idna2008Error::LabelTooLong { label: 2 })
    );
}

#[test]
fn a_u_label_is_measured_by_its_a_label() {
    // RFC 5891 section 4.2.4: "63 or fewer characters long in
    // ASCII-compatible encoding (ACE) form". 57 letters make an A-label of
    // exactly 63 bytes, and the label itself is 114 bytes of UTF-8: RFC
    // 5890 section 2.3.2.1 notes that a U-label can be much longer than 63
    // bytes.
    let longest = u_umlauts(57);
    assert_eq!(longest.len(), 114);
    assert_eq!(a_label(&longest).len(), 63);
    assert_eq!(validate(&longest), valid(&a_label(&longest), &longest));

    let too_long = u_umlauts(58);
    assert_eq!(a_label(&too_long).len(), 64);
    assert_eq!(
        validate(&too_long),
        Err(Idna2008Error::LabelTooLong { label: 0 })
    );
    // The same two labels given as A-labels.
    assert_eq!(
        validate(&a_label(&longest)),
        valid(&a_label(&longest), &longest)
    );
    assert_eq!(
        validate(&a_label(&too_long)),
        Err(Idna2008Error::LabelTooLong { label: 0 })
    );
}

#[test]
fn a_name_may_have_253_bytes_in_its_ascii_form() {
    let label = "a".repeat(63);
    // 63 + 1 + 63 + 1 + 63 + 1 + 61 = 253.
    let longest = format!("{label}.{label}.{label}.{}", "a".repeat(61));
    assert_eq!(longest.len(), 253);
    assert_eq!(validate(&longest), valid(&longest, &longest));

    let too_long = format!("{label}.{label}.{label}.{}", "a".repeat(62));
    assert_eq!(too_long.len(), 254);
    assert_eq!(validate(&too_long), Err(Idna2008Error::NameTooLong));
}

#[test]
fn the_name_limit_is_on_the_ascii_form_not_on_the_input() {
    // Four U-labels whose A-labels have 63 bytes each: 231 characters and
    // 459 bytes as given, 255 bytes in ASCII form.
    let label = u_umlauts(57);
    let too_long = [label.as_str(); 4].join(".");
    assert_eq!(too_long.chars().count(), 231);
    assert_eq!(validate(&too_long), Err(Idna2008Error::NameTooLong));

    // With a last label two letters shorter the ASCII form has 253 bytes.
    let longest = format!("{label}.{label}.{label}.{}", u_umlauts(55));
    let validated = validate(&longest).expect("the name is valid");
    assert_eq!(validated.ascii().len(), 253);
    assert_eq!(validated.unicode(), longest);
    assert_eq!(longest.len(), 455);
    // And its ASCII form, given as the input, is valid too.
    assert_eq!(validate(validated.ascii()).as_ref(), Ok(&validated));
}

#[test]
fn a_name_with_more_than_253_characters_is_too_long_whatever_it_holds() {
    // A single label of 253 letters is a label that is too long.
    assert_eq!(
        validate(&"a".repeat(253)),
        Err(Idna2008Error::LabelTooLong { label: 0 })
    );
    // One more character and the name is too long, before any label is
    // looked at.
    assert_eq!(validate(&"a".repeat(254)), Err(Idna2008Error::NameTooLong));
    // Whatever the characters are: upper case, dots only, an unfinished
    // A-label, characters of four bytes, labels of one letter.
    for name in [
        "A".repeat(254),
        ".".repeat(255),
        format!("xn--{}", "!".repeat(250)),
        "\u{10000}".repeat(254),
        format!("{}b", "a.".repeat(127)),
    ] {
        assert_eq!(validate(&name), Err(Idna2008Error::NameTooLong));
    }
    // And however long it is.
    assert_eq!(
        validate(&"A".repeat(1 << 20)),
        Err(Idna2008Error::NameTooLong)
    );
    // With 253 characters the name is examined: the same content one
    // character shorter gets the error of its first label.
    assert_eq!(
        validate(&"A".repeat(253)),
        Err(Idna2008Error::Disallowed {
            label: 0,
            code_point: 'A'
        })
    );
    assert_eq!(
        validate(&".".repeat(253)),
        Err(Idna2008Error::EmptyLabel { label: 0 })
    );
}

#[test]
fn a_dot_at_the_end_is_not_counted_as_length() {
    // The longest name there is, 253 bytes, written with the dot of the
    // root label: 254 characters. The DNS allows it. It is rejected here
    // for the dot, not for its length.
    let label = "a".repeat(63);
    let longest = format!("{label}.{label}.{label}.{}", "a".repeat(61));
    assert!(validate(&longest).is_ok());
    assert_eq!(
        validate(&format!("{longest}.")),
        Err(Idna2008Error::RootLabel)
    );
    // The same with labels of one letter, 127 of them.
    assert_eq!(validate(&"a.".repeat(127)), Err(Idna2008Error::RootLabel));
    // One more character before the dot, and it is the length.
    assert_eq!(
        validate(&format!("{longest}a.")),
        Err(Idna2008Error::NameTooLong)
    );
    // A second dot at the end is an empty label like any other, and it
    // makes 255 characters, 254 of them counted.
    assert_eq!(
        validate(&format!("{longest}..")),
        Err(Idna2008Error::NameTooLong)
    );
    assert_eq!(
        validate(&format!("{}..", "a".repeat(61))),
        Err(Idna2008Error::EmptyLabel { label: 1 })
    );
}

// The Bidi rule.

#[test]
fn the_bidi_rule_applies_to_every_label_of_a_name_with_an_rtl_label() {
    let first_character = |label, code_point| {
        Err(Idna2008Error::Bidi {
            label,
            condition: BidiCondition::FirstCharacter,
            code_point,
        })
    };
    // A label that begins with a digit is fine among left-to-right labels
    // and breaks condition 1 next to a Hebrew label, on either side of it.
    assert!(validate("1a.example").is_ok());
    assert_eq!(validate("1a.\u{5D0}"), first_character(0, '1'));
    assert_eq!(validate("\u{5D0}.1a"), first_character(1, '1'));
    assert_eq!(validate("\u{5D0}.b.123"), first_character(2, '1'));
    // RFC 5893 section 4.3: ALEF 5 is permitted and 5 ALEF is not.
    assert!(validate("\u{5D0}5").is_ok());
    assert_eq!(validate("5\u{5D0}"), first_character(0, '5'));
    // An Arabic-Indic digit has Bidi_Class AN: it makes its label an RTL
    // label, and it cannot begin one.
    assert_eq!(validate("\u{661}\u{627}"), first_character(0, '\u{661}'));
    assert_eq!(validate("\u{661}"), first_character(0, '\u{661}'));
}

#[test]
fn the_bidi_rule_is_tested_on_what_an_a_label_decodes_to() {
    let hebrew = a_label("\u{5D0}");
    assert_eq!(hebrew, "xn--4db");
    assert_eq!(
        validate("xn--4db.example"),
        valid("xn--4db.example", "\u{5D0}.example")
    );
    // Every character of this name is an ASCII letter, a digit or a hyphen,
    // and one of its labels stands for a right-to-left letter.
    assert_eq!(
        validate("xn--4db.1a"),
        Err(Idna2008Error::Bidi {
            label: 1,
            condition: BidiCondition::FirstCharacter,
            code_point: '1',
        })
    );
}

#[test]
fn the_other_conditions_of_the_bidi_rule_show_through() {
    use BidiCondition::*;
    for (name, label, condition, code_point) in [
        // 2: a Latin letter, and a Han character, in a label that begins
        // with a Hebrew letter.
        ("\u{5D0}a\u{5D0}", 0, RtlCharacters, 'a'),
        ("\u{5D0}\u{4E2D}", 0, RtlCharacters, '\u{4E2D}'),
        // 3: an RTL label that ends with a joiner, which is BN. The joiner
        // follows a virama, so its own rule holds; the virama is an NSM.
        ("\u{5D0}\u{94D}\u{200D}", 0, RtlEnd, '\u{200D}'),
        // 4: a European and an Arabic-Indic digit in one RTL label.
        ("\u{627}1\u{661}", 0, RtlNumbers, '\u{661}'),
        ("\u{627}\u{661}1", 0, RtlNumbers, '1'),
        // 5: a Hebrew letter in a label that begins with a Latin one, and
        // an Arabic-Indic digit in such a label.
        ("a\u{5D0}", 0, LtrCharacters, '\u{5D0}'),
        ("\u{5D0}.a\u{661}", 1, LtrCharacters, '\u{661}'),
        // 6: an LTR label that ends with a joiner, in a name with an RTL
        // label.
        ("\u{915}\u{94D}\u{200D}.\u{5D0}", 0, LtrEnd, '\u{200D}'),
    ] {
        assert_eq!(
            validate(name),
            Err(Idna2008Error::Bidi {
                label,
                condition,
                code_point
            }),
            "{name:?}"
        );
    }
    // The label that breaks condition 6 above is valid in a name without a
    // right-to-left label.
    assert!(validate("\u{915}\u{94D}\u{200D}.example").is_ok());
}

// The order of the checks. Each case breaks two rules, and the one that
// comes first in the documented order is reported.

#[test]
fn the_checks_run_in_the_documented_order() {
    use Idna2008Error::*;
    let long_a_label_in_upper_case = {
        let mut label = a_label(&u_umlauts(58));
        assert!(label.ends_with('a'));
        label.pop();
        label.push('A');
        label
    };
    let name_too_long_and_bidi = format!("1a.{}.\u{5D0}", [u_umlauts(57).as_str(); 4].join("."));
    assert!(name_too_long_and_bidi.chars().count() <= 253);

    for (name, error) in [
        // The 254th character before anything in the labels.
        ("A".repeat(254), NameTooLong),
        // Labels from left to right.
        ("a-.A".to_string(), TrailingHyphen { label: 0 }),
        // The root label after the labels before it.
        (
            "A.".to_string(),
            Disallowed {
                label: 0,
                code_point: 'A',
            },
        ),
        // Decoding before the checks on what is decoded.
        ("xn--A-!".to_string(), InvalidPunycode { label: 0 }),
        // ASCII only before the category of that ASCII.
        ("xn--ABC-".to_string(), ALabelAsciiOnly { label: 0 }),
        // Normalization before the categories.
        ("A\u{300}".to_string(), NotNfc { label: 0 }),
        // The categories before the hyphens.
        (
            "-A".to_string(),
            Disallowed {
                label: 0,
                code_point: 'A',
            },
        ),
        // The third and fourth positions before the first and the last.
        ("-a--b-".to_string(), HyphensInThirdAndFourth { label: 0 }),
        // The first position before the last.
        ("-a-".to_string(), LeadingHyphen { label: 0 }),
        // The hyphens before the leading combining mark.
        ("\u{903}-".to_string(), TrailingHyphen { label: 0 }),
        // The leading combining mark before the contextual rules.
        (
            "\u{903}\u{B7}".to_string(),
            LeadingCombiningMark {
                label: 0,
                code_point: '\u{903}',
            },
        ),
        // The contextual rules before the length of the label.
        (format!("a\u{B7}{}", "a".repeat(70)), MiddleDot { label: 0 }),
        // The length of the label before the round trip.
        (long_a_label_in_upper_case, LabelTooLong { label: 0 }),
        // Every label before the Bidi rule.
        (
            "1a.\u{5D0}.A".to_string(),
            Disallowed {
                label: 2,
                code_point: 'A',
            },
        ),
        // The Bidi rule before the length of the name.
        (
            name_too_long_and_bidi,
            Bidi {
                label: 0,
                condition: BidiCondition::FirstCharacter,
                code_point: '1',
            },
        ),
    ] {
        assert_eq!(validate(&name), Err(error), "{name:?}");
    }
}

// The byte entry point.

#[test]
fn well_formed_bytes_give_what_the_string_gives() {
    for name in VALID_NAMES {
        assert_eq!(validate_bytes(name.as_bytes()), validate(name), "{name:?}");
    }
    for name in ["", "a.", "Example.com", "a\u{B7}b", "xn--", "5\u{5D0}"] {
        assert!(validate(name).is_err());
        assert_eq!(validate_bytes(name.as_bytes()), validate(name), "{name:?}");
    }
}

#[test]
fn ill_formed_bytes_are_rejected() {
    for (bytes, valid_up_to) in [
        // A byte that never occurs in UTF-8.
        (&b"caf\xFF.example"[..], 3),
        // ISO 8859-1 for U+00E9.
        (&b"caf\xE9.example"[..], 3),
        // A continuation byte with nothing to continue.
        (&b"\x80"[..], 0),
        // A sequence cut short at the end of the input.
        (&b"example.\xC3"[..], 8),
        // The surrogate U+D800 in the three-byte layout.
        (&b"a\xED\xA0\x80b"[..], 1),
        // An overlong encoding of the solidus.
        (&b"ab\xC0\xAF"[..], 2),
        // A value above U+10FFFF.
        (&b"\xF4\x90\x80\x80"[..], 0),
    ] {
        assert_eq!(
            validate_bytes(bytes),
            Err(Idna2008Error::IllFormedUtf8 { valid_up_to }),
            "{bytes:?}"
        );
    }
}

#[test]
fn ill_formed_bytes_come_before_every_other_error() {
    // The well-formed part breaks other rules: it is empty labels, upper
    // case, and more than 253 characters.
    let mut bytes = b"..A.".to_vec();
    bytes.extend_from_slice(&[b'A'; 300]);
    bytes.push(0xFF);
    assert_eq!(
        validate_bytes(&bytes),
        Err(Idna2008Error::IllFormedUtf8 { valid_up_to: 304 })
    );
}

// The dataset.

#[test]
fn validate_is_validate_with_the_embedded_dataset() {
    let dataset = Dataset::embedded();
    for name in VALID_NAMES {
        assert_eq!(validate_with(dataset, name), validate(name), "{name:?}");
    }
    for name in ["", "a.", "Example.com", "a\u{B7}b", "\u{FC}\u{378}"] {
        assert_eq!(validate_with(dataset, name), validate(name), "{name:?}");
    }
}

#[test]
fn the_dataset_passed_in_decides_the_categories() {
    // A dataset in which q is DISALLOWED, z is CONTEXTO, U+00FC is
    // UNASSIGNED, and upper case A and MIDDLE DOT are PVALID.
    let dataset = Dataset::from_unverified(
        b"confusable-domains-data\n\
          format-version 1\n\
          dataset-version 1\n\
          unicode-version 17.0.0\n\
          [confusables]\n\
          [idna2008]\n\
          0000..002C;DISALLOWED\n\
          002D..002D;PVALID\n\
          002E..002F;DISALLOWED\n\
          0030..0039;PVALID\n\
          003A..0040;DISALLOWED\n\
          0041..0041;PVALID\n\
          0042..0060;DISALLOWED\n\
          0061..0070;PVALID\n\
          0071..0071;DISALLOWED\n\
          0072..0079;PVALID\n\
          007A..007A;CONTEXTO\n\
          007B..00B6;DISALLOWED\n\
          00B7..00B7;PVALID\n\
          00B8..00FB;DISALLOWED\n\
          00FC..00FC;UNASSIGNED\n\
          00FD..10FFFF;DISALLOWED\n",
    )
    .expect("the dataset parses");

    assert!(validate("quiz").is_ok());
    assert_eq!(
        validate_with(&dataset, "quiz"),
        Err(Idna2008Error::Disallowed {
            label: 0,
            code_point: 'q'
        })
    );
    // In an A-label too: the label is decoded first and judged by the same
    // dataset.
    assert!(validate("xn--bcher-kva").is_ok());
    assert_eq!(
        validate_with(&dataset, "xn--bcher-kva"),
        Err(Idna2008Error::Unassigned {
            label: 0,
            code_point: '\u{FC}'
        })
    );
    assert_eq!(
        validate_with(&dataset, "b\u{FC}cher"),
        Err(Idna2008Error::Unassigned {
            label: 0,
            code_point: '\u{FC}'
        })
    );
    // Not in ASCII, though. This dataset has upper case A as PVALID, and
    // no dataset can allow an ASCII character other than a lower-case
    // letter, a digit or the hyphen: RFC 5892 section 2.5 fixes those.
    assert_eq!(
        validate_with(&dataset, "Abc"),
        Err(Idna2008Error::Disallowed {
            label: 0,
            code_point: 'A'
        })
    );
    assert_eq!(validate("Abc"), validate_with(&dataset, "Abc"));
    // Outside ASCII, what the dataset allows is accepted even where the
    // embedded dataset does not allow it: MIDDLE DOT, below.
    // The dataset also decides which characters need a contextual rule. In
    // this one z does, and there is no rule for z; MIDDLE DOT does not, so
    // its rule is not asked.
    assert!(validate("zoo").is_ok());
    assert_eq!(
        validate_with(&dataset, "zoo"),
        Err(Idna2008Error::NoContextRule {
            label: 0,
            code_point: 'z'
        })
    );
    assert_eq!(
        validate("a\u{B7}b"),
        Err(Idna2008Error::MiddleDot { label: 0 })
    );
    assert!(validate_with(&dataset, "a\u{B7}b").is_ok());
}

#[test]
fn the_ascii_form_is_ldh_whatever_the_dataset_says() {
    // A dataset that calls every code point PVALID. The parser accepts it,
    // and it is wrong: RFC 5892 section 2.5 fixes which ASCII characters
    // can be in a label, the lower-case letters, the digits and the hyphen.
    // The validator holds to that itself, so what `ValidName::ascii`
    // promises does not rest on the dataset.
    let everything = Dataset::from_unverified(
        b"confusable-domains-data\n\
          format-version 1\n\
          dataset-version 1\n\
          unicode-version 17.0.0\n\
          [confusables]\n\
          [idna2008]\n\
          0000..10FFFF;PVALID\n",
    )
    .expect("the dataset parses");
    let disallowed =
        |label: usize, code_point: char| Err(Idna2008Error::Disallowed { label, code_point });

    assert_eq!(
        validate_with(&everything, "Example.COM"),
        disallowed(0, 'E')
    );
    assert_eq!(
        validate_with(&everything, "example.COM"),
        disallowed(1, 'C')
    );
    assert_eq!(validate_with(&everything, "a_b.c d"), disallowed(0, '_'));
    assert_eq!(validate_with(&everything, "ab.c d"), disallowed(1, ' '));
    // An A-label is judged by what it decodes to, which here has an
    // upper-case B.
    assert_eq!(
        validate_with(&everything, "xn--Bcher-kva"),
        disallowed(0, 'B')
    );
    assert_eq!(
        validate_with(&everything, "B\u{FC}cher"),
        disallowed(0, 'B')
    );

    // Every ASCII character, alone and inside a label.
    for character in '\0'..='\u{7F}' {
        let ldh = matches!(character, '-' | '0'..='9' | 'a'..='z');
        let alone = validate_with(&everything, &character.to_string());
        let inside = validate_with(&everything, &format!("a{character}b"));
        if character == '.' {
            // The separator of labels, and never part of one.
            assert_eq!(alone, Err(Idna2008Error::EmptyLabel { label: 0 }));
            assert_eq!(inside, valid("a.b", "a.b"));
        } else if ldh {
            if character != '-' {
                assert!(alone.is_ok(), "{character:?}");
            }
            assert!(inside.is_ok(), "{character:?}");
        } else {
            assert_eq!(alone, disallowed(0, character), "{character:?}");
            assert_eq!(inside, disallowed(0, character), "{character:?}");
        }
    }

    // Outside ASCII this dataset still decides, and what it accepts has an
    // ASCII form of letters, digits, hyphens and dots.
    for name in [
        "b\u{FC}cher.example",
        // Unassigned in Unicode 17.0.0 and PVALID here.
        "a\u{378}.b",
        // A symbol, DISALLOWED in the embedded dataset.
        "\u{2764}.example",
    ] {
        let accepted = validate_with(&everything, name).expect("the dataset allows it");
        assert_eq!(accepted.unicode(), name);
        assert!(
            accepted
                .ascii()
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.')),
            "{:?}",
            accepted.ascii()
        );
    }
    assert!(validate("a\u{378}.b").is_err());
    assert!(validate("\u{2764}.example").is_err());
}

// Every character.

#[test]
fn every_scalar_value_as_a_name_of_one_character() {
    // What happens to each of the 1,112,064 scalar values when it is the
    // whole name. The numbers were first counted by a separate validator
    // written in another language, which accepts the same 141,009
    // characters.
    let mut accepted = 0;
    let mut rejected: BTreeMap<&str, usize> = BTreeMap::new();
    for character in '\0'..=char::MAX {
        let name = character.to_string();
        match validate(&name) {
            Ok(validated) => {
                accepted += 1;
                assert_eq!(validated.unicode(), name, "{character:?}");
                if character.is_ascii() {
                    assert_eq!(validated.ascii(), name, "{character:?}");
                } else {
                    assert_eq!(validated.ascii(), a_label(&name), "{character:?}");
                }
            }
            Err(error) => {
                use Idna2008Error::*;
                let kind = match error {
                    Unassigned { code_point, .. } if code_point == character => "unassigned",
                    Disallowed { code_point, .. } if code_point == character => "disallowed",
                    LeadingCombiningMark { code_point, .. } if code_point == character => {
                        "leading combining mark"
                    }
                    NotNfc { label: 0 } => "not NFC",
                    Bidi {
                        label: 0,
                        condition: BidiCondition::FirstCharacter,
                        code_point,
                    } if code_point == character => "Bidi condition 1",
                    LeadingHyphen { label: 0 } => "hyphen",
                    EmptyLabel { label: 0 } => "empty label",
                    ZeroWidthNonJoiner { label: 0 }
                    | ZeroWidthJoiner { label: 0 }
                    | MiddleDot { label: 0 }
                    | GreekKeraia { label: 0 }
                    | HebrewGeresh { label: 0 }
                    | HebrewGershayim { label: 0 }
                    | KatakanaMiddleDot { label: 0 } => "contextual rule",
                    other => panic!("{character:?}: unexpected {other:?}"),
                };
                *rejected.entry(kind).or_default() += 1;
            }
        }
    }
    assert_eq!(accepted, 141_009);
    let expected: BTreeMap<&str, usize> = [
        ("unassigned", 814_664),
        ("disallowed", 153_044),
        ("leading combining mark", 2188),
        ("not NFC", 1120),
        // The thirty decimal digits of Bidi_Class AN, which are the
        // Arabic-Indic, Hanifi Rohingya and Garay digits. Each is allowed
        // in a label, makes the name a Bidi domain name, and cannot begin
        // a label of one.
        ("Bidi condition 1", 30),
        // The hyphen, and the full stop, which gives two empty labels.
        ("hyphen", 1),
        ("empty label", 1),
        // The two joiners and the five other characters whose rule needs
        // something beside them. The twenty digits of rules A.8 and A.9
        // need nothing.
        ("contextual rule", 7),
    ]
    .into_iter()
    .collect();
    assert_eq!(rejected, expected);
    assert_eq!(
        accepted + rejected.values().sum::<usize>(),
        0x110000 - 0x800
    );
}

// The source of the module.

#[test]
fn the_source_spells_invisible_characters_as_escapes() {
    use icu_properties::props::{DefaultIgnorableCodePoint, GeneralCategory, GeneralCategoryGroup};
    use icu_properties::{CodePointMapData, CodePointSetData};

    // The rules here are about characters that cannot be seen: joiners,
    // marks, directional controls. In the source each one is written as an
    // escape, so that what is on the screen is what the compiler reads. A
    // quotation from an RFC that held a real ZERO WIDTH NON-JOINER would
    // look exactly like one that did not.
    let sources = [
        ("alabel.rs", include_str!("alabel.rs")),
        ("bidi.rs", include_str!("bidi.rs")),
        ("category.rs", include_str!("category.rs")),
        ("context.rs", include_str!("context.rs")),
        ("error.rs", include_str!("error.rs")),
        ("label.rs", include_str!("label.rs")),
        ("length.rs", include_str!("length.rs")),
        ("mod.rs", include_str!("mod.rs")),
        ("normalization.rs", include_str!("normalization.rs")),
        ("syntax.rs", include_str!("syntax.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ];
    let general_category = CodePointMapData::<GeneralCategory>::new();
    let default_ignorable = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    let invisible = GeneralCategoryGroup::Control
        .union(GeneralCategoryGroup::Format)
        .union(GeneralCategoryGroup::LineSeparator)
        .union(GeneralCategoryGroup::ParagraphSeparator)
        .union(GeneralCategoryGroup::SpaceSeparator)
        .union(GeneralCategoryGroup::Mark)
        .union(GeneralCategoryGroup::PrivateUse)
        .union(GeneralCategoryGroup::Unassigned);
    for (file, text) in sources {
        for (number, line) in text.split('\n').enumerate() {
            for character in line.chars() {
                let hidden = character != ' '
                    && (invisible.contains(general_category.get(character))
                        || default_ignorable.contains(character));
                assert!(
                    !hidden,
                    "{file}, line {}: U+{:04X} is written as itself",
                    number + 1,
                    u32::from(character)
                );
            }
        }
    }
}
