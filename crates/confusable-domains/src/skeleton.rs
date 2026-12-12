// SPDX-License-Identifier: AGPL-3.0-only

//! UTS #39 confusable skeletons, including the bidirectional skeleton.
//!
//! Unicode Technical Standard #39, "Unicode Security Mechanisms", section 4,
//! says when two strings are confusable: when their *skeletons* are equal.
//! The skeleton of a string is the string with every character replaced by
//! its *prototype*, the character or sequence that the confusables data
//! gives as its look-alike. `paypal` and the same word written with two
//! Cyrillic letters have one skeleton.
//!
//! ```
//! use confusable_domains::dataset::Dataset;
//! use confusable_domains::skeleton::skeleton;
//!
//! let dataset = Dataset::embedded();
//! // U+0430 is CYRILLIC SMALL LETTER A.
//! assert_eq!(skeleton(dataset, "p\u{430}yp\u{430}l"), skeleton(dataset, "paypal"));
//! assert_ne!(skeleton(dataset, "paypal"), skeleton(dataset, "paypol"));
//! ```
//!
//! # The three functions
//!
//! - [`internal_skeleton`] is the transformation UTS #39 calls
//!   internalSkeleton. It reads the string in the order it is stored in.
//! - [`bidi_skeleton`] is bidiSkeleton: it first puts the string in the
//!   order it is displayed in, with the Unicode Bidirectional Algorithm, and
//!   then takes the internal skeleton. Two strings that are stored
//!   differently and displayed alike get one skeleton.
//! - [`skeleton`] is `bidi_skeleton` for a left-to-right context, which is
//!   how UTS #39 defines the plain skeleton.
//!
//! # What a skeleton is for
//!
//! A skeleton is a key for comparison and nothing else. It is not a readable
//! form of the string: the skeleton of `m` is `rn`. It is not a valid name,
//! and it must not be shown to a person or resolved.
//!
//! Compare a skeleton only with skeletons computed by this crate from the
//! same dataset and the same Unicode version. UTS #39 says that skeletons
//! are not stable across versions; a stored skeleton has to be computed
//! again when either changes. Other implementations settle the details
//! listed below in other ways, so their skeletons are not interchangeable
//! with these.
//!
//! Equal skeletons are evidence: the data lists the two strings as
//! look-alikes. Whether that matters is for the caller to decide. Unequal
//! skeletons do not show that two strings look different, because the data
//! does not list every resemblance.
//!
//! # Domain names
//!
//! The functions take one string and do not look for labels. A full stop is
//! reordered like any other character, so the skeleton of a whole name can
//! have its labels in another order than the name has. Nor can a skeleton
//! be split into labels afterwards, because some characters have a full
//! stop as their prototype. To compare names, take the skeleton of each
//! label on its own:
//!
//! ```
//! use confusable_domains::dataset::Dataset;
//! use confusable_domains::skeleton::skeleton;
//!
//! let dataset = Dataset::embedded();
//! // Two labels of two Hebrew letters each: alef bet, then gimel dalet.
//! let name = "\u{5D0}\u{5D1}.\u{5D2}\u{5D3}";
//! let labels: Vec<String> = name.split('.').map(|label| skeleton(dataset, label)).collect();
//! // Each label in the order it is displayed in, the labels in their own order.
//! assert_eq!(labels, ["\u{5D1}\u{5D0}", "\u{5D3}\u{5D2}"]);
//! // The whole name at once: the second label comes out first.
//! assert_eq!(skeleton(dataset, name), "\u{5D3}\u{5D2}.\u{5D1}\u{5D0}");
//! ```
//!
//! # Where this module does not follow the text of UTS #39
//!
//! **The condition for skipping the reordering.** UTS #39 says that in a
//! left-to-right context the reordering can be skipped for a string with no
//! character of Bidi_Class R or AL. That is not enough. ARABIC-INDIC DIGIT
//! ONE, HYPHEN-MINUS, ARABIC-INDIC DIGIT TWO has neither class and is
//! displayed in the opposite order, and so is text after a RIGHT-TO-LEFT
//! OVERRIDE or inside a RIGHT-TO-LEFT ISOLATE. [`bidi_skeleton`] skips the
//! reordering only when the direction is [`Direction::LeftToRight`] and no
//! character has Bidi_Class R, AL, AN, RLE, RLO or RLI. With none of those
//! six, no character can get an odd embedding level, so nothing is
//! reordered, moved or mirrored, and the result is the same either way.
//!
//! **Idempotence.** Applying [`internal_skeleton`] twice changes the result
//! for 13 individual Unicode 17.0.0 characters. The final decomposition can
//! introduce a character that would be mapped on the next pass:
//! U+01C4 to U+01C6, U+048B, U+321D, U+FBA4, U+FBA5, U+FBB0, U+FBB1, U+FE81,
//! U+FE82, U+FEF5 and U+FEF6. This count does not apply to [`skeleton`] or
//! [`bidi_skeleton`]: reordering alone can change an already displayed
//! sequence. Compare skeletons of the original inputs, not repeated passes.
//!
//! # Details the definition leaves open
//!
//! - **Paragraphs.** The Bidirectional Algorithm works on one paragraph at a
//!   time. The string is split after every character of Bidi_Class B, such
//!   as LINE FEED; each paragraph is reordered on its own, as a single
//!   line; and the results are joined in the order of the paragraphs.
//!   CARRIAGE RETURN followed by LINE FEED is two separators. A separator
//!   belongs to the paragraph it ends, at the paragraph level, so in a
//!   right-to-left paragraph it comes out first.
//! - **Formatting characters.** Rule X9 of the algorithm removes the
//!   embedding and override controls and the characters of Bidi_Class BN,
//!   and has every later rule behave as though they were not in the text.
//!   Here they stay in the string, because the ones that are not default
//!   ignorable, which are control codes and noncharacters, are part of the
//!   skeleton. They are placed the way section 5.2 of UAX #9 describes:
//!   each takes the level of the character before it, and at the end of a
//!   line they go with the white space there. All other characters are
//!   ordered as rule X9 says, as though these were absent. The internal
//!   skeleton then drops every default ignorable character, which includes
//!   all the directional controls.
//! - **Combining marks.** For rule L3, a combining mark is a character of
//!   General_Category Mn, Mc or Me. A run of characters at one odd level is
//!   displayed in reverse, which puts each mark before its base. The base
//!   of a mark is the nearest character before it in the run, in stored
//!   order, that is neither a mark nor removed by rule X9. Only combining
//!   marks (and any X9-removed characters strictly between a base and its
//!   marks, or between marks that have no base in the run) are reversed back
//!   into stored order; X9-removed characters with no combining mark attached
//!   stay where rule L2 placed them. Marks at the start of a run have no base
//!   in it; they keep their stored order.
//! - **Mirroring.** Rule L4 replaces a character at an odd level by its
//!   Bidi_Mirroring_Glyph. A mirrored character that has no such glyph, such
//!   as U+2140, is left as it is.
//!
//! # Data
//!
//! The prototypes come from the [`Dataset`] passed in. Everything else,
//! which is normalisation, Default_Ignorable_Code_Point, Bidi_Class,
//! General_Category and Bidi_Mirroring_Glyph, comes from ICU4X and is
//! Unicode 17.0.0. The embedding levels and the reordering are the work of
//! the `unicode-bidi` crate over that Bidi_Class data and its own table of
//! paired brackets, which has the content of Unicode 17.0.0. With a dataset
//! made from another Unicode version, the result mixes the two versions.
//!
//! # Cost
//!
//! Every string has a skeleton. The functions have no error to report and
//! set no limit on the length of the input, so the time and the memory they
//! take grow with it. A skeleton can be longer than its input, by a bounded
//! factor: one character becomes at most four when it is decomposed, each
//! of those at most
//! [`MAX_PROTOTYPE_CODE_POINTS`](crate::dataset::MAX_PROTOTYPE_CODE_POINTS)
//! when it is replaced by its prototype, and each of those at most four
//! again.

use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::props::{
    BidiClass, BidiMirroringGlyph, DefaultIgnorableCodePoint, GeneralCategory, GeneralCategoryGroup,
};
use icu_properties::{CodePointMapData, CodePointMapDataBorrowed, CodePointSetData};
use unicode_bidi::{Level, ParagraphBidiInfo};

use crate::dataset::Dataset;

mod brackets;

/// The direction of the context a string is displayed in: the d of
/// bidiSkeleton(d, X) in UTS #39.
///
/// It sets the paragraph embedding level the Unicode Bidirectional Algorithm
/// starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// A left-to-right context: every paragraph has embedding level 0.
    LeftToRight,
    /// A right-to-left context: every paragraph has embedding level 1.
    RightToLeft,
    /// The direction comes from the text. Each paragraph takes the direction
    /// of its first strong character, as rules P2 and P3 of the
    /// Bidirectional Algorithm say, and is left to right if it has none.
    FirstStrong,
}

impl Direction {
    /// The paragraph level to give `unicode-bidi`; `None` asks it to apply
    /// rules P2 and P3.
    fn paragraph_level(self) -> Option<Level> {
        match self {
            Direction::LeftToRight => Some(Level::ltr()),
            Direction::RightToLeft => Some(Level::rtl()),
            Direction::FirstStrong => None,
        }
    }
}

/// The internalSkeleton of UTS #39 section 4: the skeleton of `input` read
/// in the order it is stored in.
///
/// The steps are those of the definition:
///
/// 1. convert to Normalization Form D;
/// 2. remove every character that has the property
///    Default_Ignorable_Code_Point;
/// 3. replace every character that has a prototype in `dataset` by that
///    prototype;
/// 4. convert to Normalization Form D again.
///
/// This does not reorder. For text that may hold right-to-left characters
/// or directional controls, [`bidi_skeleton`] or [`skeleton`] is the
/// function that matches what is displayed.
///
/// ```
/// use confusable_domains::dataset::Dataset;
/// use confusable_domains::skeleton::internal_skeleton;
///
/// let dataset = Dataset::embedded();
/// // LATIN SMALL LIGATURE OE has the prototype "oe".
/// assert_eq!(internal_skeleton(dataset, "\u{153}"), "oe");
/// // DIGIT ONE and LATIN CAPITAL LETTER I both look like a small l.
/// assert_eq!(internal_skeleton(dataset, "1I"), "ll");
/// // SOFT HYPHEN is default ignorable.
/// assert_eq!(internal_skeleton(dataset, "a\u{AD}b"), "ab");
/// ```
pub fn internal_skeleton(dataset: &Dataset, input: &str) -> String {
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let default_ignorable = CodePointSetData::new::<DefaultIgnorableCodePoint>();

    let mut prototypes = String::with_capacity(input.len());
    for character in nfd.normalize_iter(input.chars()) {
        if default_ignorable.contains(character) {
            continue;
        }
        match dataset.prototype(character) {
            Some(prototype) => prototypes.push_str(prototype),
            None => prototypes.push(character),
        }
    }
    match nfd.normalize(&prototypes) {
        std::borrow::Cow::Borrowed(_) => prototypes,
        std::borrow::Cow::Owned(normalized) => normalized,
    }
}

/// The bidiSkeleton of UTS #39 section 4: the skeleton of `input` as it is
/// displayed in a context of the given `direction`.
///
/// The steps are those of the definition:
///
/// 1. reorder the characters for display with the Unicode Bidirectional
///    Algorithm, up to and including rule L2;
/// 2. apply rule L3: put combining marks after their base characters;
/// 3. apply rule L4: replace each character that is displayed mirrored by
///    its Bidi_Mirroring_Glyph;
/// 4. take the [`internal_skeleton`] of the result.
///
/// For [`Direction::LeftToRight`], steps 1 to 3 are skipped when no
/// character of `input` has Bidi_Class R, AL, AN, RLE, RLO or RLI. The
/// result is the same with and without that shortcut. The
/// [module documentation](self) says how paragraphs, formatting characters
/// and combining marks are treated.
///
/// ```
/// use confusable_domains::dataset::Dataset;
/// use confusable_domains::skeleton::{bidi_skeleton, Direction};
///
/// let dataset = Dataset::embedded();
/// // The example of UTS #39. S1 is A, 1, <, HEBREW LETTER SHIN, HEBREW POINT
/// // SIN DOT. S2 is GREEK CAPITAL LETTER ALPHA, HEBREW LETTER SHIN, HEBREW
/// // POINT HOLAM HASER FOR VAV, >, 1.
/// let s1 = "A1<\u{5E9}\u{5C2}";
/// let s2 = "\u{391}\u{5E9}\u{5BA}>1";
/// // In a left-to-right context they are displayed alike.
/// assert_eq!(
///     bidi_skeleton(dataset, Direction::LeftToRight, s1),
///     bidi_skeleton(dataset, Direction::LeftToRight, s2),
/// );
/// // In a right-to-left context they are not.
/// assert_ne!(
///     bidi_skeleton(dataset, Direction::RightToLeft, s1),
///     bidi_skeleton(dataset, Direction::RightToLeft, s2),
/// );
/// ```
pub fn bidi_skeleton(dataset: &Dataset, direction: Direction, input: &str) -> String {
    if reordering_changes_nothing(direction, input) {
        internal_skeleton(dataset, input)
    } else {
        bidi_skeleton_full_path(dataset, direction, input)
    }
}

/// The skeleton of UTS #39 section 4: `bidi_skeleton` with
/// [`Direction::LeftToRight`].
///
/// Two strings are confusable, in the sense of UTS #39, if and only if this
/// function gives the same result for both.
///
/// ```
/// use confusable_domains::dataset::Dataset;
/// use confusable_domains::skeleton::skeleton;
///
/// let dataset = Dataset::embedded();
/// // "scope" in Latin letters and in Cyrillic letters.
/// assert_eq!(
///     skeleton(dataset, "scope"),
///     skeleton(dataset, "\u{455}\u{441}\u{43E}\u{440}\u{435}"),
/// );
/// ```
pub fn skeleton(dataset: &Dataset, input: &str) -> String {
    bidi_skeleton(dataset, Direction::LeftToRight, input)
}

/// [`bidi_skeleton`] without its shortcut: the reordering always runs.
///
/// For every input this returns what [`bidi_skeleton`] returns. It exists so
/// that tests and fuzzing can check that claim. It is not part of the
/// supported interface and may change or go without notice.
#[doc(hidden)]
pub fn bidi_skeleton_full_path(dataset: &Dataset, direction: Direction, input: &str) -> String {
    let mut displayed = String::with_capacity(input.len());
    display_order(direction, input, |rule, line| {
        if rule == Rule::L4 {
            displayed.extend(line.iter().map(|placed| placed.character));
        }
    });
    internal_skeleton(dataset, &displayed)
}

/// The three sequences that UTS #39 names on the way to a bidiSkeleton.
///
/// Returned by [`bidi_skeleton_steps`]. It is for tests. It is not part of
/// the supported interface and may change or go without notice.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BidiSkeletonSteps {
    /// R: the characters in display order, after rule L2.
    pub reordered: String,
    /// R′: R with combining marks after their bases, after rule L3.
    pub marks_after_bases: String,
    /// R″: R′ with mirrored characters replaced, after rule L4. The
    /// bidiSkeleton is the internal skeleton of this string.
    pub mirrored: String,
}

/// The sequences R, R′ and R″ of UTS #39 section 4 for `input`, with the
/// reordering always run.
///
/// It is for tests, which compare these with the sequences that the worked
/// example of UTS #39 prints. It is not part of the supported interface and
/// may change or go without notice.
#[doc(hidden)]
pub fn bidi_skeleton_steps(direction: Direction, input: &str) -> BidiSkeletonSteps {
    let mut steps = BidiSkeletonSteps {
        reordered: String::with_capacity(input.len()),
        marks_after_bases: String::with_capacity(input.len()),
        mirrored: String::with_capacity(input.len()),
    };
    display_order(direction, input, |rule, line| {
        let sequence = match rule {
            Rule::L2 => &mut steps.reordered,
            Rule::L3 => &mut steps.marks_after_bases,
            Rule::L4 => &mut steps.mirrored,
        };
        sequence.extend(line.iter().map(|placed| placed.character));
    });
    steps
}

/// Whether steps 1 to 3 of the bidiSkeleton are known to leave `input` as
/// it is. This is the one condition under which [`bidi_skeleton`] skips
/// them: the direction is left to right and no character has Bidi_Class R,
/// AL, AN, RLE, RLO or RLI.
///
/// Why the condition is enough. The paragraph level is 0. Explicit levels
/// stay even, because only RLE, RLO and RLI push an odd level, and an FSI
/// acts as an RLI only when the first strong character after it is R or AL.
/// At an even level a character ends on an odd level only if its type
/// resolves to R (rule I1). No character starts as R or AL, and no RLO
/// forces R. Rule W7 turns every EN into L, because the nearest strong type
/// before it can only be L; with no AN either, no number is left to act as
/// R on the neutrals next to it, and rules N0 to N2 give every neutral the
/// type L. So every level is even. Rule L2 then reverses nothing, and rules
/// L3 and L4 act on odd levels only.
///
/// The condition is false more often than it need be: a string can have a
/// character of those classes and still be displayed in stored order.
fn reordering_changes_nothing(direction: Direction, input: &str) -> bool {
    if direction != Direction::LeftToRight {
        return false;
    }
    let bidi_class = CodePointMapData::<BidiClass>::new();
    !input.chars().any(|character| {
        matches!(
            bidi_class.get(character),
            BidiClass::RightToLeft
                | BidiClass::ArabicLetter
                | BidiClass::ArabicNumber
                | BidiClass::RightToLeftEmbedding
                | BidiClass::RightToLeftOverride
                | BidiClass::RightToLeftIsolate
        )
    })
}

/// A rule of the Bidirectional Algorithm that [`display_order`] has just
/// applied to a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// Reordering by level.
    L2,
    /// Combining marks after their bases.
    L3,
    /// Mirroring.
    L4,
}

/// A character at its place in a displayed line, with the embedding level
/// the Bidirectional Algorithm resolved for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Placed {
    character: char,
    level: Level,
}

/// Steps 1 to 3 of the bidiSkeleton.
///
/// Splits `input` into paragraphs and applies rules L2, L3 and L4 to each
/// one in turn, as a single line. After each rule, `emit` is called with the
/// rule and the line as it then stands. Putting together what is emitted for
/// one rule, paragraph after paragraph, gives the whole of R, R′ or R″.
fn display_order(direction: Direction, input: &str, mut emit: impl FnMut(Rule, &[Placed])) {
    let properties = Properties::new();
    for paragraph in properties.paragraphs(input) {
        let mut line = properties.reorder(direction, paragraph);
        emit(Rule::L2, &line);
        properties.move_marks_after_bases(&mut line);
        emit(Rule::L3, &line);
        properties.mirror(&mut line);
        emit(Rule::L4, &line);
    }
}

/// The character properties the reordering reads, all from ICU4X.
struct Properties {
    bidi_class: CodePointMapDataBorrowed<'static, BidiClass>,
    general_category: CodePointMapDataBorrowed<'static, GeneralCategory>,
    mirroring_glyph: CodePointMapDataBorrowed<'static, BidiMirroringGlyph>,
}

impl Properties {
    fn new() -> Properties {
        Properties {
            bidi_class: CodePointMapData::<BidiClass>::new(),
            general_category: CodePointMapData::<GeneralCategory>::new(),
            mirroring_glyph: CodePointMapData::<BidiMirroringGlyph>::new(),
        }
    }

    /// Rule P1: the paragraphs of `input`. A paragraph ends after a
    /// character of Bidi_Class B, which stays with it. No paragraph is
    /// empty, and the empty string has none.
    fn paragraphs<'a>(&self, input: &'a str) -> impl Iterator<Item = &'a str> {
        let bidi_class = self.bidi_class;
        input.split_inclusive(move |character: char| {
            bidi_class.get(character) == BidiClass::ParagraphSeparator
        })
    }

    /// Rules P2 to L2 for one paragraph, taken as one line: its characters
    /// in display order, each with its level.
    ///
    /// The levels and the order are the work of `unicode-bidi`, reading
    /// ICU4X's Bidi_Class. The paragraph is handed to it on its own, so the
    /// work done does not grow with the number of paragraphs in the input.
    fn reorder(&self, direction: Direction, paragraph: &str) -> Vec<Placed> {
        let mut info = ParagraphBidiInfo::new_with_data_source(
            &self.bidi_class,
            paragraph,
            direction.paragraph_level(),
        );
        brackets::resolve(&mut info, &self.bidi_class);
        // One level for each character, after rule L1.
        let levels = info.reordered_levels_per_char(0..paragraph.len());
        let characters: Vec<char> = paragraph.chars().collect();
        // The stored index of the character at each displayed position.
        let order = ParagraphBidiInfo::reorder_visual(&levels);
        // `get`, not indexing: `unicode-bidi` gives one level for each
        // character and a rearrangement of their indices, and if it ever
        // gave an index out of range, that would not be a panic here.
        order
            .into_iter()
            .filter_map(|stored| {
                Some(Placed {
                    character: *characters.get(stored)?,
                    level: *levels.get(stored)?,
                })
            })
            .collect()
    }

    /// Rule L3 on a line in display order.
    ///
    /// Characters that are next to each other at one level were next to
    /// each other in the stored text, so each such stretch is one run. In a
    /// run at an odd level rule L2 has reversed the characters, which puts
    /// every combining mark before its base. Each piece ending at a base is
    /// checked for combining marks: if it has none, nothing moves, so an
    /// X9-removed character without a combining mark stays where rule L2
    /// placed it. When a piece has combining marks, only the span from the
    /// first combining mark to the base (or to the last mark, when a run
    /// holds leading marks with no base) is reversed, putting the base first
    /// followed by its marks in stored order.
    ///
    /// A character that rule X9 removes is not a base. The rule says that
    /// what comes after it behaves as though such a character were not in
    /// the text, and for this rule that means a mark looks past it for its
    /// base. The algorithm's own test data, `BidiCharacterTest.txt`, reads
    /// rule N0 the same way: a joiner or a zero width space between a
    /// bracket and the mark on it does not part the two.
    fn move_marks_after_bases(&self, line: &mut [Placed]) {
        for run in line.chunk_by_mut(|left, right| left.level == right.level) {
            if !run.first().is_some_and(|placed| placed.level.is_rtl()) {
                continue;
            }
            for cluster in run.split_inclusive_mut(|placed| self.is_base(placed.character)) {
                let Some(start) = cluster
                    .iter()
                    .position(|placed| self.is_mark(placed.character))
                else {
                    continue;
                };
                let end = if cluster
                    .last()
                    .is_some_and(|placed| self.is_base(placed.character))
                {
                    cluster.len()
                } else {
                    cluster
                        .iter()
                        .rposition(|placed| self.is_mark(placed.character))
                        .map_or(start, |index| index + 1)
                };
                cluster[start..end].reverse();
            }
        }
    }

    /// Rule L4 on a line: a character at an odd level is replaced by its
    /// Bidi_Mirroring_Glyph, if it has one.
    fn mirror(&self, line: &mut [Placed]) {
        for placed in line.iter_mut().filter(|placed| placed.level.is_rtl()) {
            if let Some(glyph) = self.mirroring_glyph.get(placed.character).mirroring_glyph {
                placed.character = glyph;
            }
        }
    }

    /// Whether `character` can be the base of the marks after it: it is
    /// not a mark itself, and rule X9 does not remove it.
    fn is_base(&self, character: char) -> bool {
        !self.is_mark(character) && !self.is_removed_by_x9(character)
    }

    /// Whether `character` is a combining mark: General_Category Mn, Mc or
    /// Me.
    fn is_mark(&self, character: char) -> bool {
        GeneralCategoryGroup::Mark.contains(self.general_category.get(character))
    }

    /// Whether rule X9 removes `character`: Bidi_Class RLE, LRE, RLO, LRO,
    /// PDF or BN.
    fn is_removed_by_x9(&self, character: char) -> bool {
        matches!(
            self.bidi_class.get(character),
            BidiClass::RightToLeftEmbedding
                | BidiClass::LeftToRightEmbedding
                | BidiClass::RightToLeftOverride
                | BidiClass::LeftToRightOverride
                | BidiClass::PopDirectionalFormat
                | BidiClass::BoundaryNeutral
        )
    }
}

#[cfg(test)]
mod property_tests;
#[cfg(test)]
mod tests;
