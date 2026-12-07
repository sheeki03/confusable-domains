// SPDX-License-Identifier: AGPL-3.0-only

//! What must be true of the repository before a release is made.
//!
//! The release workflow starts with `check-release <tag>`, before it builds
//! or creates anything. The command fails, naming everything that is
//! missing, unless
//!
//! - the tag is `data-v<N>` with `N` the dataset version of the committed
//!   data file, or `v<version>` with the version of the library crate;
//! - the data file and the manifest each have a signature file next to
//!   them, the same name with `.minisig` appended, that has the form of a
//!   prehashed Ed25519 minisign signature;
//! - `KEYS.md` holds the public key in use.
//!
//! It does not verify the signatures. The workflow does that next, with the
//! minisign command-line tool, as `docs/verify.md` describes; `release-key`
//! prints the key for it.
//!
//! `release-notes <tag>` prints the text that opens the notes of a release:
//! the versions the release belongs to, why the data is Unicode 17.0.0, and
//! which IANA tables the tests use. The workflow puts the digests of the
//! released files after it.
//!
//! # How `KEYS.md` marks the key in use
//!
//! The key stands in a fenced code block of its own whose info string is
//! `minisign-public-key`, with the key as the block's only line. The file
//! must hold exactly one such block. A key that has been replaced keeps its
//! entry in the file, without such a block.

use std::fs;
use std::io;
use std::path::Path;

use crate::dataset;
use crate::report::{header_versions, package_version};

/// The info string of the code block in `KEYS.md` that holds the key in use.
pub const KEY_BLOCK: &str = "minisign-public-key";

/// The file that publishes the key, relative to the workspace root.
pub const KEYS_FILE: &str = "KEYS.md";

/// What a tag says is being released.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tag {
    /// `data-v<N>`: dataset version `N`.
    Dataset(String),
    /// `v<version>`: that version of the library crate.
    Crate(String),
}

/// Reads a tag name. `None` if it has neither of the two forms.
pub fn parse_tag(tag: &str) -> Option<Tag> {
    if let Some(version) = tag.strip_prefix("data-v") {
        return Some(Tag::Dataset(version.to_string()));
    }
    tag.strip_prefix('v')
        .map(|version| Tag::Crate(version.to_string()))
}

/// The public key in use, from the text of `KEYS.md`.
///
/// # Errors
///
/// A sentence that says what is wrong: the file has no block marked
/// [`KEY_BLOCK`], it has more than one, the block is not one line, or the
/// line is not an Ed25519 minisign public key.
pub fn release_key(keys: &str) -> Result<String, String> {
    let opening = format!("```{KEY_BLOCK}");
    let lines: Vec<&str> = keys.lines().collect();
    let blocks: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| **line == opening)
        .map(|(index, _)| index)
        .collect();
    let start = match blocks.as_slice() {
        [] => {
            return Err(format!(
                "no release key: the file has no code block marked `{KEY_BLOCK}`"
            ))
        }
        [start] => *start,
        _ => {
            return Err(format!(
                "{} code blocks are marked `{KEY_BLOCK}`; exactly one key is in use",
                blocks.len()
            ))
        }
    };
    let key = lines.get(start + 1).copied().unwrap_or_default();
    if lines.get(start + 2).copied() != Some("```") {
        return Err(format!(
            "the `{KEY_BLOCK}` block must hold one line, the key, and then close"
        ));
    }
    if !is_ed25519_public_key(key) {
        return Err(format!(
            "the `{KEY_BLOCK}` block does not hold an Ed25519 minisign public key: 56 \
             characters of base64 that begin with `RW`"
        ));
    }
    Ok(key.to_string())
}

/// Whether `text` has the form of a minisign Ed25519 public key.
///
/// Such a key is 42 bytes in base64: the two bytes `Ed`, eight bytes of key
/// identifier and the 32 bytes of the key. That is 56 characters with no
/// padding, and the two bytes `Ed` make the first two characters `RW`.
fn is_ed25519_public_key(text: &str) -> bool {
    text.len() == 56 && text.starts_with("RW") && text.bytes().all(is_base64)
}

fn is_base64(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/'
}

/// Checks that `text` has the form of a prehashed Ed25519 minisign
/// signature file: an untrusted comment, the signature, a trusted comment
/// and the signature of the two.
///
/// This looks at the form only. Whether the signature holds is for
/// minisign to say.
///
/// # Errors
///
/// A sentence that says what is wrong with the file.
pub fn check_signature_form(text: &str) -> Result<(), String> {
    let mut lines: Vec<&str> = text.lines().collect();
    // Empty lines after the signature change nothing.
    while lines.len() > 4 && lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let [untrusted, signature, trusted, global] = lines.as_slice() else {
        return Err(format!(
            "a minisign signature file has four lines, and this has {}",
            lines.len()
        ));
    };
    if !untrusted.starts_with("untrusted comment: ") {
        return Err("the first line is not `untrusted comment: …`".to_string());
    }
    if !trusted.starts_with("trusted comment: ") {
        return Err("the third line is not `trusted comment: …`".to_string());
    }
    // The first two bytes of a signature name its algorithm: `ED` for a
    // prehashed Ed25519 signature, which is `RU` in base64, and `Ed` for a
    // legacy one, which is `RW`.
    if signature.starts_with("RW") {
        return Err(
            "the signature is in minisign's legacy mode; the library accepts prehashed \
             signatures only, so sign without `-l`"
                .to_string(),
        );
    }
    if !signature.starts_with("RU") {
        return Err(
            "the second line is not an Ed25519 signature; the library reads no other kind, \
             so sign with an Ed25519 key (`minisign -E`)"
                .to_string(),
        );
    }
    // An Ed25519 signature line is 74 bytes: two for the algorithm, eight
    // for the key identifier and 64 for the signature. In base64 that is 99
    // characters and one of padding. The last line is a signature of 64
    // bytes: 86 characters and two of padding.
    let base64 = |line: &str, characters: usize, padding: &str| {
        line.len() == characters + padding.len()
            && line.ends_with(padding)
            && line.bytes().take(characters).all(is_base64)
    };
    if !base64(signature, 99, "=") {
        return Err("the second line is not a complete Ed25519 signature".to_string());
    }
    if !base64(global, 86, "==") {
        return Err("the fourth line is not the signature of the trusted comment".to_string());
    }
    Ok(())
}

/// What `check-release` found, for printing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// What the tag releases.
    pub tag: Tag,
    /// The version of the library crate.
    pub crate_version: String,
    /// The dataset version of the committed data file.
    pub dataset_version: String,
    /// The files a release attaches from the dataset directory, relative to
    /// the workspace root: the data file, the manifest and their signatures.
    pub files: Vec<String>,
    /// The public key in use.
    pub public_key: String,
}

/// Checks that the repository at `root` can be released under `tag`.
///
/// # Errors
///
/// Every problem found, one per line, in a message that says a release
/// cannot be made.
pub fn check(root: &Path, tag: &str) -> Result<Release, String> {
    let mut problems: Vec<String> = Vec::new();

    let data_dir = root.join(dataset::COMMITTED_DIR);
    let names = [dataset::data_file_name(), dataset::manifest_file_name()];
    let mut files = Vec::new();
    let mut dataset_version = String::new();
    for name in &names {
        let rel = format!("{}/{name}", dataset::COMMITTED_DIR);
        match fs::read(data_dir.join(name)) {
            Ok(bytes) => {
                if *name == names[0] {
                    match header_versions(&bytes) {
                        Ok((_, version, _)) => dataset_version = version,
                        Err(problem) => problems.push(format!("{rel}: {problem}")),
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                problems.push(format!("{rel}: the file is missing"));
            }
            Err(e) => problems.push(format!("{rel}: cannot read: {e}")),
        }
        files.push(rel);
    }
    for name in &names {
        let rel = format!("{}/{name}.minisig", dataset::COMMITTED_DIR);
        match fs::read_to_string(root.join(&rel)) {
            Ok(text) => {
                if let Err(problem) = check_signature_form(&text) {
                    problems.push(format!("{rel}: {problem}"));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                problems.push(format!("{rel}: the signature file is missing"));
            }
            Err(e) => problems.push(format!("{rel}: cannot read: {e}")),
        }
        files.push(rel);
    }

    let mut public_key = String::new();
    match fs::read_to_string(root.join(KEYS_FILE)) {
        Ok(keys) => match release_key(&keys) {
            Ok(key) => public_key = key,
            Err(problem) => problems.push(format!("{KEYS_FILE}: {problem}")),
        },
        Err(e) => problems.push(format!("{KEYS_FILE}: cannot read: {e}")),
    }

    let manifest_rel = "crates/confusable-domains/Cargo.toml";
    let crate_version = match fs::read_to_string(root.join(manifest_rel)) {
        Ok(manifest) => package_version(&manifest).unwrap_or_else(|| {
            problems.push(format!("{manifest_rel}: no package version"));
            String::new()
        }),
        Err(e) => {
            problems.push(format!("{manifest_rel}: cannot read: {e}"));
            String::new()
        }
    };

    let parsed = parse_tag(tag);
    match &parsed {
        None => problems.push(format!(
            "the tag `{tag}` is neither `data-v<dataset version>` nor `v<crate version>`"
        )),
        Some(Tag::Dataset(version)) => {
            if !dataset_version.is_empty() && *version != dataset_version {
                problems.push(format!(
                    "the tag `{tag}` names dataset version `{version}`, and the committed data \
                     file is dataset version {dataset_version}"
                ));
            }
        }
        Some(Tag::Crate(version)) => {
            if !crate_version.is_empty() && *version != crate_version {
                problems.push(format!(
                    "the tag `{tag}` names version `{version}`, and the crate is version \
                     {crate_version}"
                ));
            }
        }
    }

    match parsed {
        Some(tag) if problems.is_empty() => Ok(Release {
            tag,
            crate_version,
            dataset_version,
            files,
            public_key,
        }),
        _ => Err(format!(
            "no release can be made from this state of the repository:\n  {}\n\
             A release needs the data file and the manifest, a signature file for each, and \
             the public key in {KEYS_FILE}. docs/verify.md says what they are.",
            problems.join("\n  ")
        )),
    }
}

/// The Unicode version that the reason in [`notes`] is written for.
const NOTES_UNICODE_VERSION: &str = "17.0.0";

/// The newest IANA table there is, which the sentence in [`notes`] names.
const NOTES_NEWEST_IANA_TABLE: &str = "12.0.0";

/// `items` as a list in a sentence: `a`, `a and b`, `a, b and c`.
fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The text that opens the notes of a release made under `tag` from the
/// repository at `root`: what is released, the versions it belongs to, why
/// the data is Unicode 17.0.0, and which IANA tables the tests use.
///
/// The versions are read from the repository: the header of the committed
/// data file, the manifest of the crate, and the IANA tables pinned under
/// `data/sources`. The signatures and the key are not looked at; that is
/// [`check`]'s business.
///
/// # Errors
///
/// A message if the tag does not fit the versions in the repository, if a
/// version cannot be read, or if the data file is for another Unicode
/// version than the one the reason is written for.
pub fn notes(root: &Path, tag: &str) -> Result<String, String> {
    let data_rel = format!("{}/{}", dataset::COMMITTED_DIR, dataset::data_file_name());
    let data = fs::read(root.join(&data_rel)).map_err(|e| format!("{data_rel}: {e}"))?;
    let (format_version, dataset_version, unicode_version) =
        header_versions(&data).map_err(|problem| format!("{data_rel}: {problem}"))?;

    let manifest_rel = "crates/confusable-domains/Cargo.toml";
    let manifest =
        fs::read_to_string(root.join(manifest_rel)).map_err(|e| format!("{manifest_rel}: {e}"))?;
    let crate_version =
        package_version(&manifest).ok_or_else(|| format!("{manifest_rel}: no package version"))?;

    let released = match parse_tag(tag) {
        Some(Tag::Dataset(version)) if version == dataset_version => {
            format!("dataset version {version} of `confusable-domains`")
        }
        Some(Tag::Crate(version)) if version == crate_version => {
            format!("version {version} of the `confusable-domains` crate")
        }
        Some(Tag::Dataset(version)) => {
            return Err(format!(
                "the tag `{tag}` names dataset version `{version}`, and the committed data \
                 file is dataset version {dataset_version}"
            ));
        }
        Some(Tag::Crate(version)) => {
            return Err(format!(
                "the tag `{tag}` names version `{version}`, and the crate is version \
                 {crate_version}"
            ));
        }
        None => {
            return Err(format!(
                "the tag `{tag}` is neither `data-v<dataset version>` nor `v<crate version>`"
            ));
        }
    };

    if unicode_version != NOTES_UNICODE_VERSION {
        return Err(format!(
            "the release notes say why the data is Unicode {NOTES_UNICODE_VERSION}, and the \
             data file is Unicode {unicode_version}: the reason in `release::notes` has to be \
             written again"
        ));
    }
    let iana = dataset::pinned_iana_table_versions(&root.join("data/sources"))?;
    if iana.last().map(String::as_str) != Some(NOTES_NEWEST_IANA_TABLE) {
        return Err(format!(
            "the release notes call the IANA table for Unicode {NOTES_NEWEST_IANA_TABLE} the \
             newest, and the pinned tables are for {}: the sentence in `release::notes` has \
             to be written again",
            listed(&iana)
        ));
    }
    let manifest_name = dataset::manifest_file_name();

    Ok(format!(
        "This release is {released}.\n\
         \n\
         - Unicode version: {unicode_version}\n\
         - Dataset version {dataset_version}, in format version {format_version}\n\
         - Crate version: {crate_version}\n\
         - IANA tables of IDNA derived properties used in the tests: Unicode {iana_list}\n\
         \n\
         **Why Unicode {unicode_version}.** Unicode 18.0.0 is newer. The library's minimum \
         Rust version is 1.83, and all of its character data comes from the ICU4X crates. \
         ICU4X 2.1 is the newest release line that builds with Rust 1.83, and its data is \
         Unicode 17.0; Unicode 18.0 data comes with ICU4X 2.4, which needs Rust 1.88. The \
         pinned Unicode files and the dataset are {unicode_version} as well, so that every \
         result belongs to one Unicode version. Section 3 of `docs/conformance.md` gives the \
         whole reasoning.\n\
         \n\
         **The IANA tables.** IANA's newest table of IDNA derived properties is the one for \
         Unicode {NOTES_NEWEST_IANA_TABLE}. The conformance suites compare the category of \
         every code point with `Idna2008.txt` {unicode_version}, the table the Unicode \
         Consortium publishes, and with IANA's tables for Unicode {iana_list} on every code \
         point those tables have a value for.\n\
         \n\
         **The manifest.** `{manifest_name}` is the provenance and licence manifest of the \
         dataset: it records the versions above, the address and the SHA-256 digest of every \
         source file, the digest of the data file, and the licence of each part.\n",
        iana_list = listed(&iana),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The public key and two signatures of the library's test fixtures:
    /// throwaway material, used here for its form only.
    const FIXTURES: &str = "crates/confusable-domains/tests/fixtures/signatures";

    fn fixture(name: &str) -> String {
        let path = crate::workspace_root().join(FIXTURES).join(name);
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
    }

    /// The key of a `.pub` fixture: its second line.
    fn fixture_key(name: &str) -> String {
        fixture(name).lines().nth(1).unwrap().to_string()
    }

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = crate::workspace_root()
            .join("target")
            .join("xtask-tests")
            .join(format!("{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn keys_with(blocks: &[&str]) -> String {
        let mut text = String::from("# Signing keys\n\nSome text.\n");
        for key in blocks {
            text.push_str(&format!("\n```{KEY_BLOCK}\n{key}\n```\n"));
        }
        text
    }

    #[test]
    fn a_tag_is_a_dataset_version_or_a_crate_version() {
        assert_eq!(parse_tag("data-v1"), Some(Tag::Dataset("1".to_string())));
        assert_eq!(parse_tag("data-v12"), Some(Tag::Dataset("12".to_string())));
        assert_eq!(parse_tag("v0.1.0"), Some(Tag::Crate("0.1.0".to_string())));
        assert_eq!(
            parse_tag("v0.1.0-alpha.1"),
            Some(Tag::Crate("0.1.0-alpha.1".to_string()))
        );
        for other in ["", "1.0.0", "data-1", "release", "V1"] {
            assert_eq!(parse_tag(other), None, "{other:?}");
        }
    }

    #[test]
    fn the_key_in_use_is_the_one_marked_block() {
        let key = fixture_key("key-a.pub");
        assert_eq!(release_key(&keys_with(&[&key])), Ok(key.clone()));

        // A key shown any other way is not the key in use.
        let other =
            format!("```text\n{key}\n```\n\n    ```{KEY_BLOCK}\n    {key}\n    ```\n`{key}`\n");
        let error = release_key(&other).unwrap_err();
        assert!(error.contains("no release key"), "{error}");
        assert!(release_key("").unwrap_err().contains("no release key"));

        let error = release_key(&keys_with(&[&key, &key])).unwrap_err();
        assert!(error.contains("2 code blocks"), "{error}");
    }

    #[test]
    fn the_marked_block_must_hold_one_ed25519_key() {
        let key = fixture_key("key-a.pub");
        let block = |body: &str| format!("```{KEY_BLOCK}\n{body}```\n");

        for body in ["", &format!("{key}\n{key}\n"), &format!("\n{key}\n")] {
            assert!(release_key(&block(body)).is_err(), "{body:?}");
        }
        // A block that is never closed.
        assert!(release_key(&format!("```{KEY_BLOCK}\n{key}\n")).is_err());

        let not_keys = [
            // One character short, one too many, padded, with a space.
            key[..55].to_string(),
            format!("{key}A"),
            format!("{}=", &key[..55]),
            format!("{} ", &key[..55]),
            // The two lines of a .pub file run together are not a key.
            "untrusted comment: minisign public key".to_string(),
            // A key of another kind does not begin with the bytes `Ed`.
            format!("XY{}", &key[2..]),
        ];
        for not_key in &not_keys {
            let error = release_key(&block(&format!("{not_key}\n"))).unwrap_err();
            assert!(
                error.contains("does not hold an Ed25519"),
                "{not_key:?}: {error}"
            );
        }
    }

    #[test]
    fn the_signature_fixtures_have_the_form_of_what_they_are() {
        // Prehashed signatures by the three test keys.
        for name in [
            "small-dataset.txt.minisig",
            "small-dataset.txt.key-b.minisig",
            "other-dataset.txt.minisig",
            // Changed after signing: still the form of a signature.
            "small-dataset.txt.flipped-signature.minisig",
            "small-dataset.txt.edited-comment.minisig",
        ] {
            assert_eq!(check_signature_form(&fixture(name)), Ok(()), "{name}");
        }
        let error = check_signature_form(&fixture("small-dataset.txt.legacy.minisig")).unwrap_err();
        assert!(error.contains("legacy mode"), "{error}");
    }

    #[test]
    fn a_file_that_is_not_a_signature_is_refused() {
        let good = fixture("small-dataset.txt.minisig");
        let lines: Vec<&str> = good.lines().collect();
        let with = |index: usize, line: &str| {
            let mut changed = lines.clone();
            changed[index] = line;
            changed.join("\n") + "\n"
        };

        assert!(check_signature_form("").unwrap_err().contains("four lines"));
        assert!(check_signature_form(&lines[..3].join("\n"))
            .unwrap_err()
            .contains("four lines"));
        assert!(check_signature_form(&format!("{good}extra\n"))
            .unwrap_err()
            .contains("four lines"));
        assert!(check_signature_form(&with(0, "comment"))
            .unwrap_err()
            .contains("first line"));
        assert!(check_signature_form(&with(2, "comment"))
            .unwrap_err()
            .contains("third line"));
        assert!(check_signature_form(&with(1, "RUabc"))
            .unwrap_err()
            .contains("not a complete Ed25519 signature"));
        assert!(check_signature_form(&with(1, &lines[1].replace('+', "*")))
            .unwrap_err()
            .contains("not a complete Ed25519 signature"));
        assert!(check_signature_form(&with(3, "abc"))
            .unwrap_err()
            .contains("fourth line"));
        // Another algorithm in the first two bytes.
        let other = format!("XX{}", &lines[1][2..]);
        assert!(check_signature_form(&with(1, &other))
            .unwrap_err()
            .contains("not an Ed25519 signature"));
        // Empty lines at the end are no part of the signature; text is.
        assert_eq!(check_signature_form(&format!("{good}\n\n")), Ok(()));
        assert!(check_signature_form(&format!("{good}\nextra\n")).is_err());
        // The data file itself in the place of its signature.
        assert!(check_signature_form(&fixture("small-dataset.txt")).is_err());
    }

    /// A copy of the parts of the repository that `check` reads, with the
    /// given signature for both files and the given text of `KEYS.md`.
    fn repository(name: &str, signature: Option<&str>, keys: &str) -> std::path::PathBuf {
        let root = scratch_dir(name);
        let real = crate::workspace_root();
        let data_dir = root.join(dataset::COMMITTED_DIR);
        fs::create_dir_all(&data_dir).unwrap();
        for file in [dataset::data_file_name(), dataset::manifest_file_name()] {
            fs::copy(
                real.join(dataset::COMMITTED_DIR).join(&file),
                data_dir.join(&file),
            )
            .unwrap();
            if let Some(signature) = signature {
                fs::write(data_dir.join(format!("{file}.minisig")), signature).unwrap();
            }
        }
        fs::copy(
            real.join("crates/confusable-domains/Cargo.toml"),
            root.join("crates/confusable-domains/Cargo.toml"),
        )
        .unwrap();
        fs::write(root.join(KEYS_FILE), keys).unwrap();
        root
    }

    #[test]
    fn a_repository_with_signatures_and_a_key_can_be_released() {
        let key = fixture_key("key-a.pub");
        let signature = fixture("small-dataset.txt.minisig");
        let root = repository("release-ok", Some(&signature), &keys_with(&[&key]));
        let crate_version = package_version(
            &fs::read_to_string(root.join("crates/confusable-domains/Cargo.toml")).unwrap(),
        )
        .unwrap();
        let dataset_version = dataset::DATASET_VERSION.to_string();

        let release = check(&root, &format!("data-v{dataset_version}")).unwrap();
        assert_eq!(release.tag, Tag::Dataset(dataset_version.clone()));
        assert_eq!(release.dataset_version, dataset_version);
        assert_eq!(release.crate_version, crate_version);
        assert_eq!(release.public_key, key);
        let data = format!("{}/{}", dataset::COMMITTED_DIR, dataset::data_file_name());
        let manifest = format!(
            "{}/{}",
            dataset::COMMITTED_DIR,
            dataset::manifest_file_name()
        );
        assert_eq!(
            release.files,
            [
                data.clone(),
                manifest.clone(),
                format!("{data}.minisig"),
                format!("{manifest}.minisig"),
            ]
        );

        let release = check(&root, &format!("v{crate_version}")).unwrap();
        assert_eq!(release.tag, Tag::Crate(crate_version.clone()));

        // A tag that does not fit the versions in the repository.
        let error = check(&root, "data-v999").unwrap_err();
        assert!(error.contains("names dataset version `999`"), "{error}");
        let error = check(&root, "v999.0.0").unwrap_err();
        assert!(error.contains("names version `999.0.0`"), "{error}");
        // Only the one spelling of a version fits.
        for tag in [
            format!("data-v0{dataset_version}"),
            format!("data-v{dataset_version}.0"),
            format!("v{crate_version}.0"),
            "data-v".to_string(),
            "v".to_string(),
        ] {
            assert!(check(&root, &tag).is_err(), "{tag}");
        }
        let error = check(&root, "release-1").unwrap_err();
        assert!(error.contains("is neither"), "{error}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn missing_signatures_and_a_missing_key_are_all_named() {
        let root = repository("release-nothing", None, "# Signing keys\n\nNone yet.\n");
        let error = check(&root, &format!("data-v{}", dataset::DATASET_VERSION)).unwrap_err();
        assert!(error.starts_with("no release can be made"), "{error}");
        let data = dataset::data_file_name();
        let manifest = dataset::manifest_file_name();
        assert!(
            error.contains(&format!("{data}.minisig: the signature file is missing")),
            "{error}"
        );
        assert!(
            error.contains(&format!(
                "{manifest}.minisig: the signature file is missing"
            )),
            "{error}"
        );
        assert!(error.contains("KEYS.md: no release key"), "{error}");
        assert!(error.contains("docs/verify.md"), "{error}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn one_missing_piece_is_enough_to_stop_a_release() {
        let key = fixture_key("key-a.pub");
        let signature = fixture("small-dataset.txt.minisig");
        let tag = format!("data-v{}", dataset::DATASET_VERSION);
        let data = dataset::data_file_name();
        let manifest = dataset::manifest_file_name();

        // No key.
        let root = repository("release-no-key", Some(&signature), "# Signing keys\n");
        let error = check(&root, &tag).unwrap_err();
        assert!(error.contains("KEYS.md: no release key"), "{error}");
        assert!(!error.contains("signature file is missing"), "{error}");
        fs::remove_dir_all(&root).unwrap();

        // No signature of the manifest.
        let root = repository(
            "release-one-signature",
            Some(&signature),
            &keys_with(&[&key]),
        );
        let data_dir = root.join(dataset::COMMITTED_DIR);
        fs::remove_file(data_dir.join(format!("{manifest}.minisig"))).unwrap();
        let error = check(&root, &tag).unwrap_err();
        assert!(
            error.contains(&format!(
                "{manifest}.minisig: the signature file is missing"
            )),
            "{error}"
        );
        assert!(!error.contains(&format!("{data}.minisig")), "{error}");

        // A legacy signature of the data file, and an empty one of the
        // manifest.
        fs::write(
            data_dir.join(format!("{data}.minisig")),
            fixture("small-dataset.txt.legacy.minisig"),
        )
        .unwrap();
        fs::write(data_dir.join(format!("{manifest}.minisig")), "").unwrap();
        let error = check(&root, &tag).unwrap_err();
        assert!(
            error.contains(&format!(
                "{data}.minisig: the signature is in minisign's legacy mode"
            )),
            "{error}"
        );
        assert!(
            error.contains(&format!(
                "{manifest}.minisig: a minisign signature file has four lines"
            )),
            "{error}"
        );

        // No data file.
        fs::remove_file(data_dir.join(&data)).unwrap();
        let error = check(&root, &tag).unwrap_err();
        assert!(
            error.contains(&format!("{data}: the file is missing")),
            "{error}"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_release_notes_name_the_versions_and_the_reasons() {
        let root = crate::workspace_root();
        let crate_version = package_version(
            &fs::read_to_string(root.join("crates/confusable-domains/Cargo.toml")).unwrap(),
        )
        .unwrap();

        let for_dataset = notes(&root, "data-v1").unwrap();
        assert!(for_dataset
            .starts_with("This release is dataset version 1 of `confusable-domains`.\n\n"));
        for line in [
            "- Unicode version: 17.0.0\n".to_string(),
            "- Dataset version 1, in format version 1\n".to_string(),
            format!("- Crate version: {crate_version}\n"),
            "- IANA tables of IDNA derived properties used in the tests: Unicode 6.3.0, \
             11.0.0 and 12.0.0\n"
                .to_string(),
        ] {
            assert!(for_dataset.contains(&line), "{line}");
        }
        // Why this Unicode version, the IANA tables, and both names of the
        // manifest.
        assert!(for_dataset.contains("**Why Unicode 17.0.0.** Unicode 18.0.0 is newer."));
        assert!(for_dataset.contains("IANA's newest table"));
        assert!(for_dataset.contains(
            "`confusable-domains-data-v1.manifest.json` is the provenance and licence manifest"
        ));
        assert!(for_dataset.ends_with("the licence of each part.\n"));

        // For a version of the crate only the first sentence differs.
        let for_crate = notes(&root, &format!("v{crate_version}")).unwrap();
        let first =
            format!("This release is version {crate_version} of the `confusable-domains` crate.\n");
        assert!(for_crate.starts_with(&first));
        assert_eq!(
            for_crate.split_once('\n').map(|(_, rest)| rest),
            for_dataset.split_once('\n').map(|(_, rest)| rest)
        );

        // A tag that does not fit gets no notes.
        for tag in ["data-v2", "data-v01", "v999.0.0", "vfoo", "release-1", ""] {
            assert!(notes(&root, tag).is_err(), "{tag:?}");
        }
    }

    #[test]
    fn the_release_notes_refuse_a_data_file_of_another_unicode_version() {
        // The reason the notes give is for Unicode 17.0.0. With a data file
        // that states another version the notes are not printed.
        let root = repository("notes-other-unicode", None, "# Signing keys\n");
        let real = crate::workspace_root();
        fs::create_dir_all(root.join("data/sources")).unwrap();
        fs::copy(
            real.join("data/sources/SHA256SUMS"),
            root.join("data/sources/SHA256SUMS"),
        )
        .unwrap();
        // As copied, the notes are those of the repository.
        assert_eq!(notes(&root, "data-v1"), notes(&real, "data-v1"));
        assert!(notes(&root, "data-v1").is_ok());

        let data_path = root
            .join(dataset::COMMITTED_DIR)
            .join(dataset::data_file_name());
        let data = fs::read_to_string(&data_path).unwrap();
        assert_eq!(data.matches("unicode-version 17.0.0\n").count(), 1);
        fs::write(
            &data_path,
            data.replace("unicode-version 17.0.0\n", "unicode-version 18.0.0\n"),
        )
        .unwrap();
        let error = notes(&root, "data-v1").unwrap_err();
        assert!(error.contains("the data file is Unicode 18.0.0"), "{error}");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_list_in_a_sentence() {
        let items = |names: &[&str]| {
            names
                .iter()
                .map(|name| name.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(listed(&items(&[])), "");
        assert_eq!(listed(&items(&["a"])), "a");
        assert_eq!(listed(&items(&["a", "b"])), "a and b");
        assert_eq!(listed(&items(&["a", "b", "c"])), "a, b and c");
    }

    #[test]
    fn the_crate_cannot_be_published_before_its_dataset_is_signed() {
        // The crate carries the dataset, and the first version of it on
        // crates.io that does is to be one whose dataset is signed. Until
        // the key and the two signatures are in the repository, the
        // manifest says `publish = false`, which `cargo publish` refuses
        // and `cargo package` does not mind. The line goes when the key
        // comes. This test passes in both states and fails in between.
        let root = crate::workspace_root();
        let keys = fs::read_to_string(root.join(KEYS_FILE)).unwrap();
        let has_key = release_key(&keys).is_ok();
        let manifest =
            fs::read_to_string(root.join("crates/confusable-domains/Cargo.toml")).unwrap();
        let package = manifest
            .split("[package]")
            .nth(1)
            .and_then(|rest| rest.split("\n[").next())
            .expect("the manifest has a package table");
        let publish: Vec<&str> = package
            .lines()
            .filter(|line| line.starts_with("publish"))
            .collect();
        if has_key {
            assert!(
                publish.is_empty(),
                "the dataset is signed: remove `{}` from the manifest of the crate",
                publish.join(" ")
            );
            assert!(
                package
                    .lines()
                    .any(|line| line.starts_with("repository = \"https://")),
                "the crate is about to be publishable: set `repository` in Cargo.toml"
            );
        } else {
            assert_eq!(
                publish,
                ["publish = false"],
                "the dataset is not signed, so the crate must not be publishable"
            );
        }

        // Version 0.0.1 reserves the name of the crate and has no dataset.
        // No state of the repository in which the crate carries the dataset
        // is a 0.0 version.
        let version = package_version(&manifest).expect("the crate has a version");
        let data_file = root
            .join(dataset::COMMITTED_DIR)
            .join(dataset::data_file_name());
        assert!(data_file.is_file());
        assert!(
            !version.starts_with("0.0."),
            "the crate carries the dataset and is version {version}"
        );
    }

    #[test]
    fn the_repository_says_truly_whether_it_has_a_release_key() {
        // Today the repository has no key and no signature, and its
        // documents say so. When the key and the signatures are added, the
        // documents must stop saying it. This test passes in both states
        // and fails in between.
        let root = crate::workspace_root();
        let keys = fs::read_to_string(root.join(KEYS_FILE)).unwrap();
        let has_key = release_key(&keys).is_ok();
        let data_dir = root.join(dataset::COMMITTED_DIR);
        let signatures = [dataset::data_file_name(), dataset::manifest_file_name()]
            .iter()
            .filter(|name| data_dir.join(format!("{name}.minisig")).is_file())
            .count();
        assert!(
            (has_key && signatures == 2) || (!has_key && signatures == 0),
            "the key and the two signature files are added together: key in KEYS.md: \
             {has_key}, signature files: {signatures}"
        );

        let read_flowed = |rel: &str| {
            fs::read_to_string(root.join(rel))
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        // Every place that says it, not one for each file: a document that
        // is brought up to date at its top and left as it was further down
        // must fail here too.
        let crate_readme = "crates/confusable-domains/README.md";
        let statements = [
            (KEYS_FILE, "No release key has been published yet."),
            ("docs/verify.md", "no dataset release has been signed"),
            ("docs/verify.md", "No release has been signed"),
            ("docs/verify.md", "it checks no signature"),
            ("README.md", "No dataset release has been signed yet"),
            ("README.md", "no signature is checked when it is loaded"),
            (crate_readme, "no dataset release has been signed yet"),
            (crate_readme, "No release key has been published yet"),
            (crate_readme, "no signature is checked when it is loaded"),
            (
                "crates/confusable-domains/src/dataset/mod.rs",
                "No signature is checked here.",
            ),
            ("CHANGELOG.md", "the dataset is not signed yet"),
        ];
        for (rel, statement) in statements {
            assert_eq!(
                read_flowed(rel).contains(statement),
                !has_key,
                "{rel} says `{statement}`, and that is {}",
                if has_key {
                    "no longer true"
                } else {
                    "true: do not remove it yet"
                }
            );
        }

        let tag = format!("data-v{}", dataset::DATASET_VERSION);
        assert_eq!(check(&root, &tag).is_ok(), has_key);
    }
}
