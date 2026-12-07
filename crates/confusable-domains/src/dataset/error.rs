// SPDX-License-Identifier: AGPL-3.0-only

//! The error type of the dataset module.

use std::fmt;

/// Why a dataset was rejected.
///
/// Every way a data file can differ from its one valid spelling has its own
/// variant, and so does every way signature verification can fail. A `line`
/// field is the 1-based line number in the data file.
///
/// The parser reads the file once, from the first line to the last, and stops
/// at the first problem. Within one line the checks run in this order: data
/// after the end of the dataset, a missing line feed, a byte that is not
/// allowed, an empty line, a trailing space, and then the rules for whatever
/// that line has to be.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DatasetError {
    /// The input is longer than the format allows.
    TooLarge {
        /// The length of the input in bytes.
        len: usize,
        /// The largest length that is accepted.
        limit: usize,
    },
    /// The input ends before the dataset is complete: the header or a section
    /// is missing, or the ranges stop before U+10FFFF. An empty input gives
    /// this error.
    UnexpectedEnd,
    /// The last line does not end with a line feed.
    MissingFinalNewline {
        /// The line without a line feed.
        line: usize,
    },
    /// A line contains a carriage return. The format uses line feeds alone.
    CarriageReturn {
        /// The line with the carriage return.
        line: usize,
    },
    /// A line contains a byte that is neither a line feed nor printable
    /// ASCII (`0x20` to `0x7E`).
    InvalidByte {
        /// The line with the byte.
        line: usize,
        /// The byte.
        byte: u8,
    },
    /// A line is empty.
    EmptyLine {
        /// The empty line.
        line: usize,
    },
    /// A line ends with a space.
    TrailingSpace {
        /// The line that ends with a space.
        line: usize,
    },
    /// There is data after the range that ends at U+10FFFF.
    TrailingData {
        /// The first line after the end of the dataset.
        line: usize,
    },

    /// The first line is not `confusable-domains-data`.
    BadMagic,
    /// The second line is not `format-version ` followed by a number in its
    /// one valid spelling.
    InvalidFormatVersion,
    /// The file states a format version this crate does not read.
    UnsupportedFormatVersion {
        /// The format version the file states.
        found: u32,
    },
    /// The third line is not `dataset-version ` followed by a number from 1
    /// to 4294967295 in its one valid spelling.
    InvalidDatasetVersion,
    /// The fourth line is not `unicode-version ` followed by three numbers
    /// from 0 to 999, separated by full stops, each in its one valid
    /// spelling.
    InvalidUnicodeVersion,

    /// The line after the header is not a section name.
    MissingSection {
        /// The line where `[confusables]` was expected.
        line: usize,
    },
    /// A section name that the format does not define.
    UnknownSection {
        /// The line with the section name.
        line: usize,
    },
    /// A section that is repeated or comes in the wrong order.
    UnexpectedSection {
        /// The line with the section name.
        line: usize,
    },

    /// A code point is written with a lower-case hexadecimal digit.
    LowercaseHex {
        /// The line with the code point.
        line: usize,
    },
    /// A code point is not padded to exactly four digits: it has fewer than
    /// four, or it has more than four and starts with a zero.
    NonCanonicalCodePoint {
        /// The line with the code point.
        line: usize,
    },
    /// A code point is above U+10FFFF.
    CodePointOutOfRange {
        /// The line with the code point.
        line: usize,
    },

    /// A line in the confusables section does not have the form
    /// `source;target target…`.
    InvalidMapping {
        /// The line.
        line: usize,
    },
    /// A mapping's source or target contains a surrogate code point.
    SurrogateInMapping {
        /// The line with the mapping.
        line: usize,
    },
    /// A mapping's source is lower than the source on the line before it.
    MappingOutOfOrder {
        /// The line with the mapping.
        line: usize,
    },
    /// A mapping has the same source as the mapping before it.
    DuplicateMapping {
        /// The line with the second mapping.
        line: usize,
    },
    /// A mapping's target is its own source and nothing else.
    IdentityMapping {
        /// The line with the mapping.
        line: usize,
    },
    /// A mapping's target has more code points than the format allows.
    TargetTooLong {
        /// The line with the mapping.
        line: usize,
    },

    /// A line in the IDNA2008 section does not have the form
    /// `first..last;CATEGORY`.
    InvalidRange {
        /// The line.
        line: usize,
    },
    /// A range names a category the format does not define.
    UnknownCategory {
        /// The line with the range.
        line: usize,
    },
    /// A range ends before it starts.
    ReversedRange {
        /// The line with the range.
        line: usize,
    },
    /// A range starts after the code point that follows the previous range,
    /// so some code points have no category. The first range gives this
    /// error if it does not start at U+0000.
    RangeGap {
        /// The line with the range.
        line: usize,
    },
    /// A range starts at or before the end of the previous range: the ranges
    /// overlap, repeat or are out of order.
    RangeOverlap {
        /// The line with the range.
        line: usize,
    },
    /// A range has the same category as the range before it. The two have to
    /// be written as one range.
    UnmergedRanges {
        /// The line with the second range.
        line: usize,
    },

    /// The public key is not a minisign public key.
    InvalidPublicKey,
    /// The signature is not in the minisign signature format.
    MalformedSignature,
    /// The signature names an algorithm that is not a minisign algorithm.
    UnsupportedSignatureAlgorithm,
    /// The signature was made in minisign's legacy mode, over the data itself
    /// and not over its hash. Only prehashed signatures are accepted.
    LegacySignature,
    /// The signature was made with a key whose identifier differs from the
    /// public key's.
    KeyIdMismatch,
    /// The signature does not verify: the data, the signature or its trusted
    /// comment is not what the holder of this key signed.
    SignatureMismatch,
}

impl fmt::Display for DatasetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use DatasetError::*;
        match *self {
            TooLarge { len, limit } => {
                write!(
                    f,
                    "the dataset is {len} bytes; at most {limit} are accepted"
                )
            }
            UnexpectedEnd => f.write_str("the dataset ends before it is complete"),
            MissingFinalNewline { line } => {
                write!(f, "line {line}: the last line has no line feed")
            }
            CarriageReturn { line } => write!(f, "line {line}: carriage return"),
            InvalidByte { line, byte } => {
                write!(f, "line {line}: byte 0x{byte:02X} is not allowed")
            }
            EmptyLine { line } => write!(f, "line {line}: empty line"),
            TrailingSpace { line } => write!(f, "line {line}: trailing space"),
            TrailingData { line } => {
                write!(f, "line {line}: data after the end of the dataset")
            }
            BadMagic => f.write_str("line 1: not a confusable-domains data file"),
            InvalidFormatVersion => f.write_str("line 2: not a valid format-version line"),
            UnsupportedFormatVersion { found } => {
                write!(f, "line 2: format version {found} is not supported")
            }
            InvalidDatasetVersion => f.write_str("line 3: not a valid dataset-version line"),
            InvalidUnicodeVersion => f.write_str("line 4: not a valid unicode-version line"),
            MissingSection { line } => write!(f, "line {line}: expected a section name"),
            UnknownSection { line } => write!(f, "line {line}: unknown section"),
            UnexpectedSection { line } => {
                write!(f, "line {line}: section repeated or out of order")
            }
            LowercaseHex { line } => {
                write!(f, "line {line}: code point written in lower case")
            }
            NonCanonicalCodePoint { line } => {
                write!(f, "line {line}: code point not padded to four digits")
            }
            CodePointOutOfRange { line } => {
                write!(f, "line {line}: code point above U+10FFFF")
            }
            InvalidMapping { line } => write!(f, "line {line}: not a valid mapping"),
            SurrogateInMapping { line } => {
                write!(f, "line {line}: surrogate code point in a mapping")
            }
            MappingOutOfOrder { line } => write!(f, "line {line}: mapping out of order"),
            DuplicateMapping { line } => write!(f, "line {line}: source mapped twice"),
            IdentityMapping { line } => {
                write!(f, "line {line}: code point mapped to itself")
            }
            TargetTooLong { line } => write!(f, "line {line}: target sequence too long"),
            InvalidRange { line } => write!(f, "line {line}: not a valid range"),
            UnknownCategory { line } => write!(f, "line {line}: unknown category"),
            ReversedRange { line } => {
                write!(f, "line {line}: range ends before it starts")
            }
            RangeGap { line } => write!(f, "line {line}: gap before this range"),
            RangeOverlap { line } => {
                write!(f, "line {line}: range overlaps the one before it")
            }
            UnmergedRanges { line } => {
                write!(
                    f,
                    "line {line}: same category as the range before it; the two must be one range"
                )
            }
            InvalidPublicKey => f.write_str("not a minisign public key"),
            MalformedSignature => f.write_str("not a minisign signature"),
            UnsupportedSignatureAlgorithm => f.write_str("unsupported signature algorithm"),
            LegacySignature => {
                f.write_str("legacy-mode signature; only prehashed signatures are accepted")
            }
            KeyIdMismatch => f.write_str("the signature was made with a different key"),
            SignatureMismatch => f.write_str("the signature does not verify"),
        }
    }
}

impl std::error::Error for DatasetError {}
