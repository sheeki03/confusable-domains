// SPDX-License-Identifier: AGPL-3.0-only

//! Verification of a detached minisign signature over a data file.
//!
//! The cryptography is `minisign-verify`. This module decides what is
//! accepted, and gives every way of failing its own [`DatasetError`]
//! variant.

use minisign_verify::{Error, PublicKey, Signature};

use super::error::DatasetError;

/// How the comment line of a minisign key file starts.
const KEY_COMMENT_PREFIX: &str = "untrusted comment:";

/// How the untrusted comment line of a minisign signature file starts.
const SIG_COMMENT_PREFIX: &str = "untrusted comment: ";

/// The five canonical Ed25519 y-coordinates (little-endian, sign bit cleared)
/// of all eight small-order torsion points (orders 1, 2, 4 and 8).
///
/// Checking these against a public key with its sign bit masked off rejects
/// every torsion point, including the non-canonical sign-bit variants of the
/// two points with x = 0 (order 1 and order 2).
const SMALL_ORDER_Y: [[u8; 32]; 5] = [
    // Order 4: (±sqrt(-1), 0).
    [0x00; 32],
    // Order 1: identity (0, 1).
    [
        0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00,
    ],
    // Order 8 (first pair, ±x).
    [
        0x26, 0xE8, 0x95, 0x8F, 0xC2, 0xB2, 0x27, 0xB0, 0x45, 0xC3, 0xF4, 0x89, 0xF2, 0xEF, 0x98,
        0xF0, 0xD5, 0xDF, 0xAC, 0x05, 0xD3, 0xC6, 0x33, 0x39, 0xB1, 0x38, 0x02, 0x88, 0x6D, 0x53,
        0xFC, 0x05,
    ],
    // Order 8 (second pair, ±x; p - y of the first pair).
    [
        0xC7, 0x17, 0x6A, 0x70, 0x3D, 0x4D, 0xD8, 0x4F, 0xBA, 0x3C, 0x0B, 0x76, 0x0D, 0x10, 0x67,
        0x0F, 0x2A, 0x20, 0x53, 0xFA, 0x2C, 0x39, 0xCC, 0xC6, 0x4E, 0xC7, 0xFD, 0x77, 0x92, 0xAC,
        0x03, 0x7A,
    ],
    // Order 2: (0, -1), y = p - 1 = 2^255 - 20.
    [
        0xEC, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        0xFF, 0x7F,
    ],
];

/// Checks that `signature` is a prehashed minisign signature of `data` made
/// with the secret half of `public_key`.
pub(super) fn verify(data: &[u8], signature: &str, public_key: &str) -> Result<(), DatasetError> {
    let public_key = decode_public_key(public_key)?;
    check_signature_lines(signature)?;
    let signature = Signature::decode(signature).map_err(|error| match error {
        Error::UnsupportedAlgorithm => DatasetError::UnsupportedSignatureAlgorithm,
        _ => DatasetError::MalformedSignature,
    })?;
    // `false` refuses legacy signatures. `minisign-verify` checks the key
    // identifier first, then the mode, then the signature of the data and the
    // signature of the trusted comment.
    public_key
        .verify(data, &signature, false)
        .map_err(|error| match error {
            Error::UnexpectedKeyId => DatasetError::KeyIdMismatch,
            Error::UnexpectedAlgorithm | Error::UnsupportedLegacyMode => {
                DatasetError::LegacySignature
            }
            // `InvalidSignature`, and anything else: the signature is refused.
            _ => DatasetError::SignatureMismatch,
        })
}

/// Checks the four-line structure of a minisign signature file.
///
/// `minisign-verify` does not require `untrusted comment: ` on the first line
/// and stops reading after the fourth line. Enforcing both here rejects
/// malformed or trailing-data inputs before verification.
fn check_signature_lines(signature: &str) -> Result<(), DatasetError> {
    let mut lines = signature.lines();
    let first = lines.next().ok_or(DatasetError::MalformedSignature)?;
    if !first.starts_with(SIG_COMMENT_PREFIX) {
        return Err(DatasetError::MalformedSignature);
    }
    for _ in 0..3 {
        if lines.next().is_none() {
            return Err(DatasetError::MalformedSignature);
        }
    }
    if lines.next().is_some() {
        return Err(DatasetError::MalformedSignature);
    }
    Ok(())
}

/// Reads a public key given as the base64 string alone, or as the two lines
/// of a minisign `.pub` file.
///
/// Beyond what `minisign-verify` checks, this requires the `Ed` public-key
/// algorithm header (rejecting `ED`), rejects non-canonical Ed25519
/// y-coordinates (`y >= 2^255 - 19`), and rejects all eight small-order
/// torsion points.
fn decode_public_key(text: &str) -> Result<PublicKey, DatasetError> {
    let mut lines = text.lines();
    let first = lines.next().ok_or(DatasetError::InvalidPublicKey)?;
    let encoded = match lines.next() {
        None => first,
        Some(second) if first.starts_with(KEY_COMMENT_PREFIX) => second,
        Some(_) => return Err(DatasetError::InvalidPublicKey),
    };
    if lines.next().is_some() {
        return Err(DatasetError::InvalidPublicKey);
    }
    let raw = decode_public_key_bytes(encoded)?;
    if &raw[0..2] != b"Ed" || !is_valid_ed25519_public_key(&raw[10..42]) {
        return Err(DatasetError::InvalidPublicKey);
    }
    PublicKey::from_base64(encoded).map_err(|_| DatasetError::InvalidPublicKey)
}

/// Decodes a 56-character unpadded standard base64 minisign public key into
/// its 42 raw bytes.
fn decode_public_key_bytes(encoded: &str) -> Result<[u8; 42], DatasetError> {
    let bytes = encoded.as_bytes();
    if bytes.len() != 56 {
        return Err(DatasetError::InvalidPublicKey);
    }
    let mut out = [0u8; 42];
    for (chunk, dst) in bytes.chunks_exact(4).zip(out.chunks_exact_mut(3)) {
        let a = base64_value(chunk[0])?;
        let b = base64_value(chunk[1])?;
        let c = base64_value(chunk[2])?;
        let d = base64_value(chunk[3])?;
        let bits = (u32::from(a) << 18) | (u32::from(b) << 12) | (u32::from(c) << 6) | u32::from(d);
        dst[0] = (bits >> 16) as u8;
        dst[1] = (bits >> 8) as u8;
        dst[2] = bits as u8;
    }
    Ok(out)
}

fn base64_value(byte: u8) -> Result<u8, DatasetError> {
    match byte {
        b'A'..=b'Z' => Ok(byte - b'A'),
        b'a'..=b'z' => Ok(byte - b'a' + 26),
        b'0'..=b'9' => Ok(byte - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(DatasetError::InvalidPublicKey),
    }
}

/// Whether `pk` is a canonical, non-small-order Ed25519 compressed point.
fn is_valid_ed25519_public_key(pk: &[u8]) -> bool {
    let Ok(mut y): Result<[u8; 32], _> = pk.try_into() else {
        return false;
    };
    // Bit 255 is the sign of x; the remaining 255 bits encode y little-endian.
    y[31] &= 0x7F;
    // Reject non-canonical y >= p = 2^255 - 19 = [0xED, 0xFF, ..., 0xFF, 0x7F].
    if y[31] == 0x7F && y[1..31].iter().all(|&byte| byte == 0xFF) && y[0] >= 0xED {
        return false;
    }
    !SMALL_ORDER_Y.contains(&y)
}

#[cfg(test)]
mod tests {
    use super::*;

    // These tests cover what is decided before any cryptography runs: the
    // shape of the key and of the signature, the key identifier and the mode.
    // The key material in them is all zeros and never reaches a signature
    // check. Tests with real keys and real signatures are in
    // `tests/dataset_signatures.rs`.

    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    fn base64(bytes: &[u8]) -> String {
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
    }

    /// A well-formed public key: algorithm `Ed`, key identifier, and the
    /// compressed RFC 8032 Ed25519 basepoint B (canonical and prime-order).
    fn key(key_id: [u8; 8]) -> String {
        let mut point = [0x66u8; 32];
        point[0] = 0x58;
        key_with_bytes(b"Ed", key_id, &point)
    }

    fn key_with_bytes(algorithm: &[u8; 2], key_id: [u8; 8], point: &[u8; 32]) -> String {
        let mut bytes = algorithm.to_vec();
        bytes.extend_from_slice(&key_id);
        bytes.extend_from_slice(point);
        base64(&bytes)
    }

    /// A well-formed signature file with 64 zero bytes for each signature.
    fn signature(algorithm: &[u8; 2], key_id: [u8; 8]) -> String {
        let mut bytes = algorithm.to_vec();
        bytes.extend_from_slice(&key_id);
        bytes.extend_from_slice(&[0; 64]);
        format!(
            "untrusted comment: test\n{}\ntrusted comment: test\n{}\n",
            base64(&bytes),
            base64(&[0; 64])
        )
    }

    const ID: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
    const OTHER_ID: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 9];

    #[test]
    fn the_test_encoder_is_base64() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xFB, 0xFF]), "+/8=");
    }

    #[test]
    fn rejects_a_malformed_public_key() {
        let good = key(ID);
        let signature = signature(b"ED", OTHER_ID);
        // A well-formed key gets past key decoding (and then fails later).
        assert_eq!(
            verify(b"", &signature, &good),
            Err(DatasetError::KeyIdMismatch)
        );
        for bad in [
            String::new(),
            "\n".to_string(),
            "not a key".to_string(),
            good[..good.len() - 4].to_string(),
            format!("{good}AAAA"),
            format!(" {good}"),
            format!("{good} "),
            // An unknown algorithm in the key.
            base64(&[b'X'; 42]),
            // Two lines without the comment line first.
            format!("{good}\n{good}"),
            format!("comment\n{good}"),
            // Three lines.
            format!("untrusted comment: key\n{good}\n{good}"),
            // The comment line alone.
            "untrusted comment: key\n".to_string(),
        ] {
            assert_eq!(
                verify(b"", &signature, &bad),
                Err(DatasetError::InvalidPublicKey),
                "key: {bad:?}"
            );
        }
    }

    #[test]
    fn accepts_both_forms_of_a_public_key() {
        let good = key(ID);
        let signature = signature(b"ED", OTHER_ID);
        for form in [
            good.clone(),
            format!("{good}\n"),
            format!("untrusted comment: minisign public key\n{good}"),
            format!("untrusted comment: minisign public key\n{good}\n"),
            format!("untrusted comment: minisign public key\r\n{good}\r\n"),
        ] {
            assert_eq!(
                verify(b"", &signature, &form),
                Err(DatasetError::KeyIdMismatch),
                "key: {form:?}"
            );
        }
    }

    #[test]
    fn rejects_a_malformed_signature() {
        let key = key(ID);
        let good = signature(b"ED", ID);
        let lines: Vec<&str> = good.lines().collect();
        for bad in [
            String::new(),
            "not a signature".to_string(),
            // Lines missing from the end.
            lines[..3].join("\n"),
            lines[..2].join("\n"),
            lines[..1].join("\n"),
            // The signature line cut short.
            format!(
                "{}\n{}\n{}\n{}\n",
                lines[0],
                &lines[1][..40],
                lines[2],
                lines[3]
            ),
            // The trusted comment line without its prefix.
            format!("{}\n{}\ncomment\n{}\n", lines[0], lines[1], lines[3]),
            // The comment signature cut short.
            format!(
                "{}\n{}\n{}\n{}\n",
                lines[0],
                lines[1],
                lines[2],
                &lines[3][..40]
            ),
        ] {
            assert_eq!(
                verify(b"", &bad, &key),
                Err(DatasetError::MalformedSignature),
                "signature: {bad:?}"
            );
        }
    }

    #[test]
    fn rejects_an_unknown_signature_algorithm() {
        assert_eq!(
            verify(b"", &signature(b"XX", ID), &key(ID)),
            Err(DatasetError::UnsupportedSignatureAlgorithm)
        );
    }

    #[test]
    fn rejects_a_signature_from_another_key_identifier() {
        assert_eq!(
            verify(b"", &signature(b"ED", OTHER_ID), &key(ID)),
            Err(DatasetError::KeyIdMismatch)
        );
    }

    #[test]
    fn rejects_a_signature_marked_as_legacy() {
        assert_eq!(
            verify(b"", &signature(b"Ed", ID), &key(ID)),
            Err(DatasetError::LegacySignature)
        );
    }

    #[test]
    fn rejects_public_keys_with_prehashed_algorithm_header() {
        let mut point = [0x66u8; 32];
        point[0] = 0x58;
        let prehashed_header_key = key_with_bytes(b"ED", ID, &point);
        assert!(prehashed_header_key.starts_with("RU"));
        assert_eq!(
            verify(b"", &signature(b"ED", ID), &prehashed_header_key),
            Err(DatasetError::InvalidPublicKey)
        );
    }

    #[test]
    fn rejects_non_canonical_and_small_order_ed25519_public_keys() {
        let sig = signature(b"ED", ID);
        // Non-canonical y >= p = 2^255 - 19 (y = p, y = p + 1 = non-canonical
        // identity, y = 2^255 - 1), with both sign bits.
        for low_byte in [0xEDu8, 0xEE, 0xFF] {
            for sign_bit in [0x00u8, 0x80] {
                let mut point = [0xFFu8; 32];
                point[0] = low_byte;
                point[31] = 0x7F | sign_bit;
                let bad_key = key_with_bytes(b"Ed", ID, &point);
                assert_eq!(
                    verify(b"", &sig, &bad_key),
                    Err(DatasetError::InvalidPublicKey),
                    "non-canonical y low_byte={low_byte:#X} sign={sign_bit:#X}"
                );
            }
        }
        // All eight small-order torsion points (and non-canonical x = 0 sign
        // variants), via their five canonical y-coordinates with both sign bits.
        for y in SMALL_ORDER_Y {
            for sign_bit in [0x00u8, 0x80] {
                let mut point = y;
                point[31] |= sign_bit;
                let bad_key = key_with_bytes(b"Ed", ID, &point);
                assert_eq!(
                    verify(b"", &sig, &bad_key),
                    Err(DatasetError::InvalidPublicKey),
                    "small-order y[0]={:#X} sign={sign_bit:#X}",
                    y[0]
                );
            }
        }
    }

    #[test]
    fn rejects_missing_untrusted_comment_prefix_and_trailing_lines() {
        let good_key = key(ID);
        let good_sig = signature(b"ED", ID);
        let lines: Vec<&str> = good_sig.lines().collect();
        for bad in [
            // Missing or malformed untrusted comment prefix on line 1.
            format!("not a comment\n{}\n{}\n{}\n", lines[1], lines[2], lines[3]),
            format!(
                "untrusted comment:\n{}\n{}\n{}\n",
                lines[1], lines[2], lines[3]
            ),
            // Trailing line after line 4 (text or blank).
            format!("{good_sig}trailing garbage\n"),
            format!("{good_sig}\n"),
        ] {
            assert_eq!(
                verify(b"", &bad, &good_key),
                Err(DatasetError::MalformedSignature),
                "signature: {bad:?}"
            );
        }
    }
}
