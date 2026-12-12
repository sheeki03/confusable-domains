// SPDX-License-Identifier: AGPL-3.0-only

//! The detection logic carried over from the tirith baseline, with plain
//! types.
//!
//! This crate started from the homograph checks of
//! [tirith](https://github.com/sheeki03/tirith) at release v0.5.0. Three of
//! them are kept here, so that a program which used them can move to this
//! crate without losing them:
//!
//! - [`analyze_hostname`] lists the characters of a hostname that are not
//!   ASCII, each with its position, its script and its bytes, and gives the
//!   ASCII form of the name.
//! - [`mixed_script_label`] finds the first label that has letters of more
//!   than one script.
//! - [`confusable_match`] compares a hostname with a list of names the
//!   caller supplies and finds the first one it resembles: by equal
//!   skeletons, or by being one edit away. [`are_confusable`] and
//!   [`within_one_edit`] are the two comparisons on their own.
//!
//! ```
//! use confusable_domains::dataset::Dataset;
//! use confusable_domains::legacy::{analyze_hostname, confusable_match, MatchKind};
//!
//! // The second letter is U+0456, CYRILLIC SMALL LETTER
//! // BYELORUSSIAN-UKRAINIAN I.
//! let host = "g\u{456}thub.com";
//!
//! let evidence = analyze_hostname(host);
//! assert_eq!(evidence.escaped(), "xn--gthub-n2e.com");
//! assert_eq!(evidence.non_ascii.len(), 1);
//! assert_eq!(evidence.non_ascii[0].offset, 1);
//! assert_eq!(evidence.non_ascii[0].code_point(), "U+0456");
//! assert_eq!(evidence.non_ascii[0].script, "Cyrillic");
//!
//! let known = ["example.com", "github.com"];
//! let found = confusable_match(Dataset::embedded(), host, &known).unwrap();
//! assert_eq!(found.known, "github.com");
//! assert_eq!(found.kind, MatchKind::Skeleton);
//! ```
//!
//! # Evidence, not a verdict
//!
//! In tirith each of these checks produced a finding with a severity. Here
//! they return what was observed and nothing more. A name with a non-ASCII
//! character, a label with two scripts and a name one edit away from
//! another are all common among honest names: every internationalised name
//! has the first, Japanese is written in three scripts at once, and
//! `ghcr.io` is one edit from `gcr.io`. What to make of the evidence is for
//! the caller to decide.
//!
//! # What differs from the baseline
//!
//! `BASELINE.md` in the repository maps every function of the baseline to
//! its place here. In short:
//!
//! - **One source of character data.** Scripts and Normalization Form C
//!   come from ICU4X and are Unicode 17.0.0, where the baseline used two
//!   other crates with their own tables.
//! - **The skeleton is the one of UTS #39.** The baseline replaced single
//!   characters through a hand-picked table of 89 look-alikes and compared
//!   the result with the known name as it was written. Here both names go
//!   through [`crate::skeleton::skeleton`], label by label, with the
//!   prototypes of a [`Dataset`].
//! - **Only ASCII letters are lower-cased** before names are compared. The
//!   baseline lower-cased with the tables of the Rust standard library,
//!   whose Unicode version changes with the compiler. To compare without
//!   regard to case beyond ASCII, pass the names through
//!   [`crate::uts46::to_unicode`] first. That also decodes `xn--` labels,
//!   which the comparisons here take as the ASCII text they are, as the
//!   baseline did.
//! - **The ASCII form** is the result of [`crate::uts46::to_ascii`], with
//!   its fixed settings. The baseline went through a URL parser, which is
//!   more lenient.
//! - **What stays in tirith:** its built-in list of known domains, its
//!   table of look-alikes made by optical character recognition, its
//!   severities and its finding types. The list of names to compare with
//!   always comes from the caller.
//!
//! # Cost
//!
//! No function here limits the length of its input, so time and memory
//! grow with it. [`confusable_match`] takes skeletons of the listed names
//! on every call, so its time also grows with the length of the list.

use icu_normalizer::ComposingNormalizerBorrowed;
use icu_properties::props::Script;
use icu_properties::{CodePointMapData, PropertyNamesLongBorrowed};

use crate::dataset::Dataset;
use crate::skeleton::skeleton;
use crate::uts46::{self, Uts46Error};

#[cfg(test)]
mod tests;

/// The name given for a script that has no long name in the data.
///
/// Every value of the Script property has a long name in Unicode 17.0.0,
/// so this is not expected to be returned; it keeps the lookup total.
const NO_SCRIPT_NAME: &str = "Unknown";

/// The long name of a Script property value, for example `Cyrillic` or
/// `Old_Italic`.
fn script_name(script: Script) -> &'static str {
    PropertyNamesLongBorrowed::<Script>::new()
        .get(script)
        .unwrap_or(NO_SCRIPT_NAME)
}

/// What [`analyze_hostname`] reports about one hostname.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct HostnameEvidence {
    /// The hostname as it was given.
    pub raw: String,
    /// The ASCII form of the hostname: the result of [`uts46::to_ascii`],
    /// or the reason there is none.
    pub ascii: Result<String, Uts46Error>,
    /// The characters of the hostname that are not ASCII, in the order they
    /// appear. It is empty for an ASCII hostname.
    pub non_ascii: Vec<NonAsciiChar>,
}

impl HostnameEvidence {
    /// The ASCII form of the hostname if it has one, and otherwise the
    /// hostname as it was given.
    ///
    /// This is the value the baseline called `escaped`. When it equals
    /// [`raw`](Self::raw), look at [`ascii`](Self::ascii) to tell a name
    /// that was ASCII already from one that could not be converted.
    pub fn escaped(&self) -> &str {
        match &self.ascii {
            Ok(ascii) => ascii,
            Err(_) => &self.raw,
        }
    }
}

/// One character of a hostname that is not ASCII.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct NonAsciiChar {
    /// Where the character starts in the hostname, as a byte offset into
    /// its UTF-8 form.
    pub offset: usize,
    /// The character.
    pub character: char,
    /// The long name of the character's Script property value, as the
    /// Unicode Character Database spells it: `Cyrillic`, `Han`,
    /// `Old_Italic`. It is `Common` or `Inherited` for a character that
    /// belongs to no single script, and `Unknown` for a code point that is
    /// not assigned, is for private use or is a noncharacter.
    pub script: &'static str,
}

impl NonAsciiChar {
    /// The code point in the usual notation: `U+` and at least four
    /// upper-case hexadecimal digits, for example `U+0456`.
    pub fn code_point(&self) -> String {
        format!("U+{:04X}", u32::from(self.character))
    }

    /// The bytes of the character in UTF-8, each as two lower-case
    /// hexadecimal digits, separated by spaces: `d1 96` for U+0456.
    pub fn hex_bytes(&self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut buffer = [0; 4];
        let bytes = self.character.encode_utf8(&mut buffer).as_bytes();
        let mut out = String::with_capacity(bytes.len() * 3 - 1);
        for (index, &byte) in bytes.iter().enumerate() {
            if index > 0 {
                out.push(' ');
            }
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0x0F)]));
        }
        out
    }

    /// A short description in English, for showing to a person.
    ///
    /// For 28 characters the baseline has a description that names the
    /// Latin letter the character is commonly mistaken for, such as
    /// `Cyrillic 'X' (looks like Latin 'i')` with U+0456 in the place of
    /// the X. Those 28 are kept as they were. For every other character the
    /// description is the script name followed by `character`, for example
    /// `Han character`.
    ///
    /// The 28 are a short hand-made list and are not the confusables data:
    /// for what a character is confusable with, use
    /// [`Dataset::prototype`].
    pub fn description(&self) -> String {
        match resembles(self.character) {
            Some(Resemblance::Letter { script, latin }) => {
                format!("{script} '{}' (looks like Latin '{latin}')", self.character)
            }
            Some(Resemblance::ScriptG) => {
                "Latin Small Letter Script G (looks like 'g')".to_string()
            }
            None => format!("{} character", self.script),
        }
    }
}

/// What the baseline's description says about one of its 28 characters.
enum Resemblance {
    /// `<script> '<character>' (looks like Latin '<latin>')`.
    Letter {
        /// The word the baseline uses for the script.
        script: &'static str,
        /// The Latin letter.
        latin: char,
    },
    /// U+0261, which the baseline describes in words of its own.
    ScriptG,
}

/// The baseline's list of characters with a description of their own.
fn resembles(character: char) -> Option<Resemblance> {
    let (script, latin) = match character {
        '\u{430}' => ("Cyrillic", 'a'),
        '\u{435}' => ("Cyrillic", 'e'),
        '\u{43E}' => ("Cyrillic", 'o'),
        '\u{440}' => ("Cyrillic", 'p'),
        '\u{441}' => ("Cyrillic", 'c'),
        '\u{443}' => ("Cyrillic", 'y'),
        '\u{445}' => ("Cyrillic", 'x'),
        '\u{456}' => ("Cyrillic", 'i'),
        '\u{458}' => ("Cyrillic", 'j'),
        '\u{455}' => ("Cyrillic", 's'),
        '\u{501}' => ("Cyrillic", 'd'),
        '\u{261}' => return Some(Resemblance::ScriptG),
        '\u{578}' => ("Armenian", 'n'),
        '\u{561}' => ("Armenian", 'u'),
        '\u{391}' => ("Greek", 'A'),
        '\u{392}' => ("Greek", 'B'),
        '\u{395}' => ("Greek", 'E'),
        '\u{397}' => ("Greek", 'H'),
        '\u{399}' => ("Greek", 'I'),
        '\u{39A}' => ("Greek", 'K'),
        '\u{39C}' => ("Greek", 'M'),
        '\u{39D}' => ("Greek", 'N'),
        '\u{39F}' => ("Greek", 'O'),
        '\u{3A1}' => ("Greek", 'P'),
        '\u{3A4}' => ("Greek", 'T'),
        '\u{3A7}' => ("Greek", 'X'),
        '\u{396}' => ("Greek", 'Z'),
        '\u{3BF}' => ("Greek", 'o'),
        _ => return None,
    };
    Some(Resemblance::Letter { script, latin })
}

/// Lists the characters of `raw` that are not ASCII and gives the ASCII
/// form of the name.
///
/// Every string has a result. `raw` is not split into labels and is not
/// validated: a string that is no hostname at all is described just the
/// same, and its [`ascii`](HostnameEvidence::ascii) says why it has no
/// ASCII form.
///
/// ```
/// use confusable_domains::legacy::analyze_hostname;
///
/// // U+0430 is CYRILLIC SMALL LETTER A.
/// let evidence = analyze_hostname("\u{430}pple.example.com");
/// assert_eq!(evidence.ascii.as_deref(), Ok("xn--pple-43d.example.com"));
///
/// let character = &evidence.non_ascii[0];
/// assert_eq!(character.offset, 0);
/// assert_eq!(character.character, '\u{430}');
/// assert_eq!(character.code_point(), "U+0430");
/// assert_eq!(character.hex_bytes(), "d0 b0");
/// assert_eq!(character.script, "Cyrillic");
/// assert_eq!(character.description(), "Cyrillic '\u{430}' (looks like Latin 'a')");
///
/// assert!(analyze_hostname("example.com").non_ascii.is_empty());
/// ```
pub fn analyze_hostname(raw: &str) -> HostnameEvidence {
    let scripts = CodePointMapData::<Script>::new();
    let non_ascii = raw
        .char_indices()
        .filter(|(_, character)| !character.is_ascii())
        .map(|(offset, character)| NonAsciiChar {
            offset,
            character,
            script: script_name(scripts.get(character)),
        })
        .collect();
    HostnameEvidence {
        raw: raw.to_string(),
        ascii: uts46::to_ascii(raw),
        non_ascii,
    }
}

/// A label that has characters of more than one script. Returned by
/// [`mixed_script_label`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MixedScriptLabel {
    /// The position of the label in the name, counted from 0.
    pub index: usize,
    /// The label, in Normalization Form C.
    pub label: String,
    /// The scripts of the label's characters: the long names of the Script
    /// property values, each once, in ascending byte order. There are at
    /// least two.
    pub scripts: Vec<&'static str>,
}

/// Finds the first label of `host` that has characters of more than one
/// script.
///
/// The name is put in Normalization Form C and split at U+002E FULL STOP.
/// In each label, every character whose Script property is neither `Common`
/// nor `Inherited` counts with its script. ASCII digits and hyphens are
/// Common, but a script-specific digit or mark counts. The property is Script, not
/// Script_Extensions. A code point that is not assigned has the script
/// `Unknown`, and that counts as a script.
///
/// The result is `None` if no label has two scripts. A name whose labels
/// are each in one script gives `None` even if the labels differ from each
/// other.
///
/// ```
/// use confusable_domains::legacy::mixed_script_label;
///
/// // The second letter is U+0430, CYRILLIC SMALL LETTER A.
/// let found = mixed_script_label("www.p\u{430}ypal.com").unwrap();
/// assert_eq!(found.index, 1);
/// assert_eq!(found.label, "p\u{430}ypal");
/// assert_eq!(found.scripts, ["Cyrillic", "Latin"]);
///
/// assert_eq!(mixed_script_label("www.paypal.com"), None);
/// // U+0660 ARABIC-INDIC DIGIT ZERO has Script=Arabic.
/// assert_eq!(mixed_script_label("a\u{660}").unwrap().scripts, ["Arabic", "Latin"]);
/// ```
pub fn mixed_script_label(host: &str) -> Option<MixedScriptLabel> {
    let normalized = ComposingNormalizerBorrowed::new_nfc().normalize(host);
    let scripts = CodePointMapData::<Script>::new();
    for (index, label) in normalized.split('.').enumerate() {
        // The number of entries is bounded by the number of scripts.
        let mut found: Vec<Script> = Vec::new();
        for character in label.chars() {
            let script = scripts.get(character);
            if script == Script::Common || script == Script::Inherited {
                continue;
            }
            if !found.contains(&script) {
                found.push(script);
            }
        }
        if found.len() > 1 {
            let mut names: Vec<&'static str> = found.into_iter().map(script_name).collect();
            names.sort_unstable();
            return Some(MixedScriptLabel {
                index,
                label: label.to_string(),
                scripts: names,
            });
        }
    }
    None
}

/// Whether `a` can be turned into `b` by at most one edit: replacing one
/// character, inserting one, or removing one.
///
/// This is the test "the Levenshtein distance is at most 1", made in one
/// pass and without a table. Characters are Unicode scalar values, and the
/// comparison is exact: nothing is lower-cased or normalised. Swapping two
/// neighbouring characters is two edits.
///
/// ```
/// use confusable_domains::legacy::within_one_edit;
///
/// assert!(within_one_edit("github.com", "github.com"));
/// assert!(within_one_edit("github.com", "githuh.com"));
/// assert!(within_one_edit("github.com", "githubb.com"));
/// assert!(within_one_edit("github.com", "gthub.com"));
/// assert!(!within_one_edit("github.com", "gihtub.com"));
/// ```
pub fn within_one_edit(a: &str, b: &str) -> bool {
    let mut left = a.chars();
    let mut right = b.chars();
    // Skip what the two have in common at the start.
    loop {
        let (before_left, before_right) = (left.clone(), right.clone());
        match (left.next(), right.next()) {
            (Some(x), Some(y)) if x == y => {}
            _ => {
                left = before_left;
                right = before_right;
                break;
            }
        }
    }
    // The rest of each string, and the rest without its first character.
    let (rest_left, rest_right) = (left.as_str(), right.as_str());
    left.next();
    right.next();
    let (tail_left, tail_right) = (left.as_str(), right.as_str());
    match (rest_left.is_empty(), rest_right.is_empty()) {
        // The strings are equal.
        (true, true) => true,
        // One string is the other with characters added at the end: one
        // edit if exactly one was added.
        (false, true) => tail_left.is_empty(),
        (true, false) => tail_right.is_empty(),
        // They differ at this character. One replacement, or one character
        // removed from either side, must make the rest equal.
        (false, false) => {
            tail_left == tail_right || tail_left == rest_right || rest_left == tail_right
        }
    }
}

/// Borrows `text` as-is when it holds no upper-case ASCII letter, and
/// allocates its ASCII lower-case form otherwise.
fn ascii_lowercased(text: &str) -> std::borrow::Cow<'_, str> {
    if text.bytes().any(|byte| byte.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(text.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

/// Whether two names have equal skeletons, label by label.
///
/// ASCII letters are lower-cased first. Each name is then split at U+002E
/// FULL STOP, and the names are confusable if they have the same number of
/// labels and each label has the same [`skeleton`] as the label in the
/// same position of the other name. Two equal names are confusable in this
/// sense.
///
/// Only ASCII is lower-cased, and nothing else is mapped. To compare two
/// names as UTS #46 maps them, pass both through [`uts46::to_unicode`]
/// first.
///
/// ```
/// use confusable_domains::dataset::Dataset;
/// use confusable_domains::legacy::are_confusable;
///
/// let dataset = Dataset::embedded();
/// // U+0456 is CYRILLIC SMALL LETTER BYELORUSSIAN-UKRAINIAN I.
/// assert!(are_confusable(dataset, "g\u{456}thub.com", "GitHub.com"));
/// // The data lists "rn" as the look-alike of "m".
/// assert!(are_confusable(dataset, "rnicrosoft.com", "microsoft.com"));
/// assert!(!are_confusable(dataset, "github.com", "gitlab.com"));
/// ```
pub fn are_confusable(dataset: &Dataset, a: &str, b: &str) -> bool {
    let mut right = b.split('.');
    for left in a.split('.') {
        let Some(other) = right.next() else {
            return false;
        };
        if !left.eq_ignore_ascii_case(other)
            && skeleton(dataset, &ascii_lowercased(left))
                != skeleton(dataset, &ascii_lowercased(other))
        {
            return false;
        }
    }
    right.next().is_none()
}

/// How a hostname resembles a known name. Part of a [`ConfusableMatch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MatchKind {
    /// The two names have equal skeletons, label by label: see
    /// [`are_confusable`].
    Skeleton,
    /// The two names are one edit apart: see [`within_one_edit`] and the
    /// two length conditions of [`confusable_match`].
    OneEdit,
}

/// The entry of the caller's list that a hostname resembles. Returned by
/// [`confusable_match`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct ConfusableMatch<'a> {
    /// The position of the entry in the list, counted from 0.
    pub index: usize,
    /// The entry, as the list has it.
    pub known: &'a str,
    /// How the hostname resembles it.
    pub kind: MatchKind,
}

/// The shortest known name, in bytes, that [`confusable_match`] compares by
/// edit distance. One edit between short names is too common to mean
/// anything: `ghcr.io` and `gcr.io` are both real.
pub const ONE_EDIT_MIN_KNOWN_LEN: usize = 8;

/// The largest difference in length, in bytes, between a hostname and a
/// known name that [`confusable_match`] compares by edit distance.
pub const ONE_EDIT_MAX_LEN_DIFFERENCE: usize = 3;

/// Finds the first entry of `known` that `host` resembles without being
/// equal to it.
///
/// ASCII letters are lower-cased in `host` and in every entry before
/// anything is compared. The entries are tried in order, and for each one:
///
/// 1. If it equals `host`, it is passed over: a name does not resemble
///    itself.
/// 2. If the two have equal skeletons label by label, as
///    [`are_confusable`] says, the result is this entry with
///    [`MatchKind::Skeleton`].
/// 3. If the entry is at least [`ONE_EDIT_MIN_KNOWN_LEN`] bytes long, the
///    lengths of the two differ by at most [`ONE_EDIT_MAX_LEN_DIFFERENCE`]
///    bytes, and the two are [`within_one_edit`] of each other as whole
///    names, the result is this entry with [`MatchKind::OneEdit`].
///
/// The first entry that matches either way is returned, so an entry one
/// edit away comes before a later entry with an equal skeleton. `None`
/// means that no entry matched.
///
/// The list is the caller's. This crate has no list of well-known names,
/// and a name that is not on the list is never reported.
///
/// Names are compared as they are given. Nothing but ASCII case is mapped,
/// and a label that begins with `xn--` is not decoded: it is compared as
/// the ASCII text it is. To compare what the names stand for, pass the
/// hostname and the entries through
/// [`uts46::to_unicode`] first.
///
/// ```
/// use confusable_domains::dataset::Dataset;
/// use confusable_domains::legacy::{confusable_match, MatchKind};
/// use confusable_domains::uts46;
///
/// let dataset = Dataset::embedded();
/// let known = ["example.com", "github.com"];
///
/// let found = confusable_match(dataset, "githuh.com", &known).unwrap();
/// assert_eq!((found.index, found.known, found.kind), (1, "github.com", MatchKind::OneEdit));
///
/// // The name itself, in any ASCII case, is not a match.
/// assert_eq!(confusable_match(dataset, "GitHub.com", &known), None);
/// assert_eq!(confusable_match(dataset, "unrelated.example", &known), None);
///
/// // An `xn--` label is compared as written, so decode it first. This one
/// // stands for "github" with U+0456 as its second letter.
/// let host = "xn--gthub-n2e.com";
/// assert_eq!(confusable_match(dataset, host, &known), None);
/// let (decoded, result) = uts46::to_unicode(host);
/// assert_eq!(result, Ok(()));
/// let found = confusable_match(dataset, &decoded, &known).unwrap();
/// assert_eq!((found.known, found.kind), ("github.com", MatchKind::Skeleton));
/// ```
pub fn confusable_match<'a, S: AsRef<str>>(
    dataset: &Dataset,
    host: &str,
    known: &'a [S],
) -> Option<ConfusableMatch<'a>> {
    if known.is_empty() {
        return None;
    }
    let host = ascii_lowercased(host);
    let dots = |name: &str| name.bytes().filter(|&b| b == b'.').count();
    let host_dots = dots(&host);
    let mut labels = None;
    for (index, entry) in known.iter().enumerate() {
        let entry = entry.as_ref();
        if entry.eq_ignore_ascii_case(&host) {
            continue;
        }
        // Don't allocate per label for names with different label counts.
        // Reuse a skeleton only when a candidate reaches that label.
        let same = dots(entry) == host_dots && {
            let labels = labels.get_or_insert_with(|| {
                host.split('.')
                    .map(|label| (label, None))
                    .collect::<Vec<_>>()
            });
            entry
                .split('.')
                .zip(labels.iter_mut())
                .all(|(other, (label, cached))| {
                    label.eq_ignore_ascii_case(other)
                        || *cached.get_or_insert_with(|| skeleton(dataset, label))
                            == skeleton(dataset, &ascii_lowercased(other))
                })
        };
        let kind = if same {
            MatchKind::Skeleton
        } else if entry.len() >= ONE_EDIT_MIN_KNOWN_LEN
            && entry.len().abs_diff(host.len()) <= ONE_EDIT_MAX_LEN_DIFFERENCE
            && within_one_edit(&host, &ascii_lowercased(entry))
        {
            MatchKind::OneEdit
        } else {
            continue;
        };
        return Some(ConfusableMatch {
            index,
            known: entry,
            kind,
        });
    }
    None
}
