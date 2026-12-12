// SPDX-License-Identifier: AGPL-3.0-only

//! Detection of domain names that look like other domain names: IDN
//! homographs and confusable characters.
//!
//! An internationalised domain name can be written so that it looks like
//! another name: with a Cyrillic letter in the place of a Latin one, or
//! with right-to-left text that is displayed in another order than it is
//! stored in. This crate has the pieces a program needs to look into such
//! a name:
//!
//! - it reads a name the lenient way of UTS #46, which maps a name before
//!   it checks it ([`uts46`]), and the strict way of the IDNA2008 RFCs
//!   ([`idna2008`]);
//! - it converts between the Unicode form of a name and its `xn--` form
//!   (the two modules above, and [`punycode`] for one label);
//! - it computes the skeleton of UTS #39, which is equal for two strings
//!   that look alike ([`skeleton`]);
//! - it takes its confusables data and its IDNA2008 categories from one
//!   versioned dataset, built from Unicode's own data files ([`dataset`]).
//!
//! # Evidence, not a verdict
//!
//! The crate reports what it finds and decides nothing. It says what a
//! name decodes to, whether the name is valid and which rule it breaks,
//! which characters it holds, and whether it has the same skeleton as
//! another name. It never says that a name is malicious, and it never says
//! that a name is safe.
//!
//! The reason is that the same evidence means different things in
//! different places. Equal skeletons show that Unicode's data lists two
//! strings as look-alikes, not that one was made to imitate the other. A
//! label that mixes scripts is ordinary in Japanese. A name that fails
//! strict validation may still resolve. What to do about any of it depends
//! on what the caller knows and the crate does not: which names matter,
//! and what a mistake costs in each direction.
//!
//! So the crate has no list of well-known names, no score and no
//! threshold, and it never touches the network.
//!
//! # The modules
//!
//! | Module | What it gives |
//! |---|---|
//! | [`uts46`] | ToUnicode and ToASCII of UTS #46, non-transitional, with every check on |
//! | [`idna2008`] | Strict IDNA2008 validation with no mapping |
//! | [`punycode`] | The raw Punycode codec of RFC 3492 |
//! | [`skeleton`] | The skeletons of UTS #39, including the bidirectional skeleton |
//! | [`dataset`] | The dataset: its parser, its lookups and its signature check |
//! | [`legacy`] | Three checks carried over from the code this crate started from |
//!
//! [`versions`] says which crate, dataset and Unicode versions a build
//! works with.
//!
//! ## `uts46`: the lenient reading
//!
//! [`uts46::to_unicode`] and [`uts46::to_ascii`] map a name first, upper
//! case to lower case and compatibility forms to plain ones, and then
//! check it, with every check of UTS #46 on.
//!
//! That is stricter than the WHATWG URL Standard that browsers follow,
//! which leaves out the STD3 ASCII rules, the hyphen checks and the DNS
//! length check. An error here does not mean that a browser refuses the
//! name: `a_b.example` and `ab--cd.example` are errors here and hosts that
//! the URL Standard accepts.
//!
//! ```
//! use confusable_domains::uts46;
//!
//! // U+00FC is LATIN SMALL LETTER U WITH DIAERESIS.
//! assert_eq!(
//!     uts46::to_ascii("B\u{FC}cher.example"),
//!     Ok("xn--bcher-kva.example".to_string())
//! );
//! let (unicode, result) = uts46::to_unicode("XN--BCHER-KVA.example");
//! assert_eq!(unicode, "b\u{FC}cher.example");
//! assert_eq!(result, Ok(()));
//! ```
//!
//! ## `idna2008`: the strict reading
//!
//! [`idna2008::validate`] maps nothing. It accepts a name only if the
//! name, exactly as written, is one that RFC 5890 to RFC 5893 allow, and
//! otherwise it names the first rule the name breaks.
//!
//! ```
//! use confusable_domains::idna2008::{validate, Idna2008Error};
//!
//! let name = validate("b\u{FC}cher.example").unwrap();
//! assert_eq!(name.ascii(), "xn--bcher-kva.example");
//! assert_eq!(name.unicode(), "b\u{FC}cher.example");
//!
//! // An upper-case letter is a DISALLOWED character.
//! assert_eq!(
//!     validate("B\u{FC}cher.example"),
//!     Err(Idna2008Error::Disallowed { label: 0, code_point: 'B' })
//! );
//! ```
//!
//! ## `punycode`: one label
//!
//! [`punycode::encode`] and [`punycode::decode`] convert one string and
//! know nothing of the `xn--` prefix or of any rule for names.
//!
//! ```
//! use confusable_domains::punycode;
//!
//! assert_eq!(punycode::encode("b\u{FC}cher"), Ok("bcher-kva".to_string()));
//! assert_eq!(punycode::decode("bcher-kva"), Ok("b\u{FC}cher".to_string()));
//! ```
//!
//! ## `skeleton`: what looks alike
//!
//! [`skeleton::skeleton`] gives a key for comparison: two strings are
//! confusable, in the sense of UTS #39, when their skeletons are equal. A
//! skeleton is not a name and is not for display. For a domain name, take
//! the skeleton of each label on its own.
//!
//! ```
//! use confusable_domains::dataset::Dataset;
//! use confusable_domains::skeleton::skeleton;
//!
//! let dataset = Dataset::embedded();
//! // The second letter is U+0430, CYRILLIC SMALL LETTER A.
//! assert_eq!(skeleton(dataset, "p\u{430}ypal"), skeleton(dataset, "paypal"));
//! assert_ne!(skeleton(dataset, "paypal"), skeleton(dataset, "paypol"));
//! ```
//!
//! ## `dataset`: the data behind it
//!
//! A [`dataset::Dataset`] holds the confusables map of UTS #39 and the
//! IDNA2008 category of every code point. One is compiled into the crate.
//! Another can be loaded at run time, after its minisign signature has
//! been checked against a public key the caller supplies.
//! The embedded data is verified once against [`dataset::RELEASE_PUBLIC_KEY`].
//! For external data, also check compatibility with [`versions`] and enforce
//! a minimum dataset version to guard against rollback.
//!
//! ```
//! use confusable_domains::dataset::{Dataset, Idna2008Category};
//!
//! let dataset = Dataset::embedded();
//! assert_eq!(dataset.dataset_version(), 1);
//! assert_eq!(dataset.unicode_version(), "17.0.0");
//! assert_eq!(dataset.prototype('\u{430}'), Some("a"));
//! assert_eq!(dataset.idna2008_category(0x41), Idna2008Category::Disallowed);
//! ```
//!
//! ## `legacy`: the checks this crate started from
//!
//! The [`legacy`] module keeps three checks of the program this crate was
//! taken out of, returning plain evidence: the non-ASCII characters of a
//! hostname, the first label that mixes scripts, and the first name on a
//! list of the caller's that a hostname resembles.
//!
//! ```
//! use confusable_domains::dataset::Dataset;
//! use confusable_domains::legacy::{confusable_match, mixed_script_label, MatchKind};
//!
//! // The second letter is U+0456, CYRILLIC SMALL LETTER
//! // BYELORUSSIAN-UKRAINIAN I.
//! let host = "g\u{456}thub.com";
//!
//! let known = ["example.com", "github.com"];
//! let found = confusable_match(Dataset::embedded(), host, &known).unwrap();
//! assert_eq!((found.known, found.kind), ("github.com", MatchKind::Skeleton));
//!
//! let mixed = mixed_script_label(host).unwrap();
//! assert_eq!(mixed.scripts, ["Cyrillic", "Latin"]);
//! ```
//!
//! # From a name to its evidence
//!
//! The modules are made to be used one after the other. This reads a name
//! the lenient way, validates the result strictly, and compares it with a
//! name the caller cares about:
//!
//! ```
//! use confusable_domains::dataset::Dataset;
//! use confusable_domains::{idna2008, legacy, uts46};
//!
//! // As typed or pasted. The fifth character is U+0430, CYRILLIC SMALL
//! // LETTER A.
//! let input = "PAYP\u{430}L.com";
//!
//! // 1. The lenient reading: mapped, here to lower case, then checked.
//! let (name, mapped) = uts46::to_unicode(input);
//! assert_eq!(mapped, Ok(()));
//! assert_eq!(name, "payp\u{430}l.com");
//!
//! // 2. The strict reading: the mapped name is valid IDNA2008.
//! let valid = idna2008::validate(&name).unwrap();
//! assert_eq!(valid.ascii(), "xn--paypl-7ve.com");
//!
//! // 3. What it looks like: the same skeleton as another name.
//! assert!(legacy::are_confusable(Dataset::embedded(), &name, "paypal.com"));
//! ```
//!
//! None of the three steps says that the name is an attack. Together they
//! say that it is a valid name, that it is not `paypal.com`, and that
//! Unicode's data has it as a look-alike of `paypal.com`.
//!
//! # One Unicode version
//!
//! Every result that depends on Unicode comes from one Unicode version,
//! 17.0.0. Character properties and normalisation come from the ICU4X
//! crates in version 2.1, whose data is Unicode 17.0, and the dataset
//! compiled into the crate is built from the Unicode 17.0.0 data files.
//! The crate's dependency requirements hold a build to that ICU4X
//! version, also when dependencies are resolved afresh. Results are not
//! stable across Unicode versions, so a stored skeleton or a stored
//! validation result is to be computed again when the version changes;
//! [`versions`] returns the versions to store with it.
//!
//! # What the crate is tested against
//!
//! The repository holds conformance suites that run against pinned copies
//! of the Unicode and IANA files, with exact counts: all 6,391 tests of
//! `IdnaTestV2.txt` for UTS #46, the subset of that file prescribed for
//! IDNA2008, the RFC 5892 category of all 1,114,112 code points, the 19
//! samples of RFC 3492, and every mapping of `confusables.txt`.
//! `docs/conformance.md` in the repository defines each suite, and
//! `docs/dataset-format.md` defines the data file. The suites are not
//! part of the published crate, because the files they read are not.
//!
//! # What the crate does and does not do
//!
//! - It does no input or output. It opens no file, makes no network
//!   request and looks nothing up in the DNS. A dataset to be loaded at
//!   run time is passed in as bytes.
//! - It has no `unsafe` code.
//! - It has no Cargo features. The minimum supported Rust version is
//!   1.83.
//! - It does not know which names are important, and it applies no
//!   registry's policy. A name that is valid here is one the protocol
//!   allows.
//! - It compares by Unicode's confusables data. Two strings that look
//!   alike in some font and are not in that data have different
//!   skeletons.
//!
//! # Licence
//!
//! The code is under the GNU Affero General Public License, version 3
//! only. The dataset compiled into the crate is derived from Unicode data
//! files and is under the Unicode License v3. Documentation is CC BY 4.0;
//! code examples follow the code licence. See `LICENSE`, `NOTICE`,
//! `LICENSES/CC-BY-4.0.txt` and `LICENSES/Unicode-3.0.txt`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod dataset;
pub mod idna2008;
pub mod legacy;
pub mod punycode;
pub mod skeleton;
pub mod uts46;

mod versions;

pub use versions::{versions, Versions};

/// The crate's `README.md`, so that the example in it is compiled and run
/// with the documentation tests. It exists only while those are built.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
