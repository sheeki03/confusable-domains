// SPDX-License-Identifier: AGPL-3.0-only

//! The versioned dataset: parsing, lookups and signature verification.
//!
//! A [`Dataset`] holds the two tables the rest of the crate works from:
//!
//! - the confusables map of UTS #39 (`confusables.txt`): a character and the
//!   sequence it is confusable with, its *prototype*;
//! - the IDNA2008 derived property of RFC 5892 for every code point from
//!   U+0000 to U+10FFFF.
//!
//! Both come from one data file, whose header states the format version, the
//! dataset version and the Unicode version. `docs/dataset-format.md` in the
//! repository defines the file. The parser is strict: a file has exactly one
//! valid spelling, and anything else is rejected with a [`DatasetError`] that
//! names the reason.
//!
//! There are three ways to get a dataset:
//!
//! - [`Dataset::embedded`] is the dataset compiled into the crate.
//! - [`Dataset::from_verified`] checks a detached minisign signature over the
//!   data, then parses it.
//! - [`Dataset::from_unverified`] parses data without checking where it came
//!   from.
//!
//! ```
//! use confusable_domains::dataset::{Dataset, Idna2008Category};
//!
//! let dataset = Dataset::embedded();
//! assert_eq!(dataset.unicode_version(), "17.0.0");
//!
//! // CYRILLIC SMALL LETTER A is confusable with LATIN SMALL LETTER A.
//! assert_eq!(dataset.prototype('\u{430}'), Some("a"));
//! assert_eq!(dataset.prototype('a'), None);
//!
//! assert_eq!(dataset.idna2008_category(0x61), Idna2008Category::Pvalid);
//! assert_eq!(dataset.idna2008_category(0x41), Idna2008Category::Disallowed);
//! ```

use std::fmt;
use std::sync::OnceLock;

mod error;
mod parse;
mod signature;

pub use error::DatasetError;

/// The format version this crate reads.
pub const FORMAT_VERSION: u32 = 1;

/// The largest data file that is accepted, in bytes: 4 MiB.
///
/// A longer input is rejected with [`DatasetError::TooLarge`] before any
/// other work is done on it. The memory a [`Dataset`] uses is bounded by a
/// small multiple of this limit.
pub const MAX_DATA_LEN: usize = 4 * 1024 * 1024;

/// The largest number of characters in one prototype.
///
/// The format does not allow a longer target sequence, so replacing a
/// character by its prototype never turns one character into more than this
/// many.
pub const MAX_PROTOTYPE_CODE_POINTS: usize = 32;

/// The last code point.
const MAX_CODE_POINT: u32 = 0x10FFFF;

/// Ed25519 minisign public key for the dataset shipped with this crate.
///
/// This is a two-line `.pub` file, suitable for [`Dataset::from_verified`].
/// Trust in this copy of the key depends on trust in the crate itself.
pub const RELEASE_PUBLIC_KEY: &str = include_str!("../../release.pub");

const EMBEDDED_DATA: &[u8] = include_bytes!("../../data/confusable-domains-data-v1.txt");
const EMBEDDED_SIGNATURE: &str = include_str!("../../data/confusable-domains-data-v1.txt.minisig");

/// The dataset version of [`EMBEDDED_DATA`], which is the number in its
/// file name. `crate::versions` reports it without parsing the data, and a
/// unit test there holds it to what the header of the data says.
pub(crate) const EMBEDDED_DATASET_VERSION: u32 = 1;

/// The IDNA derived property value of a code point, as RFC 5892 defines it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Idna2008Category {
    /// PROTOCOL VALID: the code point may be used in a label.
    Pvalid,
    /// CONTEXTUAL RULE REQUIRED, for the join controls: allowed only where
    /// the rule for the code point is satisfied.
    ContextJ,
    /// CONTEXTUAL RULE REQUIRED, for other characters: allowed only where the
    /// rule for the code point is satisfied.
    ContextO,
    /// DISALLOWED: the code point must not be used in a label.
    Disallowed,
    /// UNASSIGNED: the code point is not assigned in this Unicode version.
    Unassigned,
}

impl Idna2008Category {
    /// The name used in `Idna2008.txt` and in the data file, for example
    /// `PVALID`.
    pub fn name(self) -> &'static str {
        match self {
            Idna2008Category::Pvalid => "PVALID",
            Idna2008Category::ContextJ => "CONTEXTJ",
            Idna2008Category::ContextO => "CONTEXTO",
            Idna2008Category::Disallowed => "DISALLOWED",
            Idna2008Category::Unassigned => "UNASSIGNED",
        }
    }

    /// The category with this name, if there is one. The name is case
    /// sensitive.
    pub fn from_name(name: &str) -> Option<Idna2008Category> {
        match name {
            "PVALID" => Some(Idna2008Category::Pvalid),
            "CONTEXTJ" => Some(Idna2008Category::ContextJ),
            "CONTEXTO" => Some(Idna2008Category::ContextO),
            "DISALLOWED" => Some(Idna2008Category::Disallowed),
            "UNASSIGNED" => Some(Idna2008Category::Unassigned),
            _ => None,
        }
    }
}

impl fmt::Display for Idna2008Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// One confusables mapping. Its target is the part of `Dataset::targets`
/// between the previous entry's `end` and its own.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MappingEntry {
    source: char,
    end: usize,
}

/// One range of the IDNA2008 table. It runs from `first` to the code point
/// before the next entry's `first`; the last entry runs to U+10FFFF.
#[derive(Debug, Clone, PartialEq, Eq)]
struct RangeEntry {
    first: u32,
    category: Idna2008Category,
}

/// A parsed dataset: the confusables map and the IDNA2008 table of one
/// Unicode version.
///
/// A `Dataset` is immutable. Lookups are binary searches and do not allocate.
#[derive(Clone, PartialEq, Eq)]
pub struct Dataset {
    format_version: u32,
    dataset_version: u32,
    unicode_version: String,
    /// Sorted by source, each source once.
    mappings: Vec<MappingEntry>,
    /// The targets of all mappings, one after the other.
    targets: String,
    /// Sorted by first code point; together they cover U+0000 to U+10FFFF.
    ranges: Vec<RangeEntry>,
}

impl Dataset {
    /// The dataset compiled into the crate.
    ///
    /// The signature is verified against [`RELEASE_PUBLIC_KEY`] and the data
    /// parsed once, on first use. This guards against accidental substitution
    /// of the data, not against modification of the crate and its key together.
    ///
    /// # Panics
    ///
    /// If the data compiled into this build is invalid or fails verification.
    pub fn embedded() -> &'static Dataset {
        static EMBEDDED: OnceLock<Dataset> = OnceLock::new();
        EMBEDDED.get_or_init(|| {
            Self::from_verified(EMBEDDED_DATA, EMBEDDED_SIGNATURE, RELEASE_PUBLIC_KEY)
                .expect("the embedded dataset must be signed and valid")
        })
    }

    /// Verifies a detached minisign signature over `data`, then parses
    /// `data`.
    ///
    /// `signature` is the text of a minisign signature file (`.minisig`).
    /// `public_key` is a minisign public key: either the base64 string alone
    /// or the two lines of a `.pub` file.
    ///
    /// The key and the signature must be Ed25519. Versions of minisign that
    /// create keys of another kind by default make an Ed25519 key when `-E`
    /// is given; a key or a signature of another kind is rejected here.
    ///
    /// The signature is checked before a single byte of `data` is parsed, so
    /// the parser only ever sees data the key holder signed. Only prehashed
    /// signatures, minisign's default, are accepted; a signature made in
    /// legacy mode is rejected even if it is otherwise valid. The signature
    /// covers the whole file, and so the three versions in its header.
    ///
    /// What is verified is the data, and the signature file's trusted
    /// comment. The first line of a signature file must begin with
    /// `untrusted comment: `; its text is not signed, can be changed without
    /// making the signature invalid, and is not used here. A signature file
    /// must have exactly four lines; anything after the fourth line is
    /// rejected as [`DatasetError::MalformedSignature`]. Public keys must
    /// carry the `Ed` algorithm header and a canonical, non-small-order
    /// Ed25519 point; non-canonical encodings (`y >= 2^255 - 19`) and
    /// small-order torsion keys are rejected as
    /// [`DatasetError::InvalidPublicKey`]. The comment line of a `.pub` file
    /// is not used either. A key's identifier is a label that whoever makes a
    /// key can choose, so a matching identifier proves nothing; only the
    /// signature check does.
    ///
    /// A valid signature shows that the key holder signed this file. It does
    /// not show that the file is the newest one: an older signed dataset
    /// verifies just as well. A caller that must not go back to an older
    /// dataset should compare [`Dataset::dataset_version`] with the lowest
    /// version it accepts.
    ///
    /// # Errors
    ///
    /// - [`DatasetError::TooLarge`] if `data` is longer than [`MAX_DATA_LEN`].
    /// - [`DatasetError::InvalidPublicKey`], [`DatasetError::MalformedSignature`]
    ///   or [`DatasetError::UnsupportedSignatureAlgorithm`] if the key or the
    ///   signature cannot be read.
    /// - [`DatasetError::KeyIdMismatch`] if the signature names another key.
    /// - [`DatasetError::LegacySignature`] if the signature is in legacy mode.
    /// - [`DatasetError::SignatureMismatch`] if the signature does not verify
    ///   for this data and this key.
    /// - Any parse error, if the signed data is not a valid dataset.
    pub fn from_verified(
        data: &[u8],
        signature: &str,
        public_key: &str,
    ) -> Result<Dataset, DatasetError> {
        check_len(data)?;
        signature::verify(data, signature, public_key)?;
        parse::parse(data)
    }

    /// Parses `data` without checking where it came from.
    ///
    /// **This does not authenticate the data.** Whoever supplied the bytes
    /// decides which characters count as confusable and which code points a
    /// label may contain. Use it only for data whose origin is already
    /// established some other way; otherwise use [`Dataset::from_verified`].
    ///
    /// # Errors
    ///
    /// [`DatasetError::TooLarge`] if `data` is longer than [`MAX_DATA_LEN`],
    /// and otherwise the variant that names the first rule the data breaks.
    pub fn from_unverified(data: &[u8]) -> Result<Dataset, DatasetError> {
        parse::parse(data)
    }

    /// The version of the file format the dataset was read from.
    pub fn format_version(&self) -> u32 {
        self.format_version
    }

    /// The revision of the dataset's content.
    pub fn dataset_version(&self) -> u32 {
        self.dataset_version
    }

    /// The Unicode version the dataset was derived from, for example
    /// `17.0.0`.
    pub fn unicode_version(&self) -> &str {
        &self.unicode_version
    }

    /// The prototype of `c`: the target sequence `confusables.txt` gives for
    /// it, or `None` if `c` has no mapping.
    ///
    /// The prototype is returned as the data has it. It is not normalised,
    /// and it has at most [`MAX_PROTOTYPE_CODE_POINTS`] characters.
    pub fn prototype(&self, c: char) -> Option<&str> {
        let index = self
            .mappings
            .binary_search_by_key(&c, |mapping| mapping.source)
            .ok()?;
        let end = self.mappings.get(index)?.end;
        let start = match index.checked_sub(1) {
            Some(previous) => self.mappings.get(previous)?.end,
            None => 0,
        };
        self.targets.get(start..end)
    }

    /// The IDNA2008 category of `code_point`.
    ///
    /// The function is total. Every code point from U+0000 to U+10FFFF has a
    /// category, surrogates included. A value above U+10FFFF is not a code
    /// point, and the answer for it is [`Idna2008Category::Disallowed`].
    pub fn idna2008_category(&self, code_point: u32) -> Idna2008Category {
        if code_point > MAX_CODE_POINT {
            return Idna2008Category::Disallowed;
        }
        // The first range starts at zero, so at least one range starts at or
        // before any code point.
        let after = self
            .ranges
            .partition_point(|range| range.first <= code_point);
        after
            .checked_sub(1)
            .and_then(|index| self.ranges.get(index))
            .map_or(Idna2008Category::Disallowed, |range| range.category)
    }

    /// The number of characters that have a prototype.
    pub fn mapping_count(&self) -> usize {
        self.mappings.len()
    }

    /// The number of ranges in the IDNA2008 table. Neighbouring ranges always
    /// differ in category.
    pub fn range_count(&self) -> usize {
        self.ranges.len()
    }
}

impl fmt::Debug for Dataset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dataset")
            .field("format_version", &self.format_version)
            .field("dataset_version", &self.dataset_version)
            .field("unicode_version", &self.unicode_version)
            .field("mappings", &self.mappings.len())
            .field("ranges", &self.ranges.len())
            .finish()
    }
}

/// Rejects data above the size limit.
fn check_len(data: &[u8]) -> Result<(), DatasetError> {
    if data.len() > MAX_DATA_LEN {
        return Err(DatasetError::TooLarge {
            len: data.len(),
            limit: MAX_DATA_LEN,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_dataset_parses() {
        let parsed = Dataset::from_unverified(EMBEDDED_DATA).unwrap();
        assert_eq!(parsed.format_version(), FORMAT_VERSION);
        assert_eq!(parsed.dataset_version(), 1);
        assert_eq!(parsed.unicode_version(), "17.0.0");
        assert_eq!(parsed.mapping_count(), 6565);
        assert_eq!(parsed.range_count(), 3066);
        assert!(EMBEDDED_DATA.len() <= MAX_DATA_LEN);
    }

    #[test]
    fn embedded_is_parsed_once_and_equals_a_fresh_parse() {
        let first = Dataset::embedded();
        let second = Dataset::embedded();
        assert!(std::ptr::eq(first, second));
        assert_eq!(*first, Dataset::from_unverified(EMBEDDED_DATA).unwrap());
    }

    #[test]
    fn embedded_prototypes() {
        let dataset = Dataset::embedded();
        // The example in UTS #39: LATIN SMALL LIGATURE OE.
        assert_eq!(dataset.prototype('\u{153}'), Some("oe"));
        assert_eq!(dataset.prototype('\u{430}'), Some("a"));
        // The first and the last mapping of the file.
        assert_eq!(dataset.prototype('"'), Some("''"));
        assert_eq!(dataset.prototype('\u{31E7C}'), Some("\u{7DC7}"));
        // DIGIT ZERO looks like LATIN CAPITAL LETTER O.
        assert_eq!(dataset.prototype('0'), Some("O"));
        // Characters without a mapping.
        for c in ['a', 'z', '-', '.', '\0', '\u{10FFFF}'] {
            assert_eq!(dataset.prototype(c), None, "{c:?}");
        }
    }

    #[test]
    fn every_embedded_prototype_is_within_the_limit() {
        let dataset = Dataset::embedded();
        let mut mapped = 0;
        let mut longest = 0;
        for c in '\0'..=char::MAX {
            if let Some(prototype) = dataset.prototype(c) {
                mapped += 1;
                let length = prototype.chars().count();
                assert!(length >= 1, "{c:?}");
                longest = longest.max(length);
                assert_ne!(prototype.chars().collect::<Vec<_>>(), [c]);
            }
        }
        assert_eq!(mapped, 6565);
        assert_eq!(longest, 18);
        assert!(longest <= MAX_PROTOTYPE_CODE_POINTS);
    }

    #[test]
    fn embedded_categories() {
        use Idna2008Category::*;
        let dataset = Dataset::embedded();
        for (code_point, expected) in [
            (0x0000, Disallowed),
            (0x002D, Pvalid),
            (0x0030, Pvalid),
            (0x0041, Disallowed),
            (0x0061, Pvalid),
            (0x00B7, ContextO),
            (0x00DF, Pvalid),
            (0x0378, Unassigned),
            (0x200C, ContextJ),
            (0x200D, ContextJ),
            (0xD800, Disallowed),
            (0xDFFF, Disallowed),
            (0xE000, Disallowed),
            (0xFFFE, Disallowed),
            (0x10FFFD, Disallowed),
            (0x10FFFF, Disallowed),
        ] {
            assert_eq!(
                dataset.idna2008_category(code_point),
                expected,
                "U+{code_point:04X}"
            );
        }
    }

    #[test]
    fn categories_are_total() {
        let dataset = Dataset::embedded();
        // Every code point has a category, and the number of places where
        // the category changes is the number of ranges less one.
        let mut changes = 0;
        let mut previous = dataset.idna2008_category(0);
        for code_point in 1..=MAX_CODE_POINT {
            let category = dataset.idna2008_category(code_point);
            if category != previous {
                changes += 1;
                previous = category;
            }
        }
        assert_eq!(changes + 1, dataset.range_count());

        // Values that are not code points.
        for value in [0x110000, 0x110001, 0x7FFF_FFFF, u32::MAX] {
            assert_eq!(
                dataset.idna2008_category(value),
                Idna2008Category::Disallowed
            );
        }
    }

    #[test]
    fn category_names_round_trip() {
        use Idna2008Category::*;
        for category in [Pvalid, ContextJ, ContextO, Disallowed, Unassigned] {
            assert_eq!(Idna2008Category::from_name(category.name()), Some(category));
            assert_eq!(category.to_string(), category.name());
        }
        // The data spells it with the letter O; the digit zero is not a name.
        assert_eq!(Idna2008Category::from_name("CONTEXT0"), None);
        assert_eq!(Idna2008Category::from_name("pvalid"), None);
        assert_eq!(Idna2008Category::from_name(""), None);
    }

    #[test]
    fn from_verified_checks_the_size_before_the_signature() {
        let data = vec![b'\n'; MAX_DATA_LEN + 1];
        assert_eq!(
            Dataset::from_verified(&data, "not a signature", "not a key"),
            Err(DatasetError::TooLarge {
                len: MAX_DATA_LEN + 1,
                limit: MAX_DATA_LEN
            })
        );
    }

    #[test]
    fn from_verified_checks_the_signature_before_the_data() {
        // The data is not a dataset, but the key is judged first.
        assert_eq!(
            Dataset::from_verified(b"not a dataset", "not a signature", "not a key"),
            Err(DatasetError::InvalidPublicKey)
        );
    }

    #[test]
    fn debug_output_is_short() {
        let text = format!("{:?}", Dataset::embedded());
        assert_eq!(
            text,
            "Dataset { format_version: 1, dataset_version: 1, unicode_version: \"17.0.0\", \
             mappings: 6565, ranges: 3066 }"
        );
    }

    #[test]
    fn errors_have_messages() {
        let error: Box<dyn std::error::Error> = Box::new(DatasetError::TrailingSpace { line: 3 });
        assert_eq!(error.to_string(), "line 3: trailing space");
        assert_eq!(
            DatasetError::TooLarge { len: 9, limit: 8 }.to_string(),
            "the dataset is 9 bytes; at most 8 are accepted"
        );
        assert_eq!(
            DatasetError::InvalidByte {
                line: 2,
                byte: 0x0D
            }
            .to_string(),
            "line 2: byte 0x0D is not allowed"
        );
    }
}
