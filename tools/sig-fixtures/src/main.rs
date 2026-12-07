// SPDX-License-Identifier: AGPL-3.0-only

//! One-off generator for the signature fixtures in
//! `crates/confusable-domains/tests/fixtures/signatures/`.
//!
//! It makes three throwaway minisign key pairs in memory, signs a few small
//! files with them, writes the files, the public keys and the signatures, and
//! exits. The secret keys are never written anywhere, so every run makes a
//! new, unrelated set of fixtures. See `README.md`.
//!
//! Usage: `cargo +stable run -- <output directory>`

use std::error::Error;
use std::fs;
use std::io::Cursor;
use std::path::Path;
use std::process::ExitCode;

use ed25519_dalek::{Signer, SigningKey};
use minisign::{KeyPair, PublicKey, SecretKey, SignatureBox};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The signed payload: a small, valid dataset in format version 1. Its
/// content is invented for the tests.
const SMALL_DATASET: &str = "confusable-domains-data\n\
    format-version 1\n\
    dataset-version 3\n\
    unicode-version 17.0.0\n\
    [confusables]\n\
    0031;006C\n\
    0153;006F 0065\n\
    0430;0061\n\
    [idna2008]\n\
    0000..002C;DISALLOWED\n\
    002D..002D;PVALID\n\
    002E..002F;DISALLOWED\n\
    0030..0039;PVALID\n\
    003A..0060;DISALLOWED\n\
    0061..007A;PVALID\n\
    007B..10FFFF;UNASSIGNED\n";

/// A second valid dataset with other content, signed with the same key. Its
/// signature is "a signature made for another file".
const OTHER_DATASET: &str = "confusable-domains-data\n\
    format-version 1\n\
    dataset-version 4\n\
    unicode-version 17.0.0\n\
    [confusables]\n\
    0430;0061\n\
    [idna2008]\n\
    0000..10FFFF;DISALLOWED\n";

/// A signed file that is not a dataset: with it the tests show that parsing
/// happens only after the signature has been accepted.
const NOT_A_DATASET: &str = "This file is signed with the same key, but it is not a dataset.\n";

// The layout of a serialised minisign secret key: algorithm (2 bytes), key
// derivation (2), checksum algorithm (2), salt (32), two limits (8 each),
// then the key identifier (8), the Ed25519 secret key (64) and a checksum.
const SECRET_KEY_ID: std::ops::Range<usize> = 54..62;
const SECRET_KEY_SEED: std::ops::Range<usize> = 62..94;
// The layout of a serialised public key: algorithm (2), key identifier (8),
// Ed25519 public key (32).
const PUBLIC_KEY_ID: std::ops::Range<usize> = 2..10;
const PUBLIC_KEY_BYTES: std::ops::Range<usize> = 10..42;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [directory] = arguments.as_slice() else {
        eprintln!("usage: cargo +stable run -- <output directory>");
        return ExitCode::FAILURE;
    };
    match run(Path::new(directory)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(directory: &Path) -> Result<()> {
    // Key A signs the fixtures. Key B is an unrelated key. Key C is a third
    // Ed25519 key that carries key A's key identifier.
    let a = KeyPair::generate_unencrypted_keypair()?;
    let b = KeyPair::generate_unencrypted_keypair()?;
    if a.pk.keynum() == b.pk.keynum() {
        return Err("keys A and B drew the same key identifier; run again".into());
    }
    let c = with_key_id(&KeyPair::generate_unencrypted_keypair()?, a.pk.keynum())?;
    if c.pk.keynum() != a.pk.keynum() || public_bytes(&c.pk) == public_bytes(&a.pk) {
        return Err("key C must carry key A's identifier and a different key".into());
    }

    let small = SMALL_DATASET.as_bytes();
    let other = OTHER_DATASET.as_bytes();
    let not_a_dataset = NOT_A_DATASET.as_bytes();

    let good = sign(&a, small, "throwaway test key A, file small-dataset.txt")?;
    let for_other = sign(&a, other, "throwaway test key A, file other-dataset.txt")?;
    let for_text = sign(
        &a,
        not_a_dataset,
        "throwaway test key A, file not-a-dataset.txt",
    )?;
    let by_b = sign(&b, small, "throwaway test key B, file small-dataset.txt")?;
    let by_c = sign(&c, small, "throwaway test key C, file small-dataset.txt")?;
    let legacy = sign_legacy(
        &a,
        small,
        "throwaway test key A, file small-dataset.txt, legacy mode",
    )?;

    let parts = SignatureParts::parse(&good)?;
    let flipped_signature = {
        let mut parts = parts.clone();
        // Byte 10 is the first byte of the Ed25519 signature.
        parts.signature[10] ^= 0x01;
        parts.render()
    };
    let flipped_comment_signature = {
        let mut parts = parts.clone();
        parts.comment_signature[0] ^= 0x01;
        parts.render()
    };
    let edited_comment = {
        let mut parts = parts.clone();
        parts.trusted_comment = parts.trusted_comment.replace("key A", "key Z");
        parts.render()
    };

    // Check every fixture with the signing crate's own verifier before
    // anything is written.
    expect(verifies(&a.pk, &good, small, false), true, "good")?;
    expect(verifies(&a.pk, &for_other, other, false), true, "other")?;
    expect(
        verifies(&a.pk, &for_text, not_a_dataset, false),
        true,
        "text",
    )?;
    expect(
        verifies(&a.pk, &for_other, small, false),
        false,
        "other file's signature",
    )?;
    expect(verifies(&b.pk, &by_b, small, false), true, "B with B")?;
    expect(verifies(&a.pk, &by_b, small, false), false, "B with A")?;
    expect(verifies(&b.pk, &good, small, false), false, "A with B")?;
    expect(verifies(&c.pk, &by_c, small, false), true, "C with C")?;
    expect(verifies(&a.pk, &by_c, small, false), false, "C with A")?;
    expect(verifies(&c.pk, &good, small, false), false, "A with C")?;
    expect(
        verifies(&a.pk, &legacy, small, true),
        true,
        "legacy, allowed",
    )?;
    expect(
        verifies(&a.pk, &legacy, small, false),
        false,
        "legacy, refused",
    )?;
    expect(
        verifies(&a.pk, &flipped_signature, small, false),
        false,
        "flipped signature",
    )?;
    expect(
        verifies(&a.pk, &flipped_comment_signature, small, false),
        false,
        "flipped comment signature",
    )?;
    expect(
        verifies(&a.pk, &edited_comment, small, false),
        false,
        "edited comment",
    )?;

    let files: [(&str, Vec<u8>); 15] = [
        ("small-dataset.txt", small.to_vec()),
        ("other-dataset.txt", other.to_vec()),
        ("not-a-dataset.txt", not_a_dataset.to_vec()),
        ("key-a.pub", public_key_file(&a.pk)?),
        ("key-b.pub", public_key_file(&b.pk)?),
        ("key-c.pub", public_key_file(&c.pk)?),
        ("small-dataset.txt.minisig", good.into_bytes()),
        ("other-dataset.txt.minisig", for_other.into_bytes()),
        ("not-a-dataset.txt.minisig", for_text.into_bytes()),
        ("small-dataset.txt.key-b.minisig", by_b.into_bytes()),
        ("small-dataset.txt.key-c.minisig", by_c.into_bytes()),
        ("small-dataset.txt.legacy.minisig", legacy.into_bytes()),
        (
            "small-dataset.txt.flipped-signature.minisig",
            flipped_signature.into_bytes(),
        ),
        (
            "small-dataset.txt.flipped-comment-signature.minisig",
            flipped_comment_signature.into_bytes(),
        ),
        (
            "small-dataset.txt.edited-comment.minisig",
            edited_comment.into_bytes(),
        ),
    ];

    // The fixtures are made once. A second run would replace them with an
    // unrelated set, so it has to be asked for by deleting the old ones.
    fs::create_dir_all(directory)?;
    for (name, _) in &files {
        if directory.join(name).exists() {
            return Err(format!(
                "{} already exists; delete the old fixtures first to make a new set",
                directory.join(name).display()
            )
            .into());
        }
    }
    for (name, bytes) in &files {
        fs::write(directory.join(name), bytes)?;
        println!("wrote {name}");
    }
    println!(
        "{} files written. The secret keys were held in memory only and are gone.",
        files.len()
    );
    Ok(())
}

/// Signs `data` in minisign's default (prehashed) mode and returns the text
/// of the signature file.
fn sign(key: &KeyPair, data: &[u8], trusted_comment: &str) -> Result<String> {
    let signature = minisign::sign(
        Some(&key.pk),
        &key.sk,
        Cursor::new(data),
        Some(trusted_comment),
        Some("signature from a throwaway test key"),
    )?;
    Ok(signature.into_string())
}

/// Signs `data` in minisign's legacy mode: the Ed25519 signature is over the
/// data itself, and the algorithm is written as `Ed`.
fn sign_legacy(key: &KeyPair, data: &[u8], trusted_comment: &str) -> Result<String> {
    let secret = key.sk.to_bytes();
    let seed: [u8; 32] = secret[SECRET_KEY_SEED].try_into()?;
    let signing_key = SigningKey::from_bytes(&seed);
    if signing_key.verifying_key().to_bytes() != public_bytes(&key.pk) {
        return Err("the secret key layout is not what this tool expects".into());
    }

    let signature = signing_key.sign(data).to_bytes();
    let mut signed_comment = signature.to_vec();
    signed_comment.extend_from_slice(trusted_comment.as_bytes());
    let comment_signature = signing_key.sign(&signed_comment).to_bytes();

    let mut first = b"Ed".to_vec();
    first.extend_from_slice(key.pk.keynum());
    first.extend_from_slice(&signature);
    Ok(SignatureParts {
        untrusted_comment: "signature from a throwaway test key".to_string(),
        signature: first,
        trusted_comment: trusted_comment.to_string(),
        comment_signature: comment_signature.to_vec(),
    }
    .render())
}

/// A copy of `key` that carries `key_id` as its key identifier.
fn with_key_id(key: &KeyPair, key_id: &[u8]) -> Result<KeyPair> {
    let mut secret = key.sk.to_bytes();
    secret[SECRET_KEY_ID].copy_from_slice(key_id);
    let mut public = key.pk.to_bytes();
    public[PUBLIC_KEY_ID].copy_from_slice(key_id);
    let changed = KeyPair {
        pk: PublicKey::from_bytes(&public)?,
        sk: SecretKey::from_bytes(&secret)?,
    };
    if changed.sk.keynum() != key_id || changed.pk.keynum() != key_id {
        return Err("the key layout is not what this tool expects".into());
    }
    Ok(changed)
}

/// The 32 bytes of the Ed25519 public key inside a minisign public key.
fn public_bytes(key: &PublicKey) -> [u8; 32] {
    let mut out = [0; 32];
    out.copy_from_slice(&key.to_bytes()[PUBLIC_KEY_BYTES]);
    out
}

/// The two lines of a minisign `.pub` file.
fn public_key_file(key: &PublicKey) -> Result<Vec<u8>> {
    Ok(key.to_box()?.into_string().into_bytes())
}

/// Whether the signing crate's own verifier accepts the signature.
fn verifies(key: &PublicKey, signature: &str, data: &[u8], allow_legacy: bool) -> bool {
    match SignatureBox::from_string(signature) {
        Ok(signature) => minisign::verify(
            key,
            &signature,
            Cursor::new(data),
            true,
            false,
            allow_legacy,
        )
        .is_ok(),
        Err(_) => false,
    }
}

fn expect(actual: bool, wanted: bool, what: &str) -> Result<()> {
    if actual == wanted {
        Ok(())
    } else {
        Err(format!("self-check failed: {what}: verifies = {actual}, wanted {wanted}").into())
    }
}

/// The four lines of a minisign signature file, with the two base64 lines
/// decoded.
#[derive(Clone)]
struct SignatureParts {
    /// The untrusted comment, without its prefix.
    untrusted_comment: String,
    /// Algorithm (2 bytes), key identifier (8) and Ed25519 signature (64).
    signature: Vec<u8>,
    /// The trusted comment, without its prefix.
    trusted_comment: String,
    /// The Ed25519 signature over the signature and the trusted comment.
    comment_signature: Vec<u8>,
}

impl SignatureParts {
    fn parse(text: &str) -> Result<SignatureParts> {
        let lines: Vec<&str> = text.lines().collect();
        let [untrusted, signature, trusted, comment_signature] = lines.as_slice() else {
            return Err("a signature file has four lines".into());
        };
        let parts = SignatureParts {
            untrusted_comment: untrusted
                .strip_prefix("untrusted comment: ")
                .ok_or("no untrusted comment")?
                .to_string(),
            signature: base64_decode(signature)?,
            trusted_comment: trusted
                .strip_prefix("trusted comment: ")
                .ok_or("no trusted comment")?
                .to_string(),
            comment_signature: base64_decode(comment_signature)?,
        };
        if parts.signature.len() != 74 || parts.comment_signature.len() != 64 {
            return Err("unexpected signature length".into());
        }
        // The encoder and decoder here must agree with the signing crate.
        if parts.render() != text {
            return Err("the signature file does not survive a round trip".into());
        }
        Ok(parts)
    }

    fn render(&self) -> String {
        format!(
            "untrusted comment: {}\n{}\ntrusted comment: {}\n{}\n",
            self.untrusted_comment,
            base64_encode(&self.signature),
            self.trusted_comment,
            base64_encode(&self.comment_signature)
        )
    }
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let mut group = [0u8; 3];
        group[..chunk.len()].copy_from_slice(chunk);
        let n = u32::from(group[0]) << 16 | u32::from(group[1]) << 8 | u32::from(group[2]);
        for (index, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if index <= chunk.len() {
                out.push(char::from(BASE64[(n >> shift) as usize & 63]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn base64_decode(text: &str) -> Result<Vec<u8>> {
    let digits = text.trim_end_matches('=');
    let mut out = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0;
    for byte in digits.bytes() {
        let value = BASE64
            .iter()
            .position(|&candidate| candidate == byte)
            .ok_or("not base64")?;
        buffer = buffer << 6 | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Ok(out)
}
