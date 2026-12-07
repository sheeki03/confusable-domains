// SPDX-License-Identifier: AGPL-3.0-only

//! The versions a build of the crate works with.

use std::fmt;

use crate::dataset;

/// The Unicode version of every Unicode-dependent result: the version of
/// the ICU4X data the dependency requirements select, and of the dataset
/// compiled into the crate.
const UNICODE_VERSION: &str = "17.0.0";

/// The four versions that decide what this crate returns. See [`versions`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Versions {
    /// The version of this crate, as its manifest states it, for example
    /// `0.1.0`. It follows Semantic Versioning.
    pub crate_version: &'static str,
    /// The dataset version of the dataset compiled into the crate: the
    /// value [`Dataset::dataset_version`](dataset::Dataset::dataset_version)
    /// gives for [`Dataset::embedded`](dataset::Dataset::embedded). It goes
    /// up each time different content is published.
    pub dataset_version: u32,
    /// The version of the data file format the compiled-in dataset is
    /// written in, which is also the only format version this crate reads:
    /// [`dataset::FORMAT_VERSION`].
    pub dataset_format_version: u32,
    /// The Unicode version, as `major.minor.update`. It is the version of
    /// the compiled-in dataset and of the character properties and
    /// normalisation data the crate takes from ICU4X.
    pub unicode_version: &'static str,
}

impl fmt::Display for Versions {
    /// One line that names all four, for a log or a report:
    /// `confusable-domains 0.1.0, dataset version 1, dataset format version
    /// 1, Unicode 17.0.0`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "confusable-domains {}, dataset version {}, dataset format version {}, Unicode {}",
            self.crate_version,
            self.dataset_version,
            self.dataset_format_version,
            self.unicode_version
        )
    }
}

/// The versions this build of the crate works with: the crate, the dataset
/// compiled into it, the dataset format, and Unicode.
///
/// Two results of this crate can be compared only if they were computed
/// with the same Unicode version and, where a dataset is involved, the same
/// dataset version. A skeleton or a validation result that is stored should
/// be stored with these values, and computed again when one of them
/// changes.
///
/// ```
/// use confusable_domains::dataset::Dataset;
///
/// let versions = confusable_domains::versions();
/// assert_eq!(versions.crate_version, env!("CARGO_PKG_VERSION"));
/// assert_eq!(versions.unicode_version, "17.0.0");
///
/// // The dataset values describe the dataset compiled into the crate.
/// let embedded = Dataset::embedded();
/// assert_eq!(versions.dataset_version, embedded.dataset_version());
/// assert_eq!(versions.dataset_format_version, embedded.format_version());
/// assert_eq!(versions.unicode_version, embedded.unicode_version());
/// ```
///
/// # A dataset loaded at run time
///
/// The dataset values are those of the compiled-in dataset. A dataset
/// loaded with [`Dataset::from_verified`](dataset::Dataset::from_verified)
/// states its own versions. Its Unicode version should equal
/// `unicode_version` here: the functions that take a dataset combine it
/// with ICU4X data, and with a dataset from another Unicode version the
/// result mixes the two. The crate does not refuse such a dataset; the
/// check is the caller's:
///
/// ```
/// use confusable_domains::dataset::Dataset;
///
/// fn usable(dataset: &Dataset) -> bool {
///     dataset.unicode_version() == confusable_domains::versions().unicode_version
/// }
/// assert!(usable(Dataset::embedded()));
/// ```
pub const fn versions() -> Versions {
    Versions {
        crate_version: env!("CARGO_PKG_VERSION"),
        dataset_version: dataset::EMBEDDED_DATASET_VERSION,
        dataset_format_version: dataset::FORMAT_VERSION,
        unicode_version: UNICODE_VERSION,
    }
}

#[cfg(test)]
mod tests {
    use icu_properties::props::GeneralCategory;
    use icu_properties::CodePointMapData;

    use super::*;
    use crate::dataset::Dataset;

    #[test]
    fn the_crate_version_is_the_one_in_the_manifest() {
        // Read from the manifest text, not through the same macro.
        let manifest = include_str!("../Cargo.toml");
        let package = manifest
            .split("[package]")
            .nth(1)
            .and_then(|rest| rest.split("\n[").next())
            .expect("the manifest has a package table");
        let stated: Vec<&str> = package
            .lines()
            .filter_map(|line| line.strip_prefix("version = \""))
            .filter_map(|rest| rest.strip_suffix('"'))
            .collect();
        assert_eq!(stated, [versions().crate_version]);
        // Three numbers, and perhaps a pre-release part.
        let core = versions()
            .crate_version
            .split('-')
            .next()
            .expect("splitting gives at least one piece");
        let numbers: Vec<&str> = core.split('.').collect();
        assert_eq!(numbers.len(), 3, "{core:?}");
        for number in numbers {
            assert!(
                !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()),
                "{core:?}"
            );
        }
    }

    #[test]
    fn a_crate_that_carries_the_dataset_is_not_a_0_0_version() {
        // Version 0.0.1 reserves the name of the crate and has no dataset.
        // This crate has one compiled in, so it must not be published under
        // a 0.0 version: the first version that carries the dataset is
        // 0.1.0-alpha.1.
        assert_eq!(Dataset::embedded().prototype('\u{430}'), Some("a"));
        let version = versions().crate_version;
        assert!(
            !version.starts_with("0.0."),
            "version {version} carries the dataset; 0.0 versions have none"
        );
    }

    #[test]
    fn the_dataset_versions_are_those_of_the_embedded_dataset() {
        // The constants behind `versions` against the header of the data
        // file, as the parser reads it.
        let embedded = Dataset::embedded();
        let versions = versions();
        assert_eq!(versions.dataset_version, embedded.dataset_version());
        assert_eq!(versions.dataset_format_version, embedded.format_version());
        assert_eq!(versions.unicode_version, embedded.unicode_version());
        assert_eq!(versions.dataset_version, 1);
        assert_eq!(versions.dataset_format_version, 1);
        assert_eq!(versions.unicode_version, "17.0.0");
    }

    #[test]
    fn the_icu4x_data_is_the_stated_unicode_version() {
        // Each Unicode version assigns code points the one before left
        // unassigned, and none is ever taken back. U+088F was first
        // assigned in Unicode 17.0 and U+0558 in Unicode 18.0, so data in
        // which the first is assigned and the second is not is 17.0. The
        // conformance suite `unicode_version_lock` makes the same check for
        // every code point; this one runs with the crate's own tests.
        assert_eq!(versions().unicode_version, "17.0.0");
        let general_category = CodePointMapData::<GeneralCategory>::new();
        assert_eq!(
            general_category.get('\u{88F}'),
            GeneralCategory::OtherLetter,
            "the ICU4X data is older than Unicode 17.0"
        );
        assert_eq!(
            general_category.get('\u{558}'),
            GeneralCategory::Unassigned,
            "the ICU4X data is newer than Unicode 17.0"
        );
    }

    #[test]
    fn versions_can_be_used_in_a_constant() {
        const VERSIONS: Versions = versions();
        assert_eq!(VERSIONS, versions());
    }

    #[test]
    fn the_display_form_names_all_four() {
        let shown = Versions {
            crate_version: "1.2.3",
            dataset_version: 4,
            dataset_format_version: 5,
            unicode_version: "17.0.0",
        }
        .to_string();
        assert_eq!(
            shown,
            "confusable-domains 1.2.3, dataset version 4, dataset format version 5, Unicode 17.0.0"
        );
        assert!(versions().to_string().starts_with("confusable-domains "));
    }
}
