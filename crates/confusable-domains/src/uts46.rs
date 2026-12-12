// SPDX-License-Identifier: AGPL-3.0-only

//! UTS #46 non-transitional processing: the ToUnicode and ToASCII operations
//! of Unicode Technical Standard #46, "Unicode IDNA Compatibility
//! Processing", for Unicode 17.0.0.
//!
//! This is the lenient way to read a domain name. The name is first mapped:
//! upper case becomes lower case, full-width and other compatibility forms
//! become their plain equivalents, the ideographic full stop becomes a dot,
//! and the result is put in Normalization Form C. Then each label is
//! checked, with every check of UTS #46 on. For validation without any
//! mapping, see [`crate::idna2008`].
//!
//! ```
//! use confusable_domains::uts46;
//!
//! assert_eq!(uts46::to_ascii("Bücher.example"), Ok("xn--bcher-kva.example".to_string()));
//!
//! let (unicode, result) = uts46::to_unicode("XN--BCHER-KVA.example");
//! assert_eq!(unicode, "bücher.example");
//! assert_eq!(result, Ok(()));
//! ```
//!
//! # The settings
//!
//! The functions take no options. The flags of UTS #46 section 4 are fixed:
//!
//! | Flag | Value |
//! |---|---|
//! | Transitional_Processing | false: `ß`, `ς` and the joiners are kept |
//! | UseSTD3ASCIIRules | true: of ASCII, only `a` to `z`, `0` to `9` and `-` |
//! | CheckHyphens | true: no hyphen first, last, or in both the third and fourth positions |
//! | CheckBidi | true |
//! | CheckJoiners | true |
//! | IgnoreInvalidPunycode | false |
//! | VerifyDnsLength | true, in ToASCII, the only operation that has the flag |
//!
//! # Stricter than a browser
//!
//! These are not the settings a browser reads a name with. Browsers follow
//! the WHATWG URL Standard, whose host parser runs UTS #46 with
//! UseSTD3ASCIIRules, CheckHyphens and VerifyDnsLength off. So an error
//! from this module does not mean that a browser refuses the name. Each of
//! these is an error here and a host that the URL Standard accepts:
//!
//! - a name with an underscore, such as `a_b.example` or
//!   `_dmarc.example.com` (UseSTD3ASCIIRules);
//! - a label with hyphens in both its third and fourth positions that is
//!   not an A-label, such as `ab--cd.example`, and a label that begins or
//!   ends with a hyphen (CheckHyphens);
//! - in ToASCII, a name with a dot at the end, a label of more than 63
//!   bytes and a name of more than 253 (VerifyDnsLength).
//!
//! ```
//! use confusable_domains::uts46::{to_ascii, to_unicode, Uts46Error};
//!
//! assert_eq!(to_unicode("a_b.example").1, Err(Uts46Error::Processing));
//! assert_eq!(to_ascii("ab--cd.example"), Err(Uts46Error::Processing));
//! assert_eq!(to_ascii("example.com."), Err(Uts46Error::DnsLength));
//! ```
//!
//! # What is added to the `idna` crate
//!
//! The processing is done by the [`idna`](https://crates.io/crates/idna)
//! crate, with the character data of ICU4X. This module adds:
//!
//! - **The empty-label rule in ToUnicode.** The result is an error if it is
//!   empty or has an empty label, except that one empty label at the very
//!   end, the root label of a name written with a trailing dot, is allowed.
//!   The UTS #46 test file expects this error (its status code `X4_2`), and
//!   the `idna` crate does not report it. So `a..b`, `.a`, `.` and the empty
//!   string are errors, and `a.` is not.
//! - **The decoded form of an invalid Punycode label in ToUnicode.** Mapping
//!   and normalization precede Punycode decoding. A label that decodes but
//!   fails validation is still shown in decoded form, not mapped a second
//!   time or left in its `xn--` form.
//! - **Entry points for bytes.** [`to_unicode_bytes`] and [`to_ascii_bytes`]
//!   take input that may not be UTF-8 and report ill-formed input as an
//!   error of its own.
//! - **An error that says which kind of rule failed.** See [`Uts46Error`].
//!
//! # Two length limits that are not in UTS #46
//!
//! UTS #46 gives ToUnicode no limit on the length of a label. The `idna`
//! crate has two, which bound the work of its Punycode codec, and so this
//! module has them:
//!
//! - a label that has a character outside ASCII and, once it is mapped,
//!   more than 1,000 characters is an error;
//! - a label that starts with `xn--` and has more than 2,000 bytes after
//!   that prefix is an error.
//!
//! Both are reported as [`Uts46Error::Processing`], in ToUnicode and in
//! ToASCII. A label of ASCII alone has no limit in ToUnicode. The limits
//! are far above what the DNS holds, where a label is at most 63 bytes, so
//! ToASCII fails such a label in any case. In ToUnicode they have one
//! consequence to know of: a label within the first limit can be accepted
//! while its own `xn--` form, being longer than the second, is an error.
//!
//! # A trailing dot
//!
//! The two operations treat the root label differently, as UTS #46 does.
//! ToUnicode passes a single trailing dot through: `example.` gives
//! `example.` without error. ToASCII verifies DNS lengths, and UTS #46
//! section 4.2 says that with that verification the empty root label is
//! disallowed: `example.` is an error there.

use std::fmt;

use idna::uts46::{verify_dns_length, AsciiDenyList, DnsLength, Hyphens, Uts46};

/// Why a name failed UTS #46 processing.
///
/// A name can break several rules at once; the error names the first kind
/// that applies, in the order of the variants here. UTS #46 asks only that
/// an error be recorded, and the `idna` crate does not say which of its
/// checks failed, so [`Uts46Error::Processing`] covers all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Uts46Error {
    /// The input is not well-formed UTF-8. Only [`to_unicode_bytes`] and
    /// [`to_ascii_bytes`] give this.
    IllFormedUtf8 {
        /// The length in bytes of the longest well-formed prefix: the index
        /// of the first byte that is not part of well-formed UTF-8.
        valid_up_to: usize,
    },
    /// The processing of UTS #46 section 4 recorded an error. With the
    /// settings of this module, that is one or more of:
    ///
    /// - a character that is disallowed, including an ASCII character other
    ///   than a lower-case letter, a digit or a hyphen once upper case has
    ///   been mapped to lower case;
    /// - a label that begins or ends with a hyphen, or has hyphens in both
    ///   its third and fourth positions; a label that starts with `xn--` is
    ///   judged by what it decodes to;
    /// - a label that starts with `xn--` and is not valid Punycode, or
    ///   decodes to nothing, to ASCII only, or to something that is not in
    ///   Normalization Form C or holds a character mapping would change;
    /// - a label that begins with a combining mark;
    /// - a zero width joiner or non-joiner where the CONTEXTJ rules of
    ///   RFC 5892 do not allow it;
    /// - a name with right-to-left characters that breaks the Bidi rule of
    ///   RFC 5893;
    /// - a label too long for the `idna` crate to process, which is a limit
    ///   of that crate and not a rule of UTS #46: a label with a character
    ///   outside ASCII and more than 1,000 characters once it is mapped, or
    ///   a label that starts with `xn--` and has more than 2,000 bytes
    ///   after the prefix.
    Processing,
    /// From ToUnicode: the result is empty, or it has an empty label that is
    /// not a single root label at the end.
    EmptyLabel,
    /// From ToASCII: the ASCII form breaks a DNS length rule. It is empty, a
    /// label is empty or longer than 63 bytes, the name is longer than 253
    /// bytes, or the name ends with a dot.
    DnsLength,
}

impl fmt::Display for Uts46Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Uts46Error::IllFormedUtf8 { valid_up_to } => write!(
                f,
                "the name is not well-formed UTF-8 after the first {valid_up_to} bytes"
            ),
            Uts46Error::Processing => f.write_str("the name fails UTS #46 processing"),
            Uts46Error::EmptyLabel => f.write_str("the name is empty or has an empty label"),
            Uts46Error::DnsLength => f.write_str(
                "the ASCII form of the name is empty, has an empty or too long label, \
                 is too long, or ends with a dot",
            ),
        }
    }
}

impl std::error::Error for Uts46Error {}

/// ToUnicode (UTS #46 section 4.3): the Unicode form of `name`.
///
/// The string is returned whether or not there is an error, because UTS #46
/// converts as much as it can. **When the result is an error the string is
/// for showing to a person only**; it must not be used as a name. It may
/// contain U+FFFD REPLACEMENT CHARACTER in place of invalid characters.
/// Always check the result: even a processing error can leave no marker.
/// For example, `xn--ascii-` decodes to `ascii` but is not a valid A-label.
///
/// ```
/// use confusable_domains::uts46::{to_unicode, Uts46Error};
///
/// assert_eq!(to_unicode("Faß.DE"), ("faß.de".to_string(), Ok(())));
/// assert_eq!(to_unicode("xn--fa-hia.de"), ("faß.de".to_string(), Ok(())));
/// // A trailing dot is kept.
/// assert_eq!(to_unicode("example."), ("example.".to_string(), Ok(())));
///
/// assert_eq!(to_unicode("a..b"), ("a..b".to_string(), Err(Uts46Error::EmptyLabel)));
/// let (shown, result) = to_unicode("a_b.example");
/// assert_eq!(result, Err(Uts46Error::Processing));
/// assert_eq!(shown, "a\u{FFFD}b.example");
/// ```
///
/// # Errors
///
/// [`Uts46Error::Processing`], or else [`Uts46Error::EmptyLabel`]. No DNS
/// length is checked here, but a label above one of the
/// [two limits of the `idna` crate](self#two-length-limits-that-are-not-in-uts-46)
/// is a processing error.
#[must_use = "the string is not a usable name unless the result is `Ok`"]
pub fn to_unicode(name: &str) -> (String, Result<(), Uts46Error>) {
    unicode_of(name.as_bytes(), None)
}

/// ToUnicode for input that may not be UTF-8.
///
/// Well-formed input gives exactly what [`to_unicode`] gives. Ill-formed
/// input is an error, and the string returned for it has U+FFFD in place of
/// what could not be decoded: it is the string [`to_unicode`] returns for
/// the input as [`String::from_utf8_lossy`] reads it.
///
/// ```
/// use confusable_domains::uts46::{to_unicode_bytes, Uts46Error};
///
/// assert_eq!(to_unicode_bytes(b"Example.COM"), ("example.com".to_string(), Ok(())));
///
/// let (_, result) = to_unicode_bytes(b"caf\xE9.example");
/// assert_eq!(result, Err(Uts46Error::IllFormedUtf8 { valid_up_to: 3 }));
/// ```
///
/// # Errors
///
/// [`Uts46Error::IllFormedUtf8`], or else what [`to_unicode`] gives.
#[must_use = "the string is not a usable name unless the result is `Ok`"]
pub fn to_unicode_bytes(name: &[u8]) -> (String, Result<(), Uts46Error>) {
    unicode_of(name, ill_formed(name))
}

/// ToASCII (UTS #46 section 4.2): the ASCII form of `name`, with every label
/// that has a character outside ASCII written as `xn--` and Punycode.
///
/// The result is lower case and is a valid DNS name in length: one or more
/// labels of 1 to 63 bytes, at most 253 bytes in all, and no trailing dot.
///
/// ```
/// use confusable_domains::uts46::{to_ascii, Uts46Error};
///
/// assert_eq!(to_ascii("faß.de"), Ok("xn--fa-hia.de".to_string()));
/// assert_eq!(to_ascii("EXAMPLE.com"), Ok("example.com".to_string()));
///
/// assert_eq!(to_ascii("a..b"), Err(Uts46Error::DnsLength));
/// assert_eq!(to_ascii("example."), Err(Uts46Error::DnsLength));
/// assert_eq!(to_ascii("-a.example"), Err(Uts46Error::Processing));
/// ```
///
/// # Errors
///
/// [`Uts46Error::Processing`], or else [`Uts46Error::DnsLength`]. A label
/// above one of the
/// [two limits of the `idna` crate](self#two-length-limits-that-are-not-in-uts-46)
/// is a processing error and not a length error.
pub fn to_ascii(name: &str) -> Result<String, Uts46Error> {
    ascii_of(name.as_bytes())
}

/// ToASCII for input that may not be UTF-8.
///
/// Well-formed input gives exactly what [`to_ascii`] gives. Ill-formed input
/// is an error.
///
/// ```
/// use confusable_domains::uts46::{to_ascii_bytes, Uts46Error};
///
/// assert_eq!(to_ascii_bytes("faß.de".as_bytes()), Ok("xn--fa-hia.de".to_string()));
/// assert_eq!(
///     to_ascii_bytes(b"caf\xE9.example"),
///     Err(Uts46Error::IllFormedUtf8 { valid_up_to: 3 })
/// );
/// ```
///
/// # Errors
///
/// [`Uts46Error::IllFormedUtf8`], or else what [`to_ascii`] gives.
pub fn to_ascii_bytes(name: &[u8]) -> Result<String, Uts46Error> {
    match ill_formed(name) {
        Some(error) => Err(error),
        None => ascii_of(name),
    }
}

/// The error for `name` if it is not well-formed UTF-8.
fn ill_formed(name: &[u8]) -> Option<Uts46Error> {
    std::str::from_utf8(name)
        .err()
        .map(|error| Uts46Error::IllFormedUtf8 {
            valid_up_to: error.valid_up_to(),
        })
}

/// ToUnicode. `ill_formed` is the error already found in the bytes, if any;
/// it takes precedence over what the processing reports.
fn unicode_of(name: &[u8], ill_formed: Option<Uts46Error>) -> (String, Result<(), Uts46Error>) {
    let (unicode, processed) = Uts46::new().to_unicode(name, AsciiDenyList::STD3, Hyphens::Check);
    let mut unicode = unicode.into_owned();
    if processed.is_err() {
        unicode = display_decoded_labels(name, unicode);
    }
    let result = if let Some(error) = ill_formed {
        Err(error)
    } else if processed.is_err() {
        Err(Uts46Error::Processing)
    } else if has_empty_label(&unicode) {
        Err(Uts46Error::EmptyLabel)
    } else {
        Ok(())
    };
    (unicode, result)
}

/// UTS #46 section 4, step 4: validate the decoded label, don't map it
/// again. On error `idna` can show the result of that second mapping or
/// keep an `xn--` label whose payload decodes to ASCII or to nothing.
/// Correct only the display; the original error still takes precedence.
fn display_decoded_labels(name: &[u8], shown: String) -> String {
    // Mapping can produce both the prefix and the label separators. For
    // ASCII the only mapping needed is case, handled when decoding below.
    let mut source = String::from_utf8_lossy(name);
    if !source.is_ascii() {
        let mapper = icu_normalizer::uts46::Uts46MapperBorrowed::new();
        source = mapper
            .map_normalize(source.chars())
            .collect::<String>()
            .into();
    }

    // Copy unchanged spans only when a label needs correction. In particular
    // don't shift the rest of a long name once for each invalid label.
    let mut corrected = String::new();
    let mut copied = 0;
    let mut start = 0;
    for (label, marked) in source.split('.').zip(shown.split('.')) {
        let end = start + marked.len();
        if let Some(decoded) = decoded_error_label(label, marked) {
            corrected.push_str(&shown[copied..start]);
            corrected.extend(decoded);
            copied = end;
        }
        start = end + 1;
    }
    if copied == 0 {
        return shown;
    }
    corrected.push_str(&shown[copied..]);
    corrected
}

/// A replacement for a marked label, if decoding changes what is shown.
fn decoded_error_label(label: &str, marked: &str) -> Option<Vec<char>> {
    if !label.get(..4)?.eq_ignore_ascii_case("xn--") || !marked.contains('\u{FFFD}') {
        return None;
    }
    let payload = &label[4..];
    // Keep the same bound on quadratic work as `idna`, even on error.
    if payload.len() > 2000 {
        return None;
    }
    let mut decoded = idna::punycode::decode(payload)?;
    if decoded.len() == marked.chars().count() {
        // Keep the crate's markers. Where it substituted a mapped character
        // instead, mark the invalid character at that position as well.
        let mut changed = false;
        for (c, shown) in decoded.iter_mut().zip(marked.chars()) {
            *c = c.to_ascii_lowercase();
            if *c != shown {
                *c = '\u{FFFD}';
                changed |= shown != '\u{FFFD}';
            }
        }
        return changed.then_some(decoded);
    }

    // There is no positional correspondence after composition, expansion,
    // or rejection of an ASCII-only decode. Show the decoded sequence,
    // marking forbidden ASCII and characters that would map or disappear.
    let mapper = icu_normalizer::uts46::Uts46MapperBorrowed::new();
    for c in &mut decoded {
        *c = c.to_ascii_lowercase();
        let allowed = if c.is_ascii() {
            c.is_ascii_alphanumeric() || *c == '-'
        } else {
            mapper.normalize_validate(std::iter::once(*c)).eq([*c])
        };
        if !allowed {
            *c = '\u{FFFD}';
        }
    }
    Some(decoded)
}

/// ToASCII for bytes that the caller knows to be well-formed, or leaves to
/// the processing to reject.
fn ascii_of(name: &[u8]) -> Result<String, Uts46Error> {
    // The length rules are checked here and not by passing
    // `DnsLength::Verify`, so that a length error can be told apart from
    // every other error. The check is the function that option runs.
    let ascii = Uts46::new()
        .to_ascii(name, AsciiDenyList::STD3, Hyphens::Check, DnsLength::Ignore)
        .map_err(|_| Uts46Error::Processing)?;
    // `verify_dns_length` expects ASCII. ToASCII gives nothing else, and
    // this keeps that from being an assumption.
    if !ascii.is_ascii() {
        return Err(Uts46Error::Processing);
    }
    // `false`: a trailing dot is not allowed.
    if !verify_dns_length(&ascii, false) {
        return Err(Uts46Error::DnsLength);
    }
    Ok(ascii.into_owned())
}

/// The empty-label rule of ToUnicode: whether `name` is empty or has an
/// empty label other than a single root label at the end.
fn has_empty_label(name: &str) -> bool {
    let without_root = name.strip_suffix('.').unwrap_or(name);
    without_root.is_empty() || without_root.split('.').any(str::is_empty)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Where a comment gives a line number, the input and what is expected of
    // it are that line of IdnaTestV2.txt 17.0.0, the UTS #46 test file.

    fn unicode(name: &str) -> (String, Result<(), Uts46Error>) {
        let (text, result) = to_unicode(name);
        // The byte entry point agrees with the `str` one on every
        // well-formed input.
        assert_eq!(
            to_unicode_bytes(name.as_bytes()),
            (text.clone(), result),
            "{name:?}"
        );
        (text, result)
    }

    fn ascii(name: &str) -> Result<String, Uts46Error> {
        let result = to_ascii(name);
        assert_eq!(to_ascii_bytes(name.as_bytes()), result, "{name:?}");
        result
    }

    fn accepted(text: &str) -> (String, Result<(), Uts46Error>) {
        (text.to_string(), Ok(()))
    }

    fn rejected(text: &str, error: Uts46Error) -> (String, Result<(), Uts46Error>) {
        (text.to_string(), Err(error))
    }

    // The settings are stricter than those of the URL Standard.

    #[test]
    fn names_the_url_standard_accepts_as_hosts_are_errors_here() {
        // The host parser of the WHATWG URL Standard runs UTS #46 without
        // the STD3 ASCII rules and without the hyphen checks, so it accepts
        // each of these. Here both operations reject them.
        for name in [
            "a_b.example",
            "_dmarc.example.com",
            "ab--cd.example",
            "r3---sn-apo3qvuoxuxbt-j5pe.example",
            "-leading.example",
            "trailing-.example",
        ] {
            assert_eq!(unicode(name).1, Err(Uts46Error::Processing), "{name:?}");
            assert_eq!(ascii(name), Err(Uts46Error::Processing), "{name:?}");
        }
        // It does not verify DNS lengths either. ToUnicode has no such check
        // and ToASCII, here, has it.
        let long_label = format!("{}.example", "a".repeat(64));
        for name in ["example.com.", long_label.as_str()] {
            assert_eq!(unicode(name), accepted(name), "{name:?}");
            assert_eq!(ascii(name), Err(Uts46Error::DnsLength), "{name:?}");
        }
        // What both refuse: a space is a forbidden character there too.
        assert_eq!(ascii("a b.example"), Err(Uts46Error::Processing));
    }

    // The empty-label rule.

    #[test]
    fn the_rule_itself() {
        for name in [
            "", ".", "..", "...", ".a", "a..", "a..b", ".a.", "a.b..", "..a",
        ] {
            assert!(has_empty_label(name), "{name:?}");
        }
        for name in ["a", "a.", "a.b", "a.b.", "-", "\u{FFFD}", " "] {
            assert!(!has_empty_label(name), "{name:?}");
        }
    }

    #[test]
    fn an_empty_name_is_an_empty_label() {
        // Line 204.
        assert_eq!(unicode(""), rejected("", Uts46Error::EmptyLabel));
    }

    #[test]
    fn a_dot_alone_is_an_empty_label_before_the_root() {
        // Line 206, and line 205 with the ideographic full stop.
        assert_eq!(unicode("."), rejected(".", Uts46Error::EmptyLabel));
        assert_eq!(unicode("\u{3002}"), rejected(".", Uts46Error::EmptyLabel));
    }

    #[test]
    fn an_empty_label_inside_a_name_is_an_error() {
        // Lines 410 and 537.
        assert_eq!(unicode("a..c"), rejected("a..c", Uts46Error::EmptyLabel));
        assert_eq!(unicode("a..b"), rejected("a..b", Uts46Error::EmptyLabel));
        // Lines 535 and 536: the dots come from mapping.
        assert_eq!(
            unicode("a\u{3002}\u{3002}b"),
            rejected("a..b", Uts46Error::EmptyLabel)
        );
        assert_eq!(
            unicode("A\u{3002}\u{3002}B"),
            rejected("a..b", Uts46Error::EmptyLabel)
        );
    }

    #[test]
    fn an_empty_first_label_is_an_error() {
        assert_eq!(unicode(".a"), rejected(".a", Uts46Error::EmptyLabel));
        assert_eq!(unicode("..a"), rejected("..a", Uts46Error::EmptyLabel));
    }

    #[test]
    fn a_label_that_mapping_empties_is_an_error() {
        // Line 416: U+00AD SOFT HYPHEN is removed by the mapping, which
        // leaves nothing between the two dots.
        assert_eq!(
            unicode("\u{E4}.\u{AD}.c"),
            rejected("\u{E4}..c", Uts46Error::EmptyLabel)
        );
    }

    #[test]
    fn the_rule_looks_at_the_result_not_at_the_input() {
        // Nothing in the input is empty, and nothing in the result is.
        assert_eq!(unicode("a.b"), accepted("a.b"));
        // A soft hyphen inside a label leaves a label behind.
        assert_eq!(unicode("a\u{AD}.b"), accepted("a.b"));
    }

    #[test]
    fn a_processing_error_is_reported_before_an_empty_label() {
        // Line 550: "xn--" decodes to nothing. The file lists P4 and X4_2.
        assert_eq!(unicode("xn--").1, Err(Uts46Error::Processing));
        // An empty label and a character STD3 does not allow.
        assert_eq!(unicode("a..b_").1, Err(Uts46Error::Processing));
        // Line 402: an empty label and misplaced hyphens.
        assert_eq!(unicode("a.b..-q--a-.e").1, Err(Uts46Error::Processing));
    }

    #[test]
    fn to_unicode_shows_decoded_labels_even_when_validation_fails() {
        for (name, shown) in [
            // ASCII-only and empty decodes still fail processing.
            ("xn--", ""),
            ("xn--ASCII-", "ascii"),
            ("XN--A_B-.xn--.ORG", "a\u{FFFD}b..org"),
            // Mapping can create the prefix and change the separators.
            ("a。ＸＮ－－abc-。B", "a.abc.b"),
            // Decoded text is checked for NFC, not converted to NFC.
            ("xn--u-ccb", "u\u{0308}"),
            // U+1F104 would expand to "3," if mapped a second time.
            ("xn--x07h", "\u{FFFD}"),
            // Both Georgian capitals are invalid, not just the first.
            ("xn--gnd9b297j", "\u{FFFD}\u{2B23}\u{FFFD}"),
        ] {
            assert_eq!(
                unicode(name),
                rejected(shown, Uts46Error::Processing),
                "{name:?}"
            );
        }
    }

    #[test]
    fn the_empty_label_error_leaves_the_string_unmarked() {
        let (text, result) = unicode("A..B");
        assert_eq!(result, Err(Uts46Error::EmptyLabel));
        assert_eq!(text, "a..b");
        assert!(!text.contains('\u{FFFD}'));
        // A processing error is marked.
        let (text, result) = unicode("a_b");
        assert_eq!(result, Err(Uts46Error::Processing));
        assert!(text.contains('\u{FFFD}'));
    }

    // A trailing root label.

    #[test]
    fn to_unicode_keeps_one_trailing_dot() {
        assert_eq!(unicode("example."), accepted("example."));
        assert_eq!(unicode("a.b."), accepted("a.b."));
        assert_eq!(unicode("EXAMPLE\u{3002}"), accepted("example."));
        assert_eq!(unicode("xn--bcher-kva."), accepted("b\u{FC}cher."));
    }

    #[test]
    fn to_unicode_rejects_more_than_one_trailing_dot() {
        assert_eq!(unicode("a.."), rejected("a..", Uts46Error::EmptyLabel));
        assert_eq!(unicode("a..."), rejected("a...", Uts46Error::EmptyLabel));
        assert_eq!(unicode(".."), rejected("..", Uts46Error::EmptyLabel));
    }

    #[test]
    fn to_ascii_rejects_a_trailing_dot() {
        assert_eq!(ascii("example"), Ok("example".to_string()));
        assert_eq!(ascii("example."), Err(Uts46Error::DnsLength));
        assert_eq!(ascii("a.b."), Err(Uts46Error::DnsLength));
        assert_eq!(ascii("xn--bcher-kva."), Err(Uts46Error::DnsLength));
        assert_eq!(ascii("EXAMPLE\u{3002}"), Err(Uts46Error::DnsLength));
    }

    // DNS lengths in ToASCII.

    #[test]
    fn to_ascii_rejects_empty_names_and_empty_labels() {
        // Lines 204 to 206, 410 and 416.
        for name in ["", ".", "\u{3002}", "a..c", "\u{E4}.\u{AD}.c", ".a", "a.."] {
            assert_eq!(ascii(name), Err(Uts46Error::DnsLength), "{name:?}");
        }
    }

    #[test]
    fn to_ascii_limits_a_label_to_63_bytes() {
        let longest = "a".repeat(63);
        assert_eq!(ascii(&longest), Ok(longest.clone()));
        assert_eq!(ascii(&"a".repeat(64)), Err(Uts46Error::DnsLength));
        assert_eq!(
            ascii(&format!("b.{}.c", "a".repeat(64))),
            Err(Uts46Error::DnsLength)
        );
    }

    #[test]
    fn to_ascii_measures_the_ascii_form_of_a_label() {
        // 58 characters, which are 59 bytes of UTF-8, and 65 bytes as an
        // A-label: "xn--", the 57 letters, a hyphen and three digits.
        let label = format!("{}\u{FC}", "a".repeat(57));
        assert_eq!(ascii(&label), Err(Uts46Error::DnsLength));
        // Two letters fewer and it fits exactly.
        let label = format!("{}\u{FC}", "a".repeat(55));
        let encoded = ascii(&label).expect("a label of 63 bytes");
        assert_eq!(encoded.len(), 63);
        assert!(encoded.starts_with("xn--aaaa"));
    }

    #[test]
    fn to_ascii_limits_a_name_to_253_bytes() {
        let label = "a".repeat(63);
        let longest = format!("{label}.{label}.{label}.{}", "a".repeat(61));
        assert_eq!(longest.len(), 253);
        assert_eq!(ascii(&longest), Ok(longest.clone()));
        let too_long = format!("{label}.{label}.{label}.{}", "a".repeat(62));
        assert_eq!(too_long.len(), 254);
        assert_eq!(ascii(&too_long), Err(Uts46Error::DnsLength));
    }

    #[test]
    fn to_unicode_does_not_check_dns_lengths() {
        let label = "a".repeat(64);
        assert_eq!(unicode(&label), accepted(&label));
        let name = format!("{label}.{label}.{label}.{label}.{label}");
        assert_eq!(unicode(&name), accepted(&name));
        // A label of ASCII alone has no limit at all.
        let label = "a".repeat(5000);
        assert_eq!(unicode(&label), accepted(&label));
    }

    // The two limits of the `idna` crate. If a test here fails after that
    // crate has changed, the documentation of this module is out of date.

    #[test]
    fn a_label_with_a_non_ascii_character_may_have_1000_characters() {
        for label in [
            "\u{5D0}".repeat(1000),
            "\u{FC}".repeat(1000),
            format!("{}\u{FC}", "a".repeat(999)),
        ] {
            assert_eq!(label.chars().count(), 1000);
            assert_eq!(unicode(&label), accepted(&label));
            // ToASCII gets as far as the DNS length check.
            assert_eq!(ascii(&label), Err(Uts46Error::DnsLength));
        }
        for label in [
            "\u{5D0}".repeat(1001),
            "\u{FC}".repeat(1001),
            format!("{}\u{FC}", "a".repeat(1000)),
        ] {
            assert_eq!(label.chars().count(), 1001);
            assert_eq!(unicode(&label).1, Err(Uts46Error::Processing));
            assert_eq!(ascii(&label), Err(Uts46Error::Processing));
            // In a name, the label is what counts.
            let name = format!("a.{label}.b");
            assert_eq!(unicode(&name).1, Err(Uts46Error::Processing));
        }
        // The characters are counted after mapping. Upper case becomes
        // lower case one for one, so this is 1,001 too.
        let mapped = format!("{}\u{FC}", "A".repeat(1000));
        assert_eq!(unicode(&mapped).1, Err(Uts46Error::Processing));
        // SOFT HYPHEN is mapped to nothing: 1,001 characters as written and
        // 1,000 once mapped, which is within the limit.
        let shorter = format!("{}\u{AD}", "\u{FC}".repeat(1000));
        assert_eq!(shorter.chars().count(), 1001);
        assert_eq!(unicode(&shorter), accepted(&"\u{FC}".repeat(1000)));
        // VULGAR FRACTION ONE HALF is mapped to three characters: 1,000
        // characters as written and 1,002 once mapped, which is above it.
        // With two letters fewer it is 1,000 once mapped.
        let longer = format!("{}\u{BD}", "\u{FC}".repeat(999));
        assert_eq!(longer.chars().count(), 1000);
        assert_eq!(unicode(&longer).1, Err(Uts46Error::Processing));
        let (text, result) = unicode(&format!("{}\u{BD}", "\u{FC}".repeat(997)));
        assert_eq!(result, Ok(()));
        assert_eq!(text.chars().count(), 1000);
        assert!(text.ends_with("1\u{2044}2"), "the fraction is mapped");
    }

    #[test]
    fn an_xn_label_may_have_2000_bytes_after_the_prefix() {
        // Ideographs, U+4E00 and up, spread so that the Punycode form of
        // the first string is exactly 2,000 bytes and that of the second
        // 2,001. Both strings are well below 1,000 characters.
        let ideographs = |count: u32, step: u32| -> String {
            (0..count)
                .filter_map(|index| char::from_u32(0x4E00 + (index * step) % 0x5000))
                .collect()
        };
        let fits = ideographs(637, 97);
        let too_long = ideographs(708, 7);
        assert_eq!(fits.chars().count(), 637);
        assert_eq!(too_long.chars().count(), 708);
        let encoded_fits = idna::punycode::encode_str(&fits).expect("it encodes");
        let encoded_too_long = idna::punycode::encode_str(&too_long).expect("it encodes");
        assert_eq!(encoded_fits.len(), 2000);
        assert_eq!(encoded_too_long.len(), 2001);

        assert_eq!(unicode(&format!("xn--{encoded_fits}")), accepted(&fits));
        assert_eq!(
            unicode(&format!("xn--{encoded_too_long}")).1,
            Err(Uts46Error::Processing)
        );
        assert_eq!(
            ascii(&format!("xn--{encoded_too_long}")),
            Err(Uts46Error::Processing)
        );
        // The consequence the documentation names: the label itself is
        // accepted, and its own `xn--` form is not.
        assert_eq!(unicode(&too_long), accepted(&too_long));

        // The limit is on the bytes after the prefix, and the limit on what
        // a label decodes to holds as well: "0ca" and 999 times "a" decode
        // to 1,000 characters, and with one more "a" to 1,001.
        let (decoded, result) = unicode(&format!("xn--0ca{}", "a".repeat(999)));
        assert_eq!(result, Ok(()));
        assert_eq!(decoded.chars().count(), 1000);
        assert_eq!(
            unicode(&format!("xn--0ca{}", "a".repeat(1000))).1,
            Err(Uts46Error::Processing)
        );
    }

    #[test]
    fn a_processing_error_is_reported_before_a_length_error() {
        assert_eq!(
            ascii(&format!("{}_", "a".repeat(64))),
            Err(Uts46Error::Processing)
        );
        assert_eq!(ascii("a..b_"), Err(Uts46Error::Processing));
        assert_eq!(ascii("-a."), Err(Uts46Error::Processing));
    }

    // Ill-formed bytes.

    #[test]
    fn ill_formed_bytes_are_an_error_in_both_operations() {
        for (bytes, valid_up_to) in [
            // A byte that never occurs in UTF-8.
            (&b"a\xFFb"[..], 1),
            // A lead byte with nothing after it.
            (b"\xC3", 0),
            (b"example.\xE2\x82", 8),
            // A continuation byte with nothing before it.
            (b"\x80", 0),
            // Latin-1 where UTF-8 is expected.
            (b"caf\xE9.example", 3),
            // An overlong form of "/".
            (b"\xC0\xAF", 0),
            // A value above U+10FFFF.
            (b"\xF4\x90\x80\x80", 0),
            // The surrogate U+D900 in the UTF-8 bit layout. Line 548.
            (b"a\xED\xA4\x80z", 1),
            // A surrogate pair in the same layout, which is not UTF-8 either.
            (b"\xED\xA0\xBD\xED\xB8\x80", 0),
        ] {
            let ill_formed = Uts46Error::IllFormedUtf8 { valid_up_to };
            let (text, result) = to_unicode_bytes(bytes);
            assert_eq!(result, Err(ill_formed), "{bytes:?}");
            assert!(text.contains('\u{FFFD}'), "{bytes:?} gave {text:?}");
            assert_eq!(to_ascii_bytes(bytes), Err(ill_formed), "{bytes:?}");
        }
    }

    #[test]
    fn ill_formed_bytes_are_reported_before_every_other_error() {
        // An empty label as well.
        let ill_formed = Uts46Error::IllFormedUtf8 { valid_up_to: 3 };
        assert_eq!(to_unicode_bytes(b"a..\xFF").1, Err(ill_formed));
        assert_eq!(to_ascii_bytes(b"a..\xFF"), Err(ill_formed));
        // A disallowed character as well.
        let ill_formed = Uts46Error::IllFormedUtf8 { valid_up_to: 4 };
        assert_eq!(to_unicode_bytes(b"a_b.\xFF").1, Err(ill_formed));
        assert_eq!(to_ascii_bytes(b"a_b.\xFF"), Err(ill_formed));
        // A label that is too long as well.
        let mut bytes = "a".repeat(64).into_bytes();
        bytes.push(0xFF);
        let ill_formed = Uts46Error::IllFormedUtf8 { valid_up_to: 64 };
        assert_eq!(to_ascii_bytes(&bytes), Err(ill_formed));
    }

    #[test]
    fn the_string_for_ill_formed_bytes_is_the_string_for_the_lossy_text() {
        for bytes in [
            &b"a\xFFb"[..],
            b"\xC3",
            b"a\xED\xA4\x80z",
            b"\xC0\xAF",
            b"\xF4\x90\x80\x80",
            b"a..\xFF",
            b"caf\xE9.example",
            b"\xE2\x82.example",
            b"ex\xF0\x9F\x98.com",
            b"A\xFFB.C",
            b"xn--\xFF",
            b"a.\xFF.b",
        ] {
            let lossy = String::from_utf8_lossy(bytes);
            assert!(lossy.contains('\u{FFFD}'));
            assert_eq!(to_unicode_bytes(bytes).0, to_unicode(&lossy).0, "{bytes:?}");
        }
        // The surrogate of line 548 becomes three replacement characters,
        // one for each byte.
        assert_eq!(
            to_unicode_bytes(b"a\xED\xA4\x80z").0,
            "a\u{FFFD}\u{FFFD}\u{FFFD}z"
        );
    }

    #[test]
    fn well_formed_bytes_give_what_the_str_functions_give() {
        // The helpers `unicode` and `ascii` make this comparison on every
        // call in this module; these are a few more, of each outcome.
        for name in [
            "example.com",
            "Fa\u{DF}.de",
            "xn--fa-hia.de",
            "a..b",
            "a_b",
            "example.",
            "",
            "\u{1F600}.example",
        ] {
            assert_eq!(
                to_unicode_bytes(name.as_bytes()),
                to_unicode(name),
                "{name:?}"
            );
            assert_eq!(to_ascii_bytes(name.as_bytes()), to_ascii(name), "{name:?}");
        }
    }

    // The settings.

    #[test]
    fn processing_is_not_transitional() {
        // Lines 107 to 109: sharp s is kept, not turned into "ss".
        assert_eq!(unicode("fa\u{DF}.de"), accepted("fa\u{DF}.de"));
        assert_eq!(ascii("fa\u{DF}.de"), Ok("xn--fa-hia.de".to_string()));
        assert_eq!(unicode("Fa\u{DF}.de"), accepted("fa\u{DF}.de"));
        assert_eq!(unicode("xn--fa-hia.de"), accepted("fa\u{DF}.de"));
        assert_eq!(ascii("xn--fa-hia.de"), Ok("xn--fa-hia.de".to_string()));
        // Line 106.
        assert_eq!(unicode("fass.de"), accepted("fass.de"));
        assert_eq!(ascii("fass.de"), Ok("fass.de".to_string()));
    }

    #[test]
    fn names_are_mapped_before_they_are_checked() {
        // Upper case, full-width letters, a decomposed letter.
        assert_eq!(unicode("EXAMPLE.Com"), accepted("example.com"));
        assert_eq!(
            unicode("\u{FF41}\u{FF42}\u{FF43}.example"),
            accepted("abc.example")
        );
        assert_eq!(
            unicode("bu\u{308}cher.example"),
            accepted("b\u{FC}cher.example")
        );
        assert_eq!(
            ascii("Bu\u{308}cher.example"),
            Ok("xn--bcher-kva.example".to_string())
        );
        // The prefix of an A-label may be in upper case.
        assert_eq!(unicode("XN--FA-HIA.DE"), accepted("fa\u{DF}.de"));
        assert_eq!(ascii("XN--FA-HIA.DE"), Ok("xn--fa-hia.de".to_string()));
    }

    #[test]
    fn std3_rules_allow_only_letters_digits_and_hyphens_in_ascii() {
        // Line 543.
        assert_eq!(unicode("$").1, Err(Uts46Error::Processing));
        assert_eq!(ascii("$"), Err(Uts46Error::Processing));
        for name in ["a_b", "a b", "a/b", "a@b", "a:b", "\u{0}"] {
            assert_eq!(unicode(name).1, Err(Uts46Error::Processing), "{name:?}");
            assert_eq!(ascii(name), Err(Uts46Error::Processing), "{name:?}");
        }
        assert_eq!(ascii("a-b.0-9.z"), Ok("a-b.0-9.z".to_string()));
    }

    #[test]
    fn hyphens_are_checked() {
        for name in ["-a", "a-", "-", "ab--c", "a.-b.c"] {
            assert_eq!(unicode(name).1, Err(Uts46Error::Processing), "{name:?}");
            assert_eq!(ascii(name), Err(Uts46Error::Processing), "{name:?}");
        }
        // Hyphens in the third and fourth positions are those of a valid
        // A-label, or an error.
        assert_eq!(ascii("xn--bcher-kva"), Ok("xn--bcher-kva".to_string()));
        // Line 551: not Punycode.
        assert_eq!(unicode("xn---").1, Err(Uts46Error::Processing));
        assert_eq!(ascii("xn---"), Err(Uts46Error::Processing));
    }

    #[test]
    fn the_bidi_rule_is_checked() {
        // Line 113: a left-to-right letter and a Hebrew letter in one label.
        assert_eq!(unicode("\u{E0}\u{5D0}").1, Err(Uts46Error::Processing));
        assert_eq!(ascii("\u{E0}\u{5D0}"), Err(Uts46Error::Processing));
        // Line 123: each label on its own satisfies the rule.
        assert_eq!(
            unicode("\u{E0}.\u{5D0}\u{308}"),
            accepted("\u{E0}.\u{5D0}\u{308}")
        );
        assert_eq!(
            ascii("\u{E0}.\u{5D0}\u{308}"),
            Ok("xn--0ca.xn--ssa73l".to_string())
        );
    }

    #[test]
    fn the_joiner_rules_are_checked() {
        // A zero width non-joiner with nothing to join.
        assert_eq!(unicode("\u{200C}").1, Err(Uts46Error::Processing));
        assert_eq!(ascii("a\u{200C}b"), Err(Uts46Error::Processing));
        // After a virama it is allowed (RFC 5892 appendix A.1).
        assert_eq!(
            unicode("\u{915}\u{94D}\u{200C}\u{937}"),
            accepted("\u{915}\u{94D}\u{200C}\u{937}")
        );
    }

    #[test]
    fn to_ascii_of_its_own_result_changes_nothing() {
        for name in [
            "Fa\u{DF}.de",
            "EXAMPLE.Com",
            "bu\u{308}cher.example",
            "\u{3C2}.gr",
            "0.0.0.0",
        ] {
            let once = ascii(name).expect("the name converts");
            assert!(once.is_ascii());
            assert_eq!(once, once.to_ascii_lowercase());
            assert_eq!(ascii(&once), Ok(once.clone()), "{name:?}");
        }
    }

    #[test]
    fn errors_have_messages() {
        for (error, message) in [
            (
                Uts46Error::IllFormedUtf8 { valid_up_to: 3 },
                "the name is not well-formed UTF-8 after the first 3 bytes",
            ),
            (Uts46Error::Processing, "the name fails UTS #46 processing"),
            (
                Uts46Error::EmptyLabel,
                "the name is empty or has an empty label",
            ),
            (
                Uts46Error::DnsLength,
                "the ASCII form of the name is empty, has an empty or too long label, \
                 is too long, or ends with a dot",
            ),
        ] {
            assert_eq!(error.to_string(), message);
            let as_error: &dyn std::error::Error = &error;
            assert!(as_error.source().is_none());
        }
    }
}
