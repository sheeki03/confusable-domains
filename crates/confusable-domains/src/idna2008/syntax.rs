// SPDX-License-Identifier: AGPL-3.0-only

//! Label syntax: the kinds of label and the hyphen rules.

use super::error::Idna2008Error;

/// The ACE prefix, which every A-label begins with (RFC 5890 section
/// 2.3.2.5).
pub(super) const ACE_PREFIX: &str = "xn--";

/// What a label is by its form alone, before anything is validated. The
/// terms are those of RFC 5890 section 2.3.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// The label has a character outside ASCII. It can only be a U-label.
    NonAscii,
    /// An ASCII label that begins with the ACE prefix, in either case: an
    /// XN-label. It can only be an A-label.
    Xn,
    /// Any other ASCII label. It can only be an NR-LDH label.
    OtherAscii,
}

impl Kind {
    /// The kind of `label`.
    pub(super) fn of(label: &str) -> Kind {
        if !label.is_ascii() {
            Kind::NonAscii
        } else if label
            .get(..ACE_PREFIX.len())
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(ACE_PREFIX))
        {
            Kind::Xn
        } else {
            Kind::OtherAscii
        }
    }
}

/// The hyphen restrictions of RFC 5891 section 4.2.3.1: "The Unicode string
/// MUST NOT contain "--" (two consecutive hyphens) in the third and fourth
/// character positions and MUST NOT start or end with a "-" (hyphen)."
///
/// `label` is a label in its Unicode form: for an A-label, what it decodes
/// to. Positions count characters.
pub(super) fn check_hyphens(index: usize, label: &[char]) -> Result<(), Idna2008Error> {
    if label.get(2) == Some(&'-') && label.get(3) == Some(&'-') {
        return Err(Idna2008Error::HyphensInThirdAndFourth { label: index });
    }
    if label.first() == Some(&'-') {
        return Err(Idna2008Error::LeadingHyphen { label: index });
    }
    if label.last() == Some(&'-') {
        return Err(Idna2008Error::TrailingHyphen { label: index });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hyphens(label: &str) -> Result<(), Idna2008Error> {
        let characters: Vec<char> = label.chars().collect();
        check_hyphens(7, &characters)
    }

    #[test]
    fn a_label_with_a_non_ascii_character_is_never_an_xn_label() {
        assert_eq!(Kind::of("b\u{FC}cher"), Kind::NonAscii);
        // Not even behind the prefix.
        assert_eq!(Kind::of("xn--b\u{FC}cher"), Kind::NonAscii);
        assert_eq!(Kind::of("\u{FC}"), Kind::NonAscii);
    }

    #[test]
    fn the_ace_prefix_is_recognised_in_either_case() {
        // RFC 5890 section 2.3.1: "the prefix "xn--" (case independent)".
        for label in ["xn--bcher-kva", "XN--bcher-kva", "Xn--a", "xN--a", "xn--"] {
            assert_eq!(Kind::of(label), Kind::Xn, "{label:?}");
        }
    }

    #[test]
    fn other_ascii_labels() {
        for label in [
            "example", "a", "xn-", "xn", "x", "", "xn-a-", "axn--b", "ab--c", "-xn--", "_tcp",
        ] {
            assert_eq!(Kind::of(label), Kind::OtherAscii, "{label:?}");
        }
    }

    #[test]
    fn hyphens_inside_a_label_are_allowed() {
        // Two hyphens in a row are fine anywhere but in the third and
        // fourth positions.
        for label in [
            "a-b", "a--b", "abc--d", "ab-c-d", "a-b-c", "a", "ab", "abc", "abcd--e",
        ] {
            assert_eq!(hyphens(label), Ok(()), "{label:?}");
        }
    }

    #[test]
    fn a_hyphen_at_either_end_is_rejected() {
        assert_eq!(
            hyphens("-a"),
            Err(Idna2008Error::LeadingHyphen { label: 7 })
        );
        assert_eq!(
            hyphens("a-"),
            Err(Idna2008Error::TrailingHyphen { label: 7 })
        );
        // Both: the leading one is reported.
        assert_eq!(
            hyphens("-a-"),
            Err(Idna2008Error::LeadingHyphen { label: 7 })
        );
        assert_eq!(hyphens("-"), Err(Idna2008Error::LeadingHyphen { label: 7 }));
        assert_eq!(
            hyphens("--"),
            Err(Idna2008Error::LeadingHyphen { label: 7 })
        );
        assert_eq!(
            hyphens("\u{FC}-"),
            Err(Idna2008Error::TrailingHyphen { label: 7 })
        );
    }

    #[test]
    fn hyphens_in_the_third_and_fourth_positions_are_rejected() {
        let rejected = Err(Idna2008Error::HyphensInThirdAndFourth { label: 7 });
        for label in ["ab--c", "ab--", "xn--a", "12--3", "----", "a---b"] {
            assert_eq!(hyphens(label), rejected, "{label:?}");
        }
        // Positions count characters, not bytes: two letters of two bytes
        // each, then the hyphens.
        assert_eq!(hyphens("\u{FC}\u{FC}--a"), rejected);
        // One two-byte letter puts the hyphens at bytes 3 and 4 and at
        // characters 2 and 3, which is not the place.
        assert_eq!(hyphens("\u{FC}--a"), Ok(()));
        // Only one of the two positions.
        assert_eq!(hyphens("ab-c-d"), Ok(()));
        assert_eq!(hyphens("abc-d"), Ok(()));
    }
}
