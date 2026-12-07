// SPDX-License-Identifier: AGPL-3.0-only

//! One label: every check that needs nothing but the label itself, in the
//! order the module documentation states.

use std::borrow::Cow;

use crate::dataset::Dataset;

use super::error::Idna2008Error;
use super::syntax::Kind;
use super::{alabel, category, context, length, normalization, syntax};

/// A label that has passed every check of its own, in its two forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Label {
    /// The form for the DNS: the label itself if it is ASCII, its A-label
    /// if not.
    pub(super) ascii: String,
    /// The form to read: the label itself if it is not an A-label, and
    /// what the A-label decodes to if it is one.
    pub(super) unicode: String,
}

/// Validates the label at `index`, which is `text`.
///
/// `in_root_position` says whether it is the last label of a name that has
/// more than one. An empty label there is the root label: the name ends
/// with a dot.
pub(super) fn validate(
    dataset: &Dataset,
    index: usize,
    text: &str,
    in_root_position: bool,
) -> Result<Label, Idna2008Error> {
    if text.is_empty() {
        return Err(if in_root_position {
            Idna2008Error::RootLabel
        } else {
            Idna2008Error::EmptyLabel { label: index }
        });
    }

    // The Unicode form, which is what the rules of RFC 5891 section 4.2
    // are stated for.
    let kind = Kind::of(text);
    let unicode: Cow<'_, str> = match kind {
        Kind::Xn => Cow::Owned(alabel::decode(index, text)?),
        Kind::NonAscii | Kind::OtherAscii => Cow::Borrowed(text),
    };

    // Section 4.1.
    normalization::check_nfc(index, &unicode)?;
    let characters: Vec<char> = unicode.chars().collect();
    // Section 4.2.2.
    category::check(dataset, index, &characters)?;
    // Section 4.2.3.1.
    syntax::check_hyphens(index, &characters)?;
    // Section 4.2.3.2.
    normalization::check_leading_mark(index, &characters)?;
    // Section 4.2.3.3.
    context::check(dataset, index, &characters)?;

    // Sections 4.2.4 and 4.4: the ASCII form and its length. An encoding
    // that cannot be made belongs to a label far above the limit.
    let ascii = match kind {
        Kind::NonAscii => {
            alabel::encode(&unicode).ok_or(Idna2008Error::LabelTooLong { label: index })?
        }
        Kind::Xn | Kind::OtherAscii => text.to_string(),
    };
    length::check_label(index, &ascii)?;

    // Section 4.2.1: an A-label must be the one its U-label converts to.
    if kind == Kind::Xn {
        alabel::check_round_trip(index, text, &unicode)?;
    }

    Ok(Label {
        ascii,
        unicode: unicode.into_owned(),
    })
}
