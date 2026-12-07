// SPDX-License-Identifier: AGPL-3.0-only

//! The length limits of the DNS, applied to the ASCII form of a name.

use super::error::Idna2008Error;

/// The longest label, in bytes of its ASCII form: 63.
///
/// The limit is the one the DNS sets for every label (RFC 1035 section
/// 2.3.4). For a label with non-ASCII characters it applies to the A-label,
/// the `xn--` form, as RFC 5891 section 4.2.4 says.
pub const MAX_LABEL_LEN: usize = 63;

/// The longest name, in bytes of its ASCII form: 253.
///
/// The DNS allows a name 255 bytes on the wire, where every label is
/// preceded by one byte for its length and the name ends with the empty
/// root label. Written as text without a dot at the end, that is 253 bytes.
pub const MAX_NAME_LEN: usize = 253;

/// Whether `name` has more characters than a name can have bytes.
///
/// The ASCII form of a label never has fewer bytes than the label has
/// characters: an ASCII label is its own ASCII form, and Punycode writes at
/// least one byte for each character it encodes. So such a name is too long
/// whatever else is true of it, and nothing else about it needs to be
/// looked at. This is what bounds the work one call can do.
///
/// One dot at the very end is left out of the count. It stands for the
/// root label, which the limit of 253 bytes does not include: a name of 253
/// bytes followed by a dot is as long as the DNS allows. Such a name is
/// rejected for its dot, not for its length.
pub(super) fn has_too_many_characters(name: &str) -> bool {
    let without_root = name.strip_suffix('.').unwrap_or(name);
    without_root.chars().nth(MAX_NAME_LEN).is_some()
}

/// The label limit, for a label whose ASCII form is `ascii`.
pub(super) fn check_label(index: usize, ascii: &str) -> Result<(), Idna2008Error> {
    if ascii.len() > MAX_LABEL_LEN {
        return Err(Idna2008Error::LabelTooLong { label: index });
    }
    Ok(())
}

/// The name limit, for a name whose ASCII form is `ascii`.
pub(super) fn check_name(ascii: &str) -> Result<(), Idna2008Error> {
    if ascii.len() > MAX_NAME_LEN {
        return Err(Idna2008Error::NameTooLong);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_may_have_63_bytes() {
        assert_eq!(check_label(0, ""), Ok(()));
        assert_eq!(check_label(0, &"a".repeat(63)), Ok(()));
        assert_eq!(
            check_label(4, &"a".repeat(64)),
            Err(Idna2008Error::LabelTooLong { label: 4 })
        );
    }

    #[test]
    fn a_name_may_have_253_bytes() {
        assert_eq!(check_name(&"a".repeat(253)), Ok(()));
        assert_eq!(
            check_name(&"a".repeat(254)),
            Err(Idna2008Error::NameTooLong)
        );
    }

    #[test]
    fn the_shortcut_counts_characters_not_bytes() {
        assert!(!has_too_many_characters(""));
        assert!(!has_too_many_characters(&"a".repeat(253)));
        assert!(has_too_many_characters(&"a".repeat(254)));
        // 253 characters of four bytes each are 1,012 bytes and still pass.
        let wide = "\u{10000}".repeat(253);
        assert_eq!(wide.len(), 1012);
        assert!(!has_too_many_characters(&wide));
        assert!(has_too_many_characters(&"\u{10000}".repeat(254)));
        // The dots between labels count: they are bytes of the ASCII form
        // too. 127 labels of one letter are 253 characters.
        let labels = vec!["a"; 127].join(".");
        assert_eq!(labels.len(), 253);
        assert!(!has_too_many_characters(&labels));
        assert!(has_too_many_characters(&format!("{labels}.a")));
    }

    #[test]
    fn the_shortcut_leaves_one_final_dot_out_of_the_count() {
        // 253 characters and the dot of the root label.
        assert!(!has_too_many_characters(&format!("{}.", "a".repeat(253))));
        assert!(has_too_many_characters(&format!("{}.", "a".repeat(254))));
        // Only one dot, and only at the end.
        assert!(has_too_many_characters(&format!("{}..", "a".repeat(253))));
        assert!(has_too_many_characters(&format!(".{}", "a".repeat(253))));
        assert!(!has_too_many_characters("."));
        assert!(!has_too_many_characters(&".".repeat(254)));
        assert!(has_too_many_characters(&".".repeat(255)));
    }

    #[test]
    fn punycode_writes_at_least_one_byte_for_each_character() {
        // The claim the shortcut rests on, on the cases that come closest:
        // a run of one repeated character, which Punycode encodes most
        // densely, at each end of the code space, alone and after ASCII.
        for character in ['\u{80}', '\u{FF}', '\u{4E00}', '\u{10FFFF}'] {
            for count in [1, 2, 59, 60, 253] {
                let label = character.to_string().repeat(count);
                let encoded = crate::punycode::encode(&label).expect("it encodes");
                assert!(encoded.len() >= count, "{character:?} x {count}");

                let mixed = format!("a{label}");
                let encoded = crate::punycode::encode(&mixed).expect("it encodes");
                assert!(encoded.len() > count, "a + {character:?} x {count}");
            }
        }
    }
}
