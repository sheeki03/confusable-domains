// SPDX-License-Identifier: AGPL-3.0-only

//! The pinned source files under `data/sources` and their `SHA256SUMS` list.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};

/// The name of the digest list inside the sources directory.
pub const SUMS_FILE: &str = "SHA256SUMS";

/// Lower-case hexadecimal SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        write!(out, "{byte:02x}").expect("writing to a String cannot fail");
    }
    out
}

/// The digests listed in `SHA256SUMS`, keyed by path relative to the sources
/// directory. Digests are stored in lower case.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pins {
    digests: BTreeMap<String, String>,
}

impl Pins {
    /// Reads and parses `SHA256SUMS` in `sources`.
    pub fn read(sources: &Path) -> Result<Pins, String> {
        let path = sources.join(SUMS_FILE);
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Pins::parse(&text)
    }

    /// Parses the text of a `SHA256SUMS` file: one `<sha256>  <path>` per line.
    pub fn parse(text: &str) -> Result<Pins, String> {
        let mut digests = BTreeMap::new();
        for (index, line) in text.lines().enumerate() {
            if line.is_empty() {
                continue;
            }
            let Some((digest, rel)) = line.split_once("  ") else {
                return Err(format!(
                    "{SUMS_FILE} line {}: expected `<sha256>  <path>`",
                    index + 1
                ));
            };
            // The list is used on Unix and Windows. Reject aliases, parent
            // components and drive prefixes before joining with the root.
            if rel.contains(['\\', ':'])
                || rel.split('/').any(|part| matches!(part, "" | "." | ".."))
            {
                return Err(format!(
                    "{SUMS_FILE} line {}: invalid relative path",
                    index + 1
                ));
            }
            if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!(
                    "{SUMS_FILE} line {}: not a SHA-256 digest",
                    index + 1
                ));
            }
            if digests
                .insert(rel.to_string(), digest.to_ascii_lowercase())
                .is_some()
            {
                return Err(format!(
                    "{SUMS_FILE} line {}: `{rel}` is listed twice",
                    index + 1
                ));
            }
        }
        Ok(Pins { digests })
    }

    /// The pinned digest of `rel`, if the file is listed.
    pub fn digest(&self, rel: &str) -> Option<&str> {
        self.digests.get(rel).map(String::as_str)
    }

    /// Every listed path, in ascending order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.digests.keys().map(String::as_str)
    }

    /// The number of listed files.
    pub fn len(&self) -> usize {
        self.digests.len()
    }

    /// Whether no file is listed.
    pub fn is_empty(&self) -> bool {
        self.digests.is_empty()
    }
}

/// A pinned source file that has been read and checked against its digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedFile {
    /// The path relative to the sources directory, with `/` separators.
    pub rel: String,
    /// The file's bytes.
    pub bytes: Vec<u8>,
    /// The file's SHA-256, which equals the pinned digest.
    pub sha256: String,
}

/// Reads `rel` from `sources` and fails unless its digest equals the pin.
pub fn read_pinned(sources: &Path, pins: &Pins, rel: &str) -> Result<PinnedFile, String> {
    let Some(expected) = pins.digest(rel) else {
        return Err(format!("{rel} is not listed in {SUMS_FILE}"));
    };
    let path = sources.join(rel);
    let bytes = fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let actual = sha256_hex(&bytes);
    if actual != expected {
        return Err(format!(
            "{rel} does not match {SUMS_FILE}: digest is {actual}, expected {expected}"
        ));
    }
    Ok(PinnedFile {
        rel: rel.to_string(),
        bytes,
        sha256: actual,
    })
}

/// Every regular file under `dir`, as `/`-separated paths relative to `root`.
fn list_files(root: &Path, dir: &Path, out: &mut BTreeSet<String>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot list {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot list {}: {e}", dir.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|e| format!("cannot stat {}: {e}", path.display()))?;
        if file_type.is_dir() {
            list_files(root, &path, out)?;
        } else if file_type.is_file() {
            let rel = path
                .strip_prefix(root)
                .expect("listed paths are under the root")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.insert(rel);
        } else {
            return Err(format!(
                "{} is neither a file nor a directory",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Checks `sources` against its `SHA256SUMS` file and returns the number of
/// files that match.
///
/// The check fails if a listed file is missing or has a different digest, and
/// if any file exists that `SHA256SUMS` does not list.
pub fn verify_sources(sources: &Path) -> Result<usize, String> {
    let pins = Pins::read(sources)?;

    // Enumerate before opening a listed path, so a symlink is rejected
    // before it can redirect a read outside the sources directory.
    let mut present = BTreeSet::new();
    list_files(sources, sources, &mut present)?;
    present.remove(SUMS_FILE);
    let mut problems = Vec::new();
    for rel in pins.paths() {
        if !present.contains(rel) {
            problems.push(format!("{rel}: missing from the source directory"));
        } else if let Err(problem) = read_pinned(sources, &pins, rel) {
            problems.push(problem);
        }
    }
    for extra in present.iter().filter(|rel| pins.digest(rel).is_none()) {
        problems.push(format!("{extra}: present but not listed in {SUMS_FILE}"));
    }

    if problems.is_empty() {
        Ok(pins.len())
    } else {
        Err(format!(
            "source verification failed:\n  {}",
            problems.join("\n  ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST_A: &str = "0000000000000000000000000000000000000000000000000000000000000000";
    const DIGEST_B: &str = "ABCDEF0000000000000000000000000000000000000000000000000000000000";

    #[test]
    fn sha256_of_known_input() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn pins_parse_and_lower_case_digests() {
        let text = format!("{DIGEST_A}  a/b.txt\n\n{DIGEST_B}  c.txt\n");
        let pins = Pins::parse(&text).unwrap();
        assert_eq!(pins.len(), 2);
        assert_eq!(pins.digest("a/b.txt"), Some(DIGEST_A));
        assert_eq!(
            pins.digest("c.txt"),
            Some(DIGEST_B.to_ascii_lowercase().as_str())
        );
        assert_eq!(pins.digest("missing"), None);
        assert_eq!(pins.paths().collect::<Vec<_>>(), ["a/b.txt", "c.txt"]);
    }

    #[test]
    fn pins_reject_malformed_lines() {
        assert!(Pins::parse("nonsense\n").unwrap_err().contains("line 1"));
        assert!(Pins::parse("abc  file\n")
            .unwrap_err()
            .contains("not a SHA-256 digest"));
        for rel in [
            "",
            "/outside",
            "../outside",
            "x/../y",
            "x//y",
            "./x",
            "x\\y",
            "C:/x",
        ] {
            assert!(
                Pins::parse(&format!("{DIGEST_A}  {rel}\n")).is_err(),
                "{rel}"
            );
        }
        let twice = format!("{DIGEST_A}  f\n{DIGEST_A}  f\n");
        assert!(Pins::parse(&twice).unwrap_err().contains("listed twice"));
    }

    #[test]
    fn the_pinned_sources_verify() {
        let sources = crate::sources_dir();
        let count = verify_sources(&sources).unwrap();
        assert!(count > 0);
        assert_eq!(count, Pins::read(&sources).unwrap().len());
    }

    #[test]
    fn read_pinned_rejects_an_unlisted_file_and_a_wrong_digest() {
        let sources = crate::sources_dir();
        let pins = Pins::read(&sources).unwrap();
        let unlisted = read_pinned(&sources, &pins, SUMS_FILE).unwrap_err();
        assert!(unlisted.contains("is not listed"), "{unlisted}");

        let rel = "unicode/LICENSE.txt";
        let wrong = Pins::parse(&format!("{DIGEST_A}  {rel}\n")).unwrap();
        let mismatch = read_pinned(&sources, &wrong, rel).unwrap_err();
        assert!(mismatch.contains("does not match"), "{mismatch}");

        let good = read_pinned(&sources, &pins, rel).unwrap();
        assert_eq!(Some(good.sha256.as_str()), pins.digest(rel));
        assert_eq!(sha256_hex(&good.bytes), good.sha256);
    }
}
