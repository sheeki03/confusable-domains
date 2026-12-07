# sig-fixtures

A one-off generator for the signature test fixtures in
`crates/confusable-domains/tests/fixtures/signatures/`.

The library verifies minisign signatures with `minisign-verify`, which only
verifies. To test verification, something has to sign. The Rust signing crate,
`minisign`, needs a newer Rust than this repository's minimum (1.83), so it
cannot be a dependency of the workspace, not even for tests. This crate keeps
it apart:

- it has its own empty `[workspace]` table and is not a member of the
  repository's workspace, so `cargo` commands run at the repository root never
  build it or resolve its dependencies;
- it is built with the stable toolchain only;
- its output is committed, and the tests read only that output.

## What it does

In one run it:

1. makes three throwaway minisign key pairs in memory: key A, key B, and key
   C, which is a different Ed25519 key given key A's key identifier;
2. signs three small payloads, which are constants in `src/main.rs`, in
   minisign's default prehashed mode;
3. makes one legacy-mode signature with `ed25519-dalek`, because the signing
   crate no longer produces them: an Ed25519 signature over the file itself;
4. derives three tampered copies of the good signature: one bit flipped in
   the signature, one bit flipped in the trusted-comment signature, and an
   edited trusted comment;
5. checks every one of these with the signing crate's own verifier: the good
   ones must verify, the legacy one must verify only when legacy signatures
   are allowed, and the others must fail;
6. writes the payloads, the three public keys and the signatures.

The secret keys are never written anywhere. They are gone when the process
exits. That is the point: the committed public keys cannot be used to sign
anything else.

## Running it

```sh
cd tools/sig-fixtures
cargo +stable run -- <output directory>
```

Each run makes new random keys, so its output is unrelated to any earlier
run. The tool refuses to overwrite existing fixtures: delete the old files
first if a new set is really wanted, and commit all of the new files together.

The committed fixtures were made once, on 2026-12-06. Their directory has a
`README.md` that lists every file.

## Dependencies

`minisign` 0.10.0 (MIT) and `ed25519-dalek` 2.2 (BSD-3-Clause), pinned by this
crate's own `Cargo.lock`. Neither is a dependency of the published crate or of
anything else in the repository.

The CI workflow checks this lock file with cargo-deny, by the rules of
`deny.toml` in this directory:

```sh
cargo deny --manifest-path tools/sig-fixtures/Cargo.toml --config tools/sig-fixtures/deny.toml check
```

They are the rules of the workspace with two additions. The 3-clause BSD
licence is allowed for `curve25519-dalek`, `ed25519-dalek` and `subtle`. And
one advisory is set aside, RUSTSEC-2026-0620 against `curve25519-dalek`
4.1.3: a wrong result in a backend that only a nightly toolchain builds,
while this tool is built with stable and signs nothing but test fixtures.
