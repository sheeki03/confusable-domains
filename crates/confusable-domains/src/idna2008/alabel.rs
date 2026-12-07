// SPDX-License-Identifier: AGPL-3.0-only

//! A-labels: the conversion between a label and its `xn--` form, in both
//! directions.
//!
//! RFC 5890 section 2.3.2.1 ties the two forms together: "an A-label A1
//! must be capable of being produced by conversion from a U-label U1, and
//! that U-label U1 must be capable of being produced by conversion from
//! A-label A1." A label that starts with `xn--` is therefore valid only if
//! three things hold. It decodes ([`decode`]). What it decodes to is a valid
//! U-label, which the caller tests with the checks every non-ASCII label
//! gets. And encoding that U-label gives the label back, byte for byte
//! ([`check_round_trip`]).

use crate::punycode;

use super::error::Idna2008Error;
use super::syntax::ACE_PREFIX;

/// Decodes a label that starts with the ACE prefix, in either case, into
/// the Unicode string it stands for.
///
/// The result is not yet a U-label; it has only been decoded.
///
/// # Errors
///
/// - [`Idna2008Error::InvalidPunycode`] if what follows the prefix is not
///   valid Punycode.
/// - [`Idna2008Error::ALabelAsciiOnly`] if it decodes to a string without a
///   non-ASCII character, the empty string included. Punycode can encode
///   such a string, but RFC 5890 defines a U-label as "including at least
///   one non-ASCII character", so no A-label stands for one.
pub(super) fn decode(index: usize, label: &str) -> Result<String, Idna2008Error> {
    let invalid = Idna2008Error::InvalidPunycode { label: index };
    // The caller has seen the prefix, so the label has at least its four
    // bytes; a shorter one has nothing to decode.
    let encoded = label.get(ACE_PREFIX.len()..).ok_or(invalid)?;
    let decoded = punycode::decode(encoded).map_err(|_| invalid)?;
    if decoded.is_ascii() {
        return Err(Idna2008Error::ALabelAsciiOnly { label: index });
    }
    Ok(decoded)
}

/// The A-label of the Unicode label `unicode`: the ACE prefix and the
/// Punycode encoding (RFC 5891 section 4.4).
///
/// `None` if the encoding cannot be made. That takes a string far longer
/// than a label can be: the codec refuses only a Punycode form above 3,855
/// bytes.
pub(super) fn encode(unicode: &str) -> Option<String> {
    let encoded = punycode::encode(unicode).ok()?;
    Some(format!("{ACE_PREFIX}{encoded}"))
}

/// RFC 5891 section 4.2.1: "verify that the A-label produced by the step in
/// Section 4.4 matches the one provided as input".
///
/// `label` is the label as it was given and `unicode` is what [`decode`]
/// made of it. The comparison is exact. Punycode decoding reads its digits
/// in either case and the prefix was recognised in either case, while the
/// encoding is lower case throughout, so this is where an A-label with an
/// upper-case letter is rejected: the same section says the A-label form
/// must be in lower case.
pub(super) fn check_round_trip(
    index: usize,
    label: &str,
    unicode: &str,
) -> Result<(), Idna2008Error> {
    if encode(unicode).as_deref() == Some(label) {
        Ok(())
    } else {
        Err(Idna2008Error::ALabelNotCanonical { label: index })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decoded(text: &str) -> Result<String, Idna2008Error> {
        Ok(text.to_string())
    }

    #[test]
    fn an_a_label_decodes_to_its_u_label() {
        // The pairs UTS #46 and RFC 3492 section 7.1 use.
        assert_eq!(decode(0, "xn--bcher-kva"), decoded("b\u{FC}cher"));
        assert_eq!(decode(0, "xn--fa-hia"), decoded("fa\u{DF}"));
        // No ASCII character at all: no hyphen after the prefix.
        assert_eq!(decode(0, "xn--tda"), decoded("\u{FC}"));
        // The prefix in upper case decodes the same. The round trip is
        // what rejects it.
        assert_eq!(decode(0, "XN--bcher-kva"), decoded("b\u{FC}cher"));
        assert_eq!(decode(0, "xn--bcher-KVA"), decoded("b\u{FC}cher"));
        // Upper case before the last hyphen is copied as it is.
        assert_eq!(decode(0, "xn--Bcher-kva"), decoded("B\u{FC}cher"));
    }

    #[test]
    fn what_follows_the_prefix_must_be_punycode() {
        let invalid = Err(Idna2008Error::InvalidPunycode { label: 4 });
        for label in [
            // A character that is not a digit of the encoding.
            "xn--bcher-kv!",
            "xn--bcher_kva",
            "xn--a.b",
            // A number cut short.
            "xn--bcher-kv",
            "xn--bcher-k",
            // A hyphen with nothing before it is not a delimiter, and a
            // hyphen is not a digit.
            "xn---",
            "xn---tda",
            // A number that does not fit in 32 bits.
            "xn--99999999999",
            // A value above U+10FFFF, and a surrogate.
            "xn--en32g",
            "xn--ib9b",
        ] {
            assert_eq!(decode(4, label), invalid, "{label:?}");
        }
    }

    #[test]
    fn an_a_label_stands_for_a_string_with_a_non_ascii_character() {
        let ascii_only = Err(Idna2008Error::ALabelAsciiOnly { label: 1 });
        for label in [
            // Nothing after the prefix decodes to the empty string.
            "xn--", "XN--",
            // ASCII followed by the delimiter and no digits is the Punycode
            // of that ASCII.
            "xn--abc-", "xn--a-b-", "xn--ABC-", // The Punycode of a single hyphen.
            "xn----",
        ] {
            assert_eq!(decode(1, label), ascii_only, "{label:?}");
        }
    }

    #[test]
    fn a_label_shorter_than_the_prefix_does_not_decode() {
        // Not reachable through validation, which looks for the prefix
        // first.
        assert_eq!(
            decode(0, "xn"),
            Err(Idna2008Error::InvalidPunycode { label: 0 })
        );
        assert_eq!(
            decode(0, ""),
            Err(Idna2008Error::InvalidPunycode { label: 0 })
        );
    }

    #[test]
    fn a_u_label_encodes_to_its_a_label() {
        assert_eq!(encode("b\u{FC}cher").as_deref(), Some("xn--bcher-kva"));
        assert_eq!(encode("fa\u{DF}").as_deref(), Some("xn--fa-hia"));
        assert_eq!(encode("\u{FC}").as_deref(), Some("xn--tda"));
        // RFC 3492 section 7.1, sample (L), in lower case.
        assert_eq!(
            encode("3\u{5E74}b\u{7D44}\u{91D1}\u{516B}\u{5148}\u{751F}").as_deref(),
            Some("xn--3b-ww4c5e180e575a65lsy2b")
        );
    }

    #[test]
    fn encoding_fails_only_far_beyond_the_length_of_a_label() {
        let long = "\u{FC}".repeat(crate::punycode::MAX_ENCODED_LEN + 1);
        assert_eq!(encode(&long), None);
        // The longest name that gets as far as being encoded has 253
        // characters, and the worst of those for the 32-bit numbers has the
        // last code point after 252 ASCII characters.
        let worst = format!("{}\u{10FFFF}", "a".repeat(252));
        assert!(encode(&worst).is_some());
        assert!(encode(&"\u{10FFFF}".repeat(253)).is_some());
    }

    #[test]
    fn a_canonical_a_label_round_trips() {
        for label in ["xn--bcher-kva", "xn--fa-hia", "xn--tda"] {
            let unicode = decode(0, label).expect("it decodes");
            assert_eq!(check_round_trip(0, label, &unicode), Ok(()), "{label:?}");
        }
    }

    #[test]
    fn upper_case_in_an_a_label_does_not_round_trip() {
        let rejected = Err(Idna2008Error::ALabelNotCanonical { label: 6 });
        for label in [
            // In the prefix.
            "XN--bcher-kva",
            "Xn--bcher-kva",
            "xN--bcher-kva",
            // Among the digits.
            "xn--bcher-KVA",
            "xn--bcher-kvA",
            "xn--TDA",
        ] {
            let unicode = decode(6, label).expect("it decodes");
            assert_eq!(check_round_trip(6, label, &unicode), rejected, "{label:?}");
        }
    }

    #[test]
    fn the_round_trip_compares_the_whole_label() {
        // What a label decodes to, set against another label.
        assert_eq!(
            check_round_trip(0, "xn--fa-hia", "b\u{FC}cher"),
            Err(Idna2008Error::ALabelNotCanonical { label: 0 })
        );
        assert_eq!(
            check_round_trip(0, "bcher-kva", "b\u{FC}cher"),
            Err(Idna2008Error::ALabelNotCanonical { label: 0 })
        );
    }
}
