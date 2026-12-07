# Signature test fixtures

These files are test inputs for `tests/dataset_signatures.rs`. They let the
tests check `Dataset::from_verified` against real minisign keys and real
signatures, including every way a signature has to be rejected.

**The keys here are throwaway test keys.** They were made for these fixtures
and for nothing else. Their secret halves existed only in the memory of the
generator while it ran; they were never written to disk and no longer exist.
Nobody can sign anything else with them. They are not release keys, and
nothing signed by them should be trusted.

## How the files were made

All files in this directory except this one were written in a single run of
the generator in `tools/sig-fixtures/` on 2026-12-06, with Rust 1.99.1:

```sh
cd tools/sig-fixtures
cargo +stable run -- ../../crates/confusable-domains/tests/fixtures/signatures
```

The generator makes its keys with the operating system's random number
generator, so a second run gives a different, unrelated set of files. The
files are therefore committed, not rebuilt. The generator checked each
signature with the signing crate's own verifier before it wrote anything.

The generator is a separate crate outside the workspace, because the Rust
signing crate does not build on the workspace's minimum Rust version. The
tests need only the files.

## The files

Payloads:

| File | What it is |
|---|---|
| `small-dataset.txt` | A small valid dataset in format version 1, with invented content. The payload most signatures here were made for. |
| `other-dataset.txt` | A second valid dataset with different content. |
| `not-a-dataset.txt` | A line of text that is not a dataset. |

Keys, each in minisign's public key file format:

| File | What it is |
|---|---|
| `key-a.pub` | Key A, the key the tests trust. Key identifier `1C59286A2B0CBF9A`. |
| `key-b.pub` | Key B, an unrelated key with its own identifier, `25719992A0A37E19`. |
| `key-c.pub` | Key C, a different Ed25519 key that states key A's identifier, `1C59286A2B0CBF9A`. A key identifier is a label chosen when the key is made, not a digest of the key, so anyone can make such a key. |

Signatures:

| File | Made with | What it is | Expected result with key A |
|---|---|---|---|
| `small-dataset.txt.minisig` | A | A good prehashed signature of `small-dataset.txt`. | Accepted |
| `other-dataset.txt.minisig` | A | A good signature of `other-dataset.txt`: for `small-dataset.txt` it is a signature made for another file. | Accepted for its own file, `SignatureMismatch` for the other |
| `not-a-dataset.txt.minisig` | A | A good signature of `not-a-dataset.txt`. | The signature is accepted, then the parser rejects the data |
| `small-dataset.txt.key-b.minisig` | B | A good signature by key B. | `KeyIdMismatch` |
| `small-dataset.txt.key-c.minisig` | C | A good signature by key C. It carries key A's identifier. | `SignatureMismatch` |
| `small-dataset.txt.legacy.minisig` | A | A real signature in minisign's legacy mode: Ed25519 over the file itself, algorithm written as `Ed`. A verifier that allows legacy signatures accepts it. | `LegacySignature` |
| `small-dataset.txt.flipped-signature.minisig` | A | The good signature with one bit of the Ed25519 signature flipped. | `SignatureMismatch` |
| `small-dataset.txt.flipped-comment-signature.minisig` | A | The good signature with one bit of the trusted-comment signature flipped. | `SignatureMismatch` |
| `small-dataset.txt.edited-comment.minisig` | A | The good signature with its trusted comment changed after signing. | `SignatureMismatch` |

The cases "a flipped data byte" and "a truncated file" need no file of their
own: the tests change `small-dataset.txt` in memory.

Do not edit these files. They are exempt from end-of-line conversion in
`.gitattributes`, because a signature is over the exact bytes.
