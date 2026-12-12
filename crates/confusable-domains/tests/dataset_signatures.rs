// SPDX-License-Identifier: AGPL-3.0-only

//! Signature verification against committed fixtures.
//!
//! The fixtures in `tests/fixtures/signatures/` were made once with throwaway
//! keys; `README.md` in that directory describes each file. Every rejection
//! is asserted by its error variant, so a test cannot pass because the input
//! was refused for some other reason.
//!
//! Where a fixture has to be a real signature for the test to mean anything,
//! the test first proves that with `minisign-verify` itself, and only then
//! asserts what [`Dataset::from_verified`] does with it.

use confusable_domains::dataset::{Dataset, DatasetError, Idna2008Category, RELEASE_PUBLIC_KEY};
use minisign_verify::{PublicKey, Signature};

/// A small valid dataset: the signed payload.
const SMALL: &[u8] = include_bytes!("fixtures/signatures/small-dataset.txt");
/// Another valid dataset, signed with the same key.
const OTHER: &[u8] = include_bytes!("fixtures/signatures/other-dataset.txt");
/// A signed file that is not a dataset.
const NOT_A_DATASET: &[u8] = include_bytes!("fixtures/signatures/not-a-dataset.txt");

/// The key that signed the fixtures.
const KEY_A: &str = include_str!("fixtures/signatures/key-a.pub");
/// An unrelated key with its own key identifier.
const KEY_B: &str = include_str!("fixtures/signatures/key-b.pub");
/// A different key that carries key A's key identifier.
const KEY_C: &str = include_str!("fixtures/signatures/key-c.pub");

const SMALL_BY_A: &str = include_str!("fixtures/signatures/small-dataset.txt.minisig");
const SMALL_BY_B: &str = include_str!("fixtures/signatures/small-dataset.txt.key-b.minisig");
const SMALL_BY_C: &str = include_str!("fixtures/signatures/small-dataset.txt.key-c.minisig");
const SMALL_LEGACY: &str = include_str!("fixtures/signatures/small-dataset.txt.legacy.minisig");
const SMALL_FLIPPED_SIGNATURE: &str =
    include_str!("fixtures/signatures/small-dataset.txt.flipped-signature.minisig");
const SMALL_FLIPPED_COMMENT_SIGNATURE: &str =
    include_str!("fixtures/signatures/small-dataset.txt.flipped-comment-signature.minisig");
const SMALL_EDITED_COMMENT: &str =
    include_str!("fixtures/signatures/small-dataset.txt.edited-comment.minisig");
const OTHER_BY_A: &str = include_str!("fixtures/signatures/other-dataset.txt.minisig");
const NOT_A_DATASET_BY_A: &str = include_str!("fixtures/signatures/not-a-dataset.txt.minisig");

fn verify(data: &[u8], signature: &str, key: &str) -> Result<Dataset, DatasetError> {
    Dataset::from_verified(data, signature, key)
}

/// What `minisign-verify` itself says, with legacy signatures allowed or not.
fn raw_verify(data: &[u8], signature: &str, key: &str, allow_legacy: bool) -> bool {
    let key = PublicKey::decode(key).expect("the fixture key decodes");
    let signature = Signature::decode(signature).expect("the fixture signature decodes");
    key.verify(data, &signature, allow_legacy).is_ok()
}

/// The second line of a `.pub` file: the key itself.
fn bare_key(file: &str) -> &str {
    file.lines().nth(1).expect("a key file has two lines")
}

#[test]
fn release_signatures_authenticate_their_own_files_only() {
    let data = include_bytes!("../data/confusable-domains-data-v1.txt");
    let manifest = include_bytes!("../data/confusable-domains-data-v1.manifest.json");
    let signature = include_str!("../data/confusable-domains-data-v1.txt.minisig");
    let manifest_signature =
        include_str!("../data/confusable-domains-data-v1.manifest.json.minisig");
    let key = RELEASE_PUBLIC_KEY;
    let verified = verify(data, signature, key).unwrap();
    assert_eq!(&verified, Dataset::embedded());
    assert!(raw_verify(manifest, manifest_signature, key, false));
    assert!(!raw_verify(&manifest[1..], manifest_signature, key, false));
    assert!(!raw_verify(manifest, signature, key, false));
    assert_eq!(
        verify(data, manifest_signature, key),
        Err(DatasetError::SignatureMismatch)
    );
    assert_eq!(
        verify(&data[1..], signature, key),
        Err(DatasetError::SignatureMismatch)
    );
    assert_eq!(
        verify(data, signature, KEY_A),
        Err(DatasetError::KeyIdMismatch)
    );
}

#[test]
fn a_good_signature_verifies_and_the_dataset_loads() {
    let dataset = verify(SMALL, SMALL_BY_A, KEY_A).unwrap();
    // The versions come from the signed header.
    assert_eq!(dataset.format_version(), 1);
    assert_eq!(dataset.dataset_version(), 3);
    assert_eq!(dataset.unicode_version(), "17.0.0");
    assert_eq!(dataset.mapping_count(), 3);
    assert_eq!(dataset.range_count(), 7);
    assert_eq!(dataset.prototype('1'), Some("l"));
    assert_eq!(dataset.prototype('\u{153}'), Some("oe"));
    assert_eq!(dataset.prototype('\u{430}'), Some("a"));
    assert_eq!(dataset.prototype('a'), None);
    assert_eq!(dataset.idna2008_category(0x2D), Idna2008Category::Pvalid);
    assert_eq!(
        dataset.idna2008_category(0x41),
        Idna2008Category::Disallowed
    );
    assert_eq!(
        dataset.idna2008_category(0xD800),
        Idna2008Category::Unassigned
    );

    // It is the same dataset that parsing alone gives.
    assert_eq!(dataset, Dataset::from_unverified(SMALL).unwrap());
    // The key may be given as the base64 string alone.
    assert_eq!(verify(SMALL, SMALL_BY_A, bare_key(KEY_A)), Ok(dataset));
}

#[test]
fn a_flipped_data_byte_is_rejected() {
    // Every byte of the file, one flipped bit at a time. Many of these are
    // not valid datasets either; the signature is what rejects them.
    for position in 0..SMALL.len() {
        let mut data = SMALL.to_vec();
        data[position] ^= 1 << (position % 8);
        assert_eq!(
            verify(&data, SMALL_BY_A, KEY_A),
            Err(DatasetError::SignatureMismatch),
            "byte {position}"
        );
    }

    // A change that leaves a valid dataset with other content: the dataset
    // version goes from 3 to 2. Only the signature can catch this one.
    let position = SMALL
        .windows(18)
        .position(|window| window == b"dataset-version 3\n")
        .expect("the fixture states dataset version 3")
        + 16;
    let mut data = SMALL.to_vec();
    data[position] = b'2';
    assert_eq!(
        Dataset::from_unverified(&data).unwrap().dataset_version(),
        2
    );
    assert_eq!(
        verify(&data, SMALL_BY_A, KEY_A),
        Err(DatasetError::SignatureMismatch)
    );
}

#[test]
fn a_flipped_signature_byte_is_rejected() {
    // One bit of the Ed25519 signature over the data.
    assert_eq!(
        verify(SMALL, SMALL_FLIPPED_SIGNATURE, KEY_A),
        Err(DatasetError::SignatureMismatch)
    );
    // One bit of the signature over the trusted comment.
    assert_eq!(
        verify(SMALL, SMALL_FLIPPED_COMMENT_SIGNATURE, KEY_A),
        Err(DatasetError::SignatureMismatch)
    );
    // The trusted comment itself, edited after signing.
    assert_eq!(
        verify(SMALL, SMALL_EDITED_COMMENT, KEY_A),
        Err(DatasetError::SignatureMismatch)
    );
    // The three fixtures differ from the good signature, and only slightly.
    for tampered in [
        SMALL_FLIPPED_SIGNATURE,
        SMALL_FLIPPED_COMMENT_SIGNATURE,
        SMALL_EDITED_COMMENT,
    ] {
        assert_ne!(tampered, SMALL_BY_A);
        assert_eq!(tampered.len(), SMALL_BY_A.len());
        let differing = tampered
            .bytes()
            .zip(SMALL_BY_A.bytes())
            .filter(|(a, b)| a != b)
            .count();
        assert!((1..=2).contains(&differing), "{differing} bytes differ");
    }
}

#[test]
fn a_truncated_file_is_rejected() {
    // Cut at a line end, the file below is still a well-formed start of a
    // dataset; cut anywhere, it is no longer what was signed.
    for length in 0..SMALL.len() {
        assert_eq!(
            verify(&SMALL[..length], SMALL_BY_A, KEY_A),
            Err(DatasetError::SignatureMismatch),
            "length {length}"
        );
    }
    // A file with bytes added at the end is not what was signed either.
    let mut longer = SMALL.to_vec();
    longer.push(b'\n');
    assert_eq!(
        verify(&longer, SMALL_BY_A, KEY_A),
        Err(DatasetError::SignatureMismatch)
    );
}

#[test]
fn a_truncated_signature_is_rejected() {
    let lines: Vec<&str> = SMALL_BY_A.lines().collect();
    assert_eq!(lines.len(), 4);
    for kept in 0..4 {
        assert_eq!(
            verify(SMALL, &lines[..kept].join("\n"), KEY_A),
            Err(DatasetError::MalformedSignature),
            "{kept} lines"
        );
    }
    // The signature line cut in the middle.
    let cut = format!(
        "{}\n{}\n{}\n{}\n",
        lines[0],
        &lines[1][..lines[1].len() / 2],
        lines[2],
        lines[3]
    );
    assert_eq!(
        verify(SMALL, &cut, KEY_A),
        Err(DatasetError::MalformedSignature)
    );
}

#[test]
fn a_different_key_is_rejected() {
    // Key B is a real key: its own signature of the same file verifies.
    assert!(verify(SMALL, SMALL_BY_B, KEY_B).is_ok());
    // The two keys have different key identifiers, so each refuses the
    // other's signature before any cryptography.
    assert_eq!(
        verify(SMALL, SMALL_BY_A, KEY_B),
        Err(DatasetError::KeyIdMismatch)
    );
    assert_eq!(
        verify(SMALL, SMALL_BY_B, KEY_A),
        Err(DatasetError::KeyIdMismatch)
    );
}

#[test]
fn a_different_key_with_the_same_key_id_is_rejected() {
    // Key C is a different Ed25519 key that states key A's key identifier:
    // the comment lines, which print the identifier, are equal, and the keys
    // are not.
    let (a_comment, a_key) = KEY_A.split_once('\n').unwrap();
    let (c_comment, c_key) = KEY_C.split_once('\n').unwrap();
    assert!(a_comment.starts_with("untrusted comment: minisign public key: "));
    assert_eq!(a_comment, c_comment);
    assert_ne!(a_key, c_key);
    // In the encoded key, the identifier is bytes 2 to 9: with the two
    // algorithm bytes that is the first 10 bytes, so 13 base64 digits and the
    // top 2 bits of the 14th are the same for both keys.
    assert_eq!(a_key[..13], c_key[..13]);

    // Key C is a working key: its own signature verifies.
    assert!(verify(SMALL, SMALL_BY_C, KEY_C).is_ok());

    // `minisign-verify` compares key identifiers first. They match here, so
    // these two cases get past that comparison and are refused by the
    // signature check itself: the variant is not `KeyIdMismatch`.
    assert_eq!(
        verify(SMALL, SMALL_BY_A, KEY_C),
        Err(DatasetError::SignatureMismatch)
    );
    assert_eq!(
        verify(SMALL, SMALL_BY_C, KEY_A),
        Err(DatasetError::SignatureMismatch)
    );
}

#[test]
fn a_signature_made_for_another_file_is_rejected() {
    // The other file's signature is good for the other file.
    assert_eq!(
        verify(OTHER, OTHER_BY_A, KEY_A).unwrap().dataset_version(),
        4
    );
    // Same key, valid dataset, valid signature, wrong pairing.
    assert_eq!(
        verify(SMALL, OTHER_BY_A, KEY_A),
        Err(DatasetError::SignatureMismatch)
    );
    assert_eq!(
        verify(OTHER, SMALL_BY_A, KEY_A),
        Err(DatasetError::SignatureMismatch)
    );
}

#[test]
fn a_legacy_mode_signature_is_rejected() {
    // The fixture is a real legacy signature of this file by key A: with
    // legacy signatures allowed, `minisign-verify` accepts it.
    assert!(raw_verify(SMALL, SMALL_LEGACY, KEY_A, true));
    assert!(!raw_verify(SMALL, SMALL_LEGACY, KEY_A, false));
    // The library does not allow them.
    assert_eq!(
        verify(SMALL, SMALL_LEGACY, KEY_A),
        Err(DatasetError::LegacySignature)
    );

    // A prehashed signature relabelled as legacy is refused the same way.
    // The signature line starts with the algorithm: `ED` (prehashed) encodes
    // to base64 that starts with `RU`, and `Ed` (legacy) to `RW`.
    assert!(SMALL_BY_A.contains("\nRU") && SMALL_LEGACY.contains("\nRW"));
    let relabelled = SMALL_BY_A.replacen("\nRU", "\nRW", 1);
    assert_eq!(
        verify(SMALL, &relabelled, KEY_A),
        Err(DatasetError::LegacySignature)
    );
}

#[test]
fn the_signature_is_checked_before_the_data_is_parsed() {
    // Signed, but not a dataset: the signature is accepted, and then the
    // parser rejects the data.
    assert!(raw_verify(NOT_A_DATASET, NOT_A_DATASET_BY_A, KEY_A, false));
    assert_eq!(
        verify(NOT_A_DATASET, NOT_A_DATASET_BY_A, KEY_A),
        Err(DatasetError::BadMagic)
    );
    assert_eq!(
        Dataset::from_unverified(NOT_A_DATASET),
        Err(DatasetError::BadMagic)
    );

    // Not a dataset and not signed by this signature: the signature error
    // comes first, so the parser never saw the data.
    assert_eq!(
        verify(NOT_A_DATASET, SMALL_BY_A, KEY_A),
        Err(DatasetError::SignatureMismatch)
    );
    assert_eq!(
        verify(NOT_A_DATASET, NOT_A_DATASET_BY_A, KEY_B),
        Err(DatasetError::KeyIdMismatch)
    );
}

#[test]
fn what_the_signature_does_not_cover_is_not_used() {
    // The first line of a signature file is the untrusted comment. minisign
    // does not sign it, so its text after `untrusted comment: ` can be changed
    // freely; the library ignores that text, while still requiring the prefix
    // and the four-line structure.
    let other_comment =
        SMALL_BY_A.replacen("signature from a throwaway test key", "any other text", 1);
    assert_ne!(other_comment, SMALL_BY_A);
    assert_eq!(
        verify(SMALL, &other_comment, KEY_A),
        verify(SMALL, SMALL_BY_A, KEY_A)
    );
    assert!(verify(SMALL, &other_comment, KEY_A).is_ok());

    // Line 1 without the `untrusted comment: ` prefix is refused.
    let mut lines: Vec<&str> = SMALL_BY_A.lines().collect();
    lines[0] = "not an untrusted comment";
    let missing_prefix = format!("{}\n", lines.join("\n"));
    assert_eq!(
        verify(SMALL, &missing_prefix, KEY_A),
        Err(DatasetError::MalformedSignature)
    );

    // Extra lines after the fourth line are refused.
    let with_more = format!("{SMALL_BY_A}one more line\n");
    assert_eq!(
        verify(SMALL, &with_more, KEY_A),
        Err(DatasetError::MalformedSignature)
    );
    let with_blank = format!("{SMALL_BY_A}\n");
    assert_eq!(
        verify(SMALL, &with_blank, KEY_A),
        Err(DatasetError::MalformedSignature)
    );

    // The same holds for the comment line of a key file.
    let other_key_comment = KEY_A.replacen("minisign public key", "some other label", 1);
    assert_ne!(other_key_comment, KEY_A);
    assert!(verify(SMALL, SMALL_BY_A, &other_key_comment).is_ok());
    // The trusted comment is different: it is signed, and
    // `a_flipped_signature_byte_is_rejected` shows an edit to it is refused.
}

#[test]
fn non_canonical_and_small_order_keys_cannot_forge_a_verified_dataset() {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let base64 = |bytes: &[u8]| -> String {
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [
                chunk[0],
                chunk.get(1).copied().unwrap_or(0),
                chunk.get(2).copied().unwrap_or(0),
            ];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for (index, shift) in [18, 12, 6, 0].into_iter().enumerate() {
                if index <= chunk.len() {
                    out.push(char::from(ALPHABET[((n >> shift) & 63) as usize]));
                } else {
                    out.push('=');
                }
            }
        }
        out
    };

    // Relabelling KEY_A's algorithm header from `Ed` (`RW`) to `ED` (`RU`) is refused.
    let relabelled_key = format!("RU{}", &bare_key(KEY_A)[2..]);
    assert_eq!(
        verify(SMALL, SMALL_BY_A, &relabelled_key),
        Err(DatasetError::InvalidPublicKey)
    );

    let key_id = [1u8, 2, 3, 4, 5, 6, 7, 8];
    let mut id_point = [0u8; 32];
    id_point[0] = 1;
    let mut noncanon_identity = [0xFFu8; 32];
    noncanon_identity[0] = 0xEE; // y = p + 1
    noncanon_identity[31] = 0x7F;
    let mut order2 = [0xFFu8; 32];
    order2[0] = 0xEC; // y = p - 1 = (0, -1)
    order2[31] = 0x7F;

    // With such a key a signature needs no secret: for the identity, and for
    // the point of order 2 whenever the hash is even, `s = 0` satisfies the
    // verification equation for any data. The library therefore refuses the
    // key itself, whatever signature comes with it.
    for pk_bytes in [noncanon_identity, order2] {
        let mut pk = b"Ed".to_vec();
        pk.extend_from_slice(&key_id);
        pk.extend_from_slice(&pk_bytes);
        let pk_file = format!("untrusted comment: forged key\n{}\n", base64(&pk));

        let mut accepted_by_minisign_verify = 0;
        for nonce in 0..16 {
            for r1 in [&id_point, &order2] {
                for r2 in [&id_point, &order2] {
                    let mut sig1 = b"ED".to_vec();
                    sig1.extend_from_slice(&key_id);
                    sig1.extend_from_slice(r1);
                    sig1.extend_from_slice(&[0u8; 32]);
                    let mut sig2 = Vec::with_capacity(64);
                    sig2.extend_from_slice(r2);
                    sig2.extend_from_slice(&[0u8; 32]);
                    let candidate = format!(
                        "untrusted comment: forged\n{}\ntrusted comment: nonce-{nonce}\n{}\n",
                        base64(&sig1),
                        base64(&sig2)
                    );
                    assert_eq!(
                        verify(SMALL, &candidate, &pk_file),
                        Err(DatasetError::InvalidPublicKey)
                    );
                    // What the verifier underneath says on its own. Nothing
                    // is unwrapped here: a later version of it may refuse
                    // the key or the signature while decoding.
                    let accepted = PublicKey::decode(&pk_file)
                        .ok()
                        .zip(Signature::decode(&candidate).ok())
                        .is_some_and(|(key, signature)| {
                            key.verify(SMALL, &signature, false).is_ok()
                        });
                    accepted_by_minisign_verify += usize::from(accepted);
                }
            }
        }
        // minisign-verify 0.3.0 accepts some of these forgeries, which is why
        // the library checks the key first. The assertions above hold
        // whether it does or not, so a version of it that refuses them does
        // not fail this test; the count is printed for whoever looks.
        println!(
            "forgeries minisign-verify accepts on its own: {accepted_by_minisign_verify} of 64"
        );
    }
}

#[test]
fn the_good_fixtures_are_what_minisign_verify_accepts() {
    // The positive results above are not an artefact of the wrapper.
    assert!(raw_verify(SMALL, SMALL_BY_A, KEY_A, false));
    assert!(raw_verify(SMALL, SMALL_BY_B, KEY_B, false));
    assert!(raw_verify(SMALL, SMALL_BY_C, KEY_C, false));
    assert!(raw_verify(OTHER, OTHER_BY_A, KEY_A, false));
    // And the fixture files are byte for byte what the tests need: line feed
    // line ends, no conversion on checkout.
    for text in [KEY_A, KEY_B, KEY_C, SMALL_BY_A, SMALL_LEGACY] {
        assert!(text.ends_with('\n') && !text.contains('\r'));
    }
    assert!(!SMALL.contains(&b'\r') && !OTHER.contains(&b'\r'));
}
