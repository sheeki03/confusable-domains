// SPDX-License-Identifier: AGPL-3.0-only

//! Strict IDNA2008 validation (RFC 5890 to RFC 5893), with no mapping.
//!
//! [`validate`] answers one question: is this string, exactly as it is
//! written, a domain name that IDNA2008 allows? Nothing is repaired on the
//! way. Upper case is not turned into lower case, a full-width letter is
//! not turned into a plain one, and text that is not in Normalization Form
//! C is not normalised: each of these is an error. For the lenient reading
//! of a name, which maps first and validates afterwards, see
//! [`crate::uts46`].
//!
//! ```
//! use confusable_domains::idna2008::{validate, Idna2008Error};
//!
//! let name = validate("b\u{FC}cher.example").unwrap();
//! assert_eq!(name.unicode(), "b\u{FC}cher.example");
//! assert_eq!(name.ascii(), "xn--bcher-kva.example");
//!
//! // The form for the DNS is accepted too, and gives the same result.
//! assert_eq!(validate("xn--bcher-kva.example"), Ok(name));
//!
//! // No mapping: an upper-case letter is a DISALLOWED character.
//! assert_eq!(
//!     validate("B\u{FC}cher.example"),
//!     Err(Idna2008Error::Disallowed { label: 0, code_point: 'B' })
//! );
//! ```
//!
//! # The profile
//!
//! IDNA2008 has two sets of tests. RFC 5891 section 4 is for whoever puts
//! a name into a zone, and section 5 is for whoever looks a name up; the
//! second set is more permissive and leaves several tests optional. This
//! module applies the first set, the strict one, with every test on:
//!
//! - the label validation of RFC 5891 section 4.2, including the hyphen
//!   restrictions of section 4.2.3.1;
//! - the categories of RFC 5892, with all nine contextual rules of its
//!   appendix A, for the CONTEXTO characters as well as the CONTEXTJ ones;
//! - the Bidi rule of RFC 5893, across the whole name;
//! - the length limits of the DNS.
//!
//! A name is split into labels at U+002E FULL STOP and at nothing else. An
//! ideographic full stop is a DISALLOWED character inside a label.
//!
//! Three decisions go beyond what the RFCs state for a single label. They
//! follow from the two properties above, validating a whole name and
//! mapping nothing:
//!
//! - **Upper-case ASCII is rejected**, in every kind of label. The DNS
//!   matches ASCII letters without regard to case, and RFC 5890 lets an
//!   LDH label hold upper-case letters. But RFC 5892 has them as
//!   DISALLOWED, RFC 5891 section 4.2.1 requires an A-label to be in lower
//!   case, and accepting `Example.com` would mean returning either a name
//!   that was not the input or an ASCII form that is not canonical. A
//!   valid name has one spelling in each form.
//! - **A dot at the end is rejected.** The root label that a trailing dot
//!   stands for is not an IDNA label, and the name without it is the one
//!   to validate.
//! - **An empty name and an empty label are rejected.**
//!
//! # The kinds of label
//!
//! RFC 5890 section 2.3.2.1: "For IDNA-aware applications, the three types
//! of valid labels are "A-labels", "U-labels", and "NR-LDH labels"". A
//! valid name may mix them.
//!
//! - A label with a character outside ASCII must be a **U-label**: it
//!   passes every rule below, and its `xn--` form is at most 63 bytes.
//! - An ASCII label that begins with `xn--`, in either case, must be an
//!   **A-label**: it decodes with Punycode, what it decodes to is a
//!   U-label, and encoding that U-label gives the label back exactly. So
//!   `xn--bcher-kva` is valid, and `XN--BCHER-KVA`, `xn--bcher-kvA` and
//!   `xn--abc-`, which decodes to plain `abc`, are not.
//! - Any other ASCII label must be an **NR-LDH label**: lower-case
//!   letters, digits and hyphens, with no hyphen first or last and without
//!   hyphens in both the third and fourth positions. A label such as
//!   `ab--c` is reserved (RFC 5890 section 2.3.1) and is rejected.
//!
//! # The order of the checks
//!
//! The error returned is the first that this sequence finds. The checks on
//! a label follow the order of RFC 5891 section 4.
//!
//! 1. [`validate_bytes`] only: the input is well-formed UTF-8.
//! 2. The name is not empty.
//! 3. The name has at most 253 characters, not counting one dot at the
//!    end. A longer one is [`Idna2008Error::NameTooLong`] whatever else is
//!    wrong with it, because its ASCII form has at least one byte for each
//!    character; see [the last section](self#cost).
//! 4. Each label, from left to right:
//!    1. it is not empty, and it is not the root label;
//!    2. if it is ASCII and begins with `xn--`, in either case: it
//!       decodes, and to something with a non-ASCII character. From here
//!       on the checks are made on what it decodes to;
//!    3. it is in Normalization Form C (section 4.1);
//!    4. no character is DISALLOWED or UNASSIGNED (section 4.2.2), the
//!       first such character being the one reported;
//!    5. the hyphen restrictions (section 4.2.3.1): not in the third and
//!       fourth positions, not first, not last;
//!    6. it does not begin with a combining mark (section 4.2.3.2);
//!    7. each CONTEXTJ and CONTEXTO character satisfies its rule (section
//!       4.2.3.3), the first that does not being the one reported;
//!    8. its ASCII form is at most 63 bytes (sections 4.2.4 and 4.4);
//!    9. if it was decoded in step 2: it is the A-label of what it decodes
//!       to, byte for byte (section 4.2.1).
//! 5. The Bidi rule (section 4.2.3.4 and RFC 5893), for every label from
//!    left to right, if any label has a character of Bidi_Class R, AL or
//!    AN.
//! 6. The ASCII form of the name is at most 253 bytes.
//!
//! # What is not checked
//!
//! - **Registry restrictions.** RFC 5891 section 4.3 expects every zone to
//!   have a policy of its own on top of the protocol: which scripts it
//!   takes, which labels are too close to existing ones. A valid name here
//!   is one the protocol allows, not one any given registry would accept.
//! - **Whether the name exists** or is delegated. Nothing is looked up.
//! - **What the name looks like.** That is what [`crate::skeleton`] is for.
//!   A valid name can still be a look-alike of another.
//!
//! # Data
//!
//! The category of every character comes from a [`Dataset`]: the one
//! compiled into the crate for [`validate`] and [`validate_bytes`], the one
//! passed in for [`validate_with`]. Everything else, which is
//! normalisation, General_Category, Canonical_Combining_Class,
//! Joining_Type, Script and Bidi_Class, comes from ICU4X and is Unicode
//! 17.0.0. With a dataset made from another Unicode version, the result
//! mixes the two versions.
//!
//! One rule does not rest on the dataset. Of ASCII, a label can hold the
//! lower-case letters, the digits and the hyphen, and no other character,
//! whatever category a dataset gives it. Those 37 characters are the LDH
//! category of RFC 5892 section 2.5, which is the same for every Unicode
//! version, and the dataset compiled into the crate agrees with it. A
//! dataset can refuse one of the 37, and cannot allow a 38th. So the ASCII
//! form of a valid name is made of letters, digits, hyphens and dots with
//! any dataset.
//!
//! # Cost
//!
//! The work one call does is bounded whatever the input. A name with more
//! than 253 characters before a final dot is rejected once that is known,
//! which takes a look at the last character and a count up to the 254th. So
//! every other check runs on at most 254 characters, which is at most 1,013
//! bytes. [`validate_bytes`] first reads its whole input once to see that
//! it is UTF-8.

use crate::dataset::Dataset;

mod alabel;
mod bidi;
mod category;
mod context;
mod error;
mod label;
mod length;
mod normalization;
mod syntax;

#[cfg(test)]
mod tests;

pub use error::{BidiCondition, Idna2008Error};
pub use length::{MAX_LABEL_LEN, MAX_NAME_LEN};

/// A name that has passed strict IDNA2008 validation, in its two forms.
///
/// The two forms have the same labels in the same order. They are equal
/// when every label is ASCII.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ValidName {
    ascii: String,
    unicode: String,
}

impl ValidName {
    /// The name in the form the DNS holds: every label is an A-label or an
    /// NR-LDH label.
    ///
    /// It is lower-case ASCII made of letters, digits, hyphens and dots, at
    /// most [`MAX_NAME_LEN`] bytes long with labels of at most
    /// [`MAX_LABEL_LEN`] bytes, and it has no dot at the end. That holds
    /// for a name validated with any dataset: the validator checks it
    /// itself. If the input was already in this form, this is the input.
    pub fn ascii(&self) -> &str {
        &self.ascii
    }

    /// The name in the form people read: every label is a U-label or an
    /// NR-LDH label.
    ///
    /// It is in Normalization Form C. If the input had no `xn--` label,
    /// this is the input.
    pub fn unicode(&self) -> &str {
        &self.unicode
    }
}

/// Validates `name` under strict IDNA2008, with the dataset compiled into
/// the crate.
///
/// The [module documentation](self) says what is checked and in which
/// order. The name may be given in either form, or with some labels in one
/// and some in the other.
///
/// ```
/// use confusable_domains::idna2008::{validate, BidiCondition, Idna2008Error};
///
/// // U+00DF and U+03C2 are valid in IDNA2008 as they are.
/// assert_eq!(validate("fa\u{DF}.de").unwrap().ascii(), "xn--fa-hia.de");
///
/// assert_eq!(validate("example."), Err(Idna2008Error::RootLabel));
/// assert_eq!(validate("-a.example"), Err(Idna2008Error::LeadingHyphen { label: 0 }));
/// // An A-label must be in lower case.
/// assert_eq!(
///     validate("xn--bcher-KVA.example"),
///     Err(Idna2008Error::ALabelNotCanonical { label: 0 })
/// );
/// // A label that begins with a digit, in a name with a Hebrew label.
/// assert_eq!(
///     validate("\u{5D0}.1a"),
///     Err(Idna2008Error::Bidi {
///         label: 1,
///         condition: BidiCondition::FirstCharacter,
///         code_point: '1',
///     })
/// );
/// ```
///
/// # Errors
///
/// The [`Idna2008Error`] for the first rule the name breaks.
pub fn validate(name: &str) -> Result<ValidName, Idna2008Error> {
    validate_with(Dataset::embedded(), name)
}

/// Validates `name` under strict IDNA2008, taking the category of each
/// character from `dataset`.
///
/// This is [`validate`] for a dataset other than the one compiled into the
/// crate, for example a newer one that was loaded with
/// [`Dataset::from_verified`].
///
/// The dataset decides the category of every character outside ASCII. In
/// ASCII it can refuse a character and cannot allow one: only lower-case
/// letters, digits and the hyphen can be in a label, as RFC 5892 section
/// 2.5 has it for every Unicode version.
///
/// ```
/// use confusable_domains::dataset::Dataset;
/// use confusable_domains::idna2008::{validate, validate_with};
///
/// let name = "b\u{FC}cher.example";
/// assert_eq!(validate_with(Dataset::embedded(), name), validate(name));
/// ```
///
/// # Errors
///
/// The [`Idna2008Error`] for the first rule the name breaks.
pub fn validate_with(dataset: &Dataset, name: &str) -> Result<ValidName, Idna2008Error> {
    if name.is_empty() {
        return Err(Idna2008Error::EmptyName);
    }
    if length::has_too_many_characters(name) {
        return Err(Idna2008Error::NameTooLong);
    }

    // Splitting a string always gives at least one piece.
    let label_count = name.bytes().filter(|&byte| byte == b'.').count() + 1;
    let last = label_count - 1;
    let mut labels = Vec::with_capacity(label_count);
    for (index, text) in name.split('.').enumerate() {
        let in_root_position = index == last && last > 0;
        labels.push(label::validate(dataset, index, text, in_root_position)?);
    }

    bidi::check(labels.iter().map(|label| label.unicode.as_str()))?;

    let ascii_len: usize = labels.iter().map(|label| label.ascii.len()).sum::<usize>() + last;
    let mut ascii = String::with_capacity(ascii_len);
    for (index, label) in labels.iter().enumerate() {
        if index > 0 {
            ascii.push('.');
        }
        ascii.push_str(&label.ascii);
    }
    length::check_name(&ascii)?;

    let unicode_len: usize = labels
        .iter()
        .map(|label| label.unicode.len())
        .sum::<usize>()
        + last;
    let mut unicode = String::with_capacity(unicode_len);
    for (index, label) in labels.iter().enumerate() {
        if index > 0 {
            unicode.push('.');
        }
        unicode.push_str(&label.unicode);
    }

    Ok(ValidName { ascii, unicode })
}

/// Validates a name that may not be UTF-8.
///
/// Well-formed input gives exactly what [`validate`] gives for it.
/// Ill-formed input is an error; nothing is replaced or skipped.
///
/// ```
/// use confusable_domains::idna2008::{validate_bytes, Idna2008Error};
///
/// assert_eq!(
///     validate_bytes("b\u{FC}cher.example".as_bytes()).unwrap().ascii(),
///     "xn--bcher-kva.example"
/// );
/// assert_eq!(
///     validate_bytes(b"caf\xE9.example"),
///     Err(Idna2008Error::IllFormedUtf8 { valid_up_to: 3 })
/// );
/// ```
///
/// # Errors
///
/// [`Idna2008Error::IllFormedUtf8`], or else what [`validate`] gives.
pub fn validate_bytes(name: &[u8]) -> Result<ValidName, Idna2008Error> {
    match std::str::from_utf8(name) {
        Ok(name) => validate(name),
        Err(error) => Err(Idna2008Error::IllFormedUtf8 {
            valid_up_to: error.valid_up_to(),
        }),
    }
}
