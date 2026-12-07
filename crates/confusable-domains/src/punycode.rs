// SPDX-License-Identifier: AGPL-3.0-only

//! Punycode (RFC 3492): the raw codec.
//!
//! [`encode`] and [`decode`] convert one string at a time and know nothing
//! about domain names. They do not add, remove or look for the `xn--`
//! prefix, they do not split at dots, and they apply no IDNA rule: a string
//! that decodes here may still be an invalid label. For names, use
//! [`crate::uts46`] or [`crate::idna2008`].
//!
//! The codec is the one in the [`idna`](https://crates.io/crates/idna)
//! crate. This module adds a length limit and errors that say what was
//! wrong.
//!
//! ```
//! use confusable_domains::punycode;
//!
//! assert_eq!(punycode::encode("bücher"), Ok("bcher-kva".to_string()));
//! assert_eq!(punycode::decode("bcher-kva"), Ok("bücher".to_string()));
//! ```
//!
//! # What the codec does and does not do
//!
//! - Basic code points, which are the ASCII characters, are copied as they
//!   are, in both directions, upper case included. `encode` puts them first
//!   and follows them with a hyphen; a string with no ASCII character gets
//!   no hyphen.
//! - `encode` writes the digits in lower case. `decode` reads letters in
//!   either case, as RFC 3492 section 5 requires, so more than one input
//!   decodes to the same string and `encode(decode(s))` is not always `s`.
//!   The other direction always holds: whenever `encode(x)` succeeds,
//!   `decode` of the result is `x`. The length limit is what makes this
//!   true; see below.
//! - The mixed-case annotation of RFC 3492 appendix A is not supported:
//!   `encode` never writes it and `decode` ignores it.
//! - Numbers are 32 bits wide. `decode` detects a number that does not fit
//!   and reports it, as RFC 3492 section 6.4 requires; nothing wraps
//!   around. `encode` never meets such a number, because of the length
//!   limit.
//!
//! # The length limit
//!
//! The Punycode form is limited to [`MAX_ENCODED_LEN`] bytes, which is
//! 3,855: `decode` refuses a longer input, and `encode` refuses an input
//! whose encoding would be longer. The limit is far above anything a domain
//! name holds, where a label is at most 63 bytes. It is there for two
//! reasons.
//!
//! - Both directions take time that grows with the square of the length.
//! - It keeps the 32-bit numbers from overflowing. The number that grows
//!   with the length is the decoder's running index: for a string of n
//!   characters it reaches at most (0x10FFFF − 0x80) × n + n − 1, and no
//!   number of the encoder is larger. That is below 2<sup>32</sup> for n up
//!   to 3,855 and above it for 3,856. Every character takes at least one
//!   byte of the encoding, so a string within the limit has at most 3,855
//!   characters.
//!
//! The second reason is why `decode(encode(x))` is always `x`. The decoder
//! adds each number it reads to the index it stopped at, so its sum can
//! overflow where the encoder's number did not: without the limit there are
//! strings of 3,856 characters that can be encoded and whose encoding
//! cannot be decoded.

use std::fmt;

/// The longest Punycode form the codec handles, in bytes: 3855.
///
/// [`decode`] rejects a longer input and [`encode`] rejects an input whose
/// encoding would be longer, both with [`PunycodeError::TooLong`]. This
/// bounds the time and the memory one call can use.
///
/// The number is the largest for which no string within the limit can
/// overflow the codec's 32-bit numbers, in either direction:
/// (0x10FFFF − 0x80) × 3855 + 3854 is below 2<sup>32</sup>, and the same
/// with 3856 and 3855 is above it. The [module documentation](self) says
/// why that matters.
pub const MAX_ENCODED_LEN: usize = 3855;

/// Why a string could not be encoded or decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PunycodeError {
    /// The Punycode form is longer than [`MAX_ENCODED_LEN`] bytes: the input
    /// of [`decode`], or what [`encode`] would have returned.
    TooLong,
    /// The input of [`decode`] has a character that is not ASCII. Punycode
    /// text is ASCII only.
    NonAscii,
    /// The input of [`decode`] is ASCII but is not the encoding of any
    /// string. One of these holds:
    ///
    /// - after the last hyphen there is a character that is not a letter or
    ///   a digit, which includes the case of an input that is a hyphen and
    ///   nothing else;
    /// - the input ends in the middle of a number;
    /// - a number does not fit in 32 bits;
    /// - a decoded value is not a Unicode scalar value: it is above U+10FFFF
    ///   or it is a surrogate.
    Malformed,
    /// The input of [`encode`] cannot be encoded with 32-bit numbers.
    ///
    /// This version never returns it. A string that could overflow has at
    /// least 3,856 characters, and [`encode`] refuses it as
    /// [`TooLong`](PunycodeError::TooLong) first. The variant is the answer
    /// [`encode`] gives if the codec underneath reports an overflow all the
    /// same.
    Overflow,
}

impl fmt::Display for PunycodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PunycodeError::TooLong => write!(
                f,
                "the Punycode form is longer than {MAX_ENCODED_LEN} bytes"
            ),
            PunycodeError::NonAscii => {
                f.write_str("the Punycode input has a character that is not ASCII")
            }
            PunycodeError::Malformed => {
                f.write_str("the input is not the Punycode encoding of any string")
            }
            PunycodeError::Overflow => {
                f.write_str("the string cannot be encoded with 32-bit numbers")
            }
        }
    }
}

impl std::error::Error for PunycodeError {}

/// Encodes `input` as Punycode.
///
/// The result is always ASCII: the ASCII characters of `input` are copied
/// unchanged, and every other character becomes lower-case letters and
/// digits after the last hyphen. No `xn--` prefix is added.
///
/// ```
/// use confusable_domains::punycode::encode;
///
/// assert_eq!(encode("münchen"), Ok("mnchen-3ya".to_string()));
/// // Without an ASCII character there is no hyphen.
/// assert_eq!(encode("ü"), Ok("tda".to_string()));
/// // ASCII alone is copied and gets the hyphen.
/// assert_eq!(encode("abc"), Ok("abc-".to_string()));
/// assert_eq!(encode(""), Ok(String::new()));
/// ```
///
/// Whenever this returns an encoding, [`decode`] turns it back into `input`.
///
/// # Errors
///
/// [`PunycodeError::TooLong`] if the encoding would be longer than
/// [`MAX_ENCODED_LEN`] bytes. No other error is returned:
/// [`PunycodeError::Overflow`] cannot happen within that limit.
pub fn encode(input: &str) -> Result<String, PunycodeError> {
    // Every character of the input takes at least one byte of the encoding,
    // so an input with more characters than the limit cannot fit. Looking
    // for the first character past the limit, instead of counting them all,
    // keeps this check cheap for a huge input and keeps the encoder from
    // ever seeing one. It is also what rules out overflow: see the limit.
    if input.chars().nth(MAX_ENCODED_LEN).is_some() {
        return Err(PunycodeError::TooLong);
    }
    let encoded = idna::punycode::encode_str(input).ok_or(PunycodeError::Overflow)?;
    if encoded.len() > MAX_ENCODED_LEN {
        return Err(PunycodeError::TooLong);
    }
    Ok(encoded)
}

/// Decodes Punycode `input`.
///
/// `input` is the bare Punycode form, without an `xn--` prefix. The
/// characters before its last hyphen are copied unchanged, and the letters
/// and digits after it, read in either case, say which other characters go
/// where.
///
/// ```
/// use confusable_domains::punycode::{decode, PunycodeError};
///
/// assert_eq!(decode("mnchen-3ya"), Ok("münchen".to_string()));
/// // Digits in upper case mean the same; the copied part keeps its case.
/// assert_eq!(decode("MNCHEN-3YA"), Ok("MüNCHEN".to_string()));
/// assert_eq!(decode("tda"), Ok("ü".to_string()));
/// assert_eq!(decode(""), Ok(String::new()));
///
/// assert_eq!(decode("münchen"), Err(PunycodeError::NonAscii));
/// assert_eq!(decode("mnchen-3y!"), Err(PunycodeError::Malformed));
/// ```
///
/// # Errors
///
/// - [`PunycodeError::TooLong`] if `input` is longer than
///   [`MAX_ENCODED_LEN`] bytes.
/// - [`PunycodeError::NonAscii`] if `input` has a character that is not
///   ASCII.
/// - [`PunycodeError::Malformed`] if `input` is not the encoding of any
///   string.
pub fn decode(input: &str) -> Result<String, PunycodeError> {
    if input.len() > MAX_ENCODED_LEN {
        return Err(PunycodeError::TooLong);
    }
    if !input.is_ascii() {
        return Err(PunycodeError::NonAscii);
    }
    idna::punycode::decode_to_string(input).ok_or(PunycodeError::Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(text: &str) -> Result<String, PunycodeError> {
        Ok(text.to_string())
    }

    #[test]
    fn known_pairs_convert_in_both_directions() {
        // From the UTS #46 specification and its test file (bücher.de is
        // xn--bcher-kva.de, faß.de is xn--fa-hia.de), and from RFC 3492
        // section 7.1, samples (L) and (O).
        for (unicode, punycode) in [
            ("bücher", "bcher-kva"),
            ("faß", "fa-hia"),
            ("3年B組金八先生", "3B-ww4c5e180e575a65lsy2b"),
            ("ひとつ屋根の下2", "2-u9tlzr9756bt3uc0v"),
        ] {
            assert_eq!(encode(unicode), ok(punycode), "encode {unicode:?}");
            assert_eq!(decode(punycode), ok(unicode), "decode {punycode:?}");
        }
    }

    #[test]
    fn the_empty_string_is_its_own_encoding() {
        assert_eq!(encode(""), ok(""));
        assert_eq!(decode(""), ok(""));
    }

    #[test]
    fn ascii_is_copied_and_followed_by_a_hyphen() {
        assert_eq!(encode("a"), ok("a-"));
        assert_eq!(decode("a-"), ok("a"));
        assert_eq!(encode("-"), ok("--"));
        assert_eq!(decode("--"), ok("-"));
        assert_eq!(encode("A-b c\u{0}\u{7F}"), ok("A-b c\u{0}\u{7F}-"));
        assert_eq!(decode("A-b c\u{0}\u{7F}-"), ok("A-b c\u{0}\u{7F}"));
    }

    #[test]
    fn no_prefix_is_added_or_removed() {
        // "xn--" in front of "ü" is four more characters to encode.
        assert_eq!(encode("xn--ü"), ok("xn---3ra"));
        assert_eq!(decode("xn---3ra"), ok("xn--ü"));
        // "tda" is the encoding of "ü". With "xn--" in front, the codec
        // does not strip a prefix: it copies "xn-", the part before the last
        // hyphen, and reads "tda" as a number for a string that already has
        // three characters, which gives another character in another place.
        assert_eq!(decode("tda"), ok("ü"));
        assert_eq!(decode("xn--tda"), ok("\u{9F}xn-"));
    }

    #[test]
    fn digits_are_read_in_either_case_and_written_in_lower_case() {
        assert_eq!(decode("bcher-kva"), ok("bücher"));
        assert_eq!(decode("bcher-KVA"), ok("bücher"));
        assert_eq!(decode("bcher-kVa"), ok("bücher"));
        // The copied part keeps its case.
        assert_eq!(decode("BCHER-KVA"), ok("BüCHER"));
        assert_eq!(encode("BüCHER"), ok("BCHER-kva"));
    }

    #[test]
    fn the_last_hyphen_is_the_delimiter() {
        assert_eq!(encode("a-b-ü"), ok("a-b--3ra"));
        assert_eq!(decode("a-b--3ra"), ok("a-b-ü"));
    }

    #[test]
    fn decode_rejects_input_that_is_not_ascii() {
        assert_eq!(decode("ü"), Err(PunycodeError::NonAscii));
        // Before the delimiter and after it.
        assert_eq!(decode("bücher-kva"), Err(PunycodeError::NonAscii));
        assert_eq!(decode("bcher-kvä"), Err(PunycodeError::NonAscii));
        assert_eq!(decode("\u{80}"), Err(PunycodeError::NonAscii));
    }

    #[test]
    fn decode_rejects_a_character_that_is_not_a_digit() {
        for input in ["!", "a!", "bcher-kv!", "bcher-kv a", "bcher-k.a", "_"] {
            assert_eq!(decode(input), Err(PunycodeError::Malformed), "{input:?}");
        }
        // A hyphen alone. RFC 3492 section 6.2 copies the characters before
        // the last delimiter and skips the delimiter only if it copied at
        // least one, so here the hyphen is read as a digit, which it is not.
        assert_eq!(decode("-"), Err(PunycodeError::Malformed));
    }

    #[test]
    fn decode_rejects_a_number_that_is_cut_short() {
        // "kva" is one number. Without its last digit the input ends inside
        // it.
        assert_eq!(decode("bcher-kv"), Err(PunycodeError::Malformed));
        assert_eq!(decode("bcher-k"), Err(PunycodeError::Malformed));
        assert_eq!(decode("z"), Err(PunycodeError::Malformed));
    }

    #[test]
    fn decode_rejects_a_number_that_does_not_fit_in_32_bits() {
        // The digit "9" is 35, the largest, so the number never ends and
        // grows by a factor of at least ten with every digit.
        assert_eq!(decode("99999999999"), Err(PunycodeError::Malformed));
        assert_eq!(decode("a-99999999999"), Err(PunycodeError::Malformed));
    }

    #[test]
    fn decode_rejects_values_that_are_not_scalar_values() {
        // Worked out by hand from RFC 3492 section 6.3 for a string of one
        // code point: U+D7FF is "hb9b", so the next value, the surrogate
        // U+D800, is "ib9b"; U+10FFFF is "dn32g", so the value after the
        // last code point is "en32g".
        assert_eq!(encode("\u{D7FF}"), ok("hb9b"));
        assert_eq!(decode("hb9b"), ok("\u{D7FF}"));
        assert_eq!(decode("ib9b"), Err(PunycodeError::Malformed));

        assert_eq!(encode("\u{10FFFF}"), ok("dn32g"));
        assert_eq!(decode("dn32g"), ok("\u{10FFFF}"));
        assert_eq!(decode("en32g"), Err(PunycodeError::Malformed));
    }

    #[test]
    fn decode_refuses_input_above_the_limit() {
        // "a" repeated is valid Punycode: every "a" is the number zero.
        let at_limit = "a".repeat(MAX_ENCODED_LEN);
        let decoded = decode(&at_limit).expect("input at the limit decodes");
        assert_eq!(decoded.chars().count(), MAX_ENCODED_LEN);
        assert!(decoded.chars().all(|c| c == '\u{80}'));

        let above = "a".repeat(MAX_ENCODED_LEN + 1);
        assert_eq!(decode(&above), Err(PunycodeError::TooLong));
        // The length is checked before anything else.
        let above_and_not_ascii = "ü".repeat(MAX_ENCODED_LEN);
        assert_eq!(decode(&above_and_not_ascii), Err(PunycodeError::TooLong));
    }

    #[test]
    fn encode_refuses_a_result_above_the_limit() {
        // ASCII input of n characters encodes to n + 1 bytes.
        let fits = "a".repeat(MAX_ENCODED_LEN - 1);
        let encoded = encode(&fits).expect("the encoding is exactly the limit");
        assert_eq!(encoded.len(), MAX_ENCODED_LEN);
        assert_eq!(decode(&encoded), Ok(fits));

        let one_more = "a".repeat(MAX_ENCODED_LEN);
        assert_eq!(encode(&one_more), Err(PunycodeError::TooLong));
        // More characters than the limit has bytes: refused before encoding.
        let far_above = "ü".repeat(MAX_ENCODED_LEN + 1);
        assert_eq!(encode(&far_above), Err(PunycodeError::TooLong));
        let huge = "a".repeat(1 << 20);
        assert_eq!(encode(&huge), Err(PunycodeError::TooLong));
    }

    #[test]
    fn the_limit_is_the_largest_that_32_bit_numbers_allow() {
        // For a string of n characters, the decoder's running index reaches
        // at most (0x10FFFF - 0x80) * n + n - 1: that is its value when the
        // last character it inserts is U+10FFFF, at the end, straight after
        // U+0080. No number of the encoder is larger. A string within the
        // limit has at most `MAX_ENCODED_LEN` characters, because every
        // character takes at least one byte of the encoding.
        let largest = |n: u64| (0x10_FFFF - 0x80) * n + n - 1;
        let limit = u64::try_from(MAX_ENCODED_LEN).expect("the limit fits in 64 bits");
        assert!(largest(limit) <= u64::from(u32::MAX));
        assert!(largest(limit + 1) > u64::from(u32::MAX));
        assert_eq!(MAX_ENCODED_LEN, 3855);
    }

    #[test]
    fn a_string_the_decoder_could_not_read_back_is_not_encoded() {
        // 3,856 characters. The encoder's numbers fit in 32 bits here: the
        // largest is (0x10FF70 - 0x80) * 3856 + 300 - 101, the step from
        // U+0080 at index 100 to U+10FF70 at index 300. The decoder adds
        // that number to the index it stopped at, 101, and the sum is
        // 2^32 + 44. So an encoder without the limit returns an encoding
        // that the decoder rejects.
        let text = format!(
            "{}\u{80}{}\u{10FF70}{}",
            "a".repeat(100),
            "a".repeat(199),
            "a".repeat(3555)
        );
        assert_eq!(text.chars().count(), 3856);
        let step: u64 = (0x10_FF70 - 0x80) * 3856 + 300 - 101;
        assert!(step <= u64::from(u32::MAX));
        assert_eq!(step + 101, (1 << 32) + 44);
        assert_eq!(encode(&text), Err(PunycodeError::TooLong));

        // The codec underneath, which has no limit, shows the trap.
        let unlimited = idna::punycode::encode_str(&text).expect("the numbers fit");
        assert_eq!(unlimited.len(), 3868);
        assert!(unlimited.ends_with("aa-4ca353870604b"), "{unlimited}");
        assert_eq!(idna::punycode::decode_to_string(&unlimited), None);
    }

    #[test]
    fn encode_never_reports_overflow() {
        // Before the limit was 3,855 these two were the edge of the
        // encoder's own overflow: RFC 3492 section 6.3 makes the first
        // number (m - 128) * (h + 1) for h ASCII characters and a first
        // other character m, and with m = U+10FFFF that fits in 32 bits up
        // to h = 3854. Both are too long now.
        let fitted = format!("{}\u{10FFFF}", "a".repeat(3854));
        assert_eq!(encode(&fitted), Err(PunycodeError::TooLong));
        let overflowed = format!("{}\u{10FFFF}", "a".repeat(3855));
        assert_eq!(encode(&overflowed), Err(PunycodeError::TooLong));
        assert!(idna::punycode::encode_str(&fitted).is_some());
        assert_eq!(idna::punycode::encode_str(&overflowed), None);

        // The longest strings that hold U+10FFFF and still encode: 3,845
        // other characters and U+10FFFF, which takes ten bytes with them.
        // These carry the largest numbers the limit lets through, and each
        // comes back. With one character more, each is too long.
        for other in ["a", "\u{80}"] {
            for high_first in [false, true] {
                let build = |count: usize| {
                    let others = other.repeat(count);
                    if high_first {
                        format!("\u{10FFFF}{others}")
                    } else {
                        format!("{others}\u{10FFFF}")
                    }
                };
                let longest = build(3845);
                let encoded = encode(&longest).expect("the string is within the limit");
                assert_eq!(encoded.len(), MAX_ENCODED_LEN);
                assert_eq!(decode(&encoded), Ok(longest));
                assert_eq!(encode(&build(3846)), Err(PunycodeError::TooLong));
            }
        }
    }

    #[test]
    fn whatever_encodes_near_the_limit_decodes_to_itself() {
        // Strings of 3,840 to 3,855 characters with two characters that are
        // not ASCII: a low one and a high one, at every pair of a few
        // places, in both orders. Whenever one encodes, it comes back. With
        // a limit of 4,096 some of the longest of these encoded and did not
        // decode.
        let places = [0, 1, 100, 101, 300, 301, 1927, 3838];
        let mut encoded_count = 0;
        let mut refused_count = 0;
        for length in 3840..=MAX_ENCODED_LEN {
            for (low, high) in [
                ('\u{80}', '\u{10FFFF}'),
                ('\u{80}', '\u{10FF70}'),
                ('\u{FC}', '\u{FFFD}'),
                ('\u{10FFFE}', '\u{10FFFF}'),
            ] {
                for first in places {
                    for second in places {
                        if first == second {
                            continue;
                        }
                        let mut chars = vec!['a'; length];
                        chars[first] = low;
                        chars[second] = high;
                        let text: String = chars.into_iter().collect();
                        match encode(&text) {
                            Ok(encoded) => {
                                assert_eq!(decode(&encoded), Ok(text));
                                encoded_count += 1;
                            }
                            Err(error) => {
                                assert_eq!(error, PunycodeError::TooLong);
                                refused_count += 1;
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(encoded_count + refused_count, 16 * 4 * 56);
        assert!(encoded_count > 0 && refused_count > 0);
    }

    #[test]
    fn whatever_encodes_decodes_to_itself() {
        // Every scalar value alone, and between two ASCII letters.
        let mut checked = 0;
        for c in '\0'..=char::MAX {
            let alone = c.to_string();
            let encoded = encode(&alone).expect("one character encodes");
            assert!(encoded.is_ascii(), "{c:?}");
            assert_eq!(decode(&encoded), Ok(alone), "{c:?}");

            let between = format!("a{c}Z");
            let encoded = encode(&between).expect("three characters encode");
            assert_eq!(decode(&encoded), Ok(between), "{c:?}");
            checked += 1;
        }
        assert_eq!(checked, 0x110000 - 0x800);

        for text in [
            "",
            "-",
            "--",
            "a-",
            "-a",
            "ü-",
            "-ü",
            "üü",
            "\u{10FFFF}\u{80}\u{10FFFF}",
            "\u{80}\u{10FFFF}\u{80}",
            "a\u{300}\u{301}b\u{300}",
            "пример.испытание",
            "😀a😀b😀",
        ] {
            let encoded = encode(text).expect("the string encodes");
            assert_eq!(decode(&encoded), ok(text), "{text:?}");
        }
    }

    #[test]
    fn errors_have_messages() {
        for (error, message) in [
            (
                PunycodeError::TooLong,
                "the Punycode form is longer than 3855 bytes",
            ),
            (
                PunycodeError::NonAscii,
                "the Punycode input has a character that is not ASCII",
            ),
            (
                PunycodeError::Malformed,
                "the input is not the Punycode encoding of any string",
            ),
            (
                PunycodeError::Overflow,
                "the string cannot be encoded with 32-bit numbers",
            ),
        ] {
            assert_eq!(error.to_string(), message);
            let as_error: &dyn std::error::Error = &error;
            assert!(as_error.source().is_none());
        }
    }
}
