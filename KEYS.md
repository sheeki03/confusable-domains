# Signing keys

**No release key has been published yet.** No dataset release has been
signed, and this file holds no key.

The first dataset release will add the key here, in the same change that adds
the first signatures. From then on this file is where the key is published.

Until then the crate cannot be published: its manifest says
`publish = false`, because the first version on crates.io that carries the
dataset is to be one whose dataset is signed. The change that adds the key
and the signatures takes that line out, and a test fails if it does not.

[docs/verify.md](docs/verify.md) says how a release is verified with a key
from this file, and how the dataset in the repository can be checked until
there is one.

## What the key will sign

The key will sign dataset releases: the data file and its manifest, each with
a detached [minisign](https://jedisct1.github.io/minisign/) signature in a
file of the same name with `.minisig` appended.

It will be an Ed25519 minisign key, and its signatures will be prehashed.
Those are the only signatures the library's `Dataset::from_verified`
accepts.

## What an entry will carry

Each key published here will have one entry with these fields.

| Field | What it will say |
|---|---|
| Purpose | What the key signs. |
| Kind | The tool and the algorithm: minisign, Ed25519. |
| Public key | The key as minisign prints it: one line of base64. It is the value to pass to `minisign -P` and to `Dataset::from_verified`. |
| Key identifier | The identifier minisign shows for the key. It is a label and proves nothing by itself; only a signature check does. |
| Fingerprint | The SHA-256 digest of the public key line, for comparing the key with a copy from somewhere else. |
| In use since | The date, and the first dataset version signed with the key. |
| Status | Whether the key is in use, has been replaced, or must no longer be trusted, with the date of the change. |
| Published elsewhere | Any second place the same key is published, so that the two copies can be compared. |
| Succession | Who can sign if the key holder cannot, and how a later key is announced. |

A key that is replaced will keep its entry, with its status, so that older
releases can still be verified and it stays clear which key signed which
dataset version.

## How the key in use will be marked

The release workflow reads the public key from this file, and so does
`cargo run -p xtask -- release-key`, which prints it. So that both find the
key without guessing, the key in use will stand in a code block of its own
whose first line names it as `minisign-public-key`:

    ```minisign-public-key
    <the public key: one line of base64>
    ```

The file will hold exactly one such block, with the key as its only line. A
key that has been replaced keeps its entry, and its public key is then shown
in an ordinary code block, without that name.

Until the block is here, the release workflow stops at its first step and
creates nothing: `cargo run -p xtask -- check-release <tag>` fails and names
what is missing. It also fails while the data file or the manifest has no
signature file next to it.

## What is not a release key

The keys under `crates/confusable-domains/tests/fixtures/signatures/` are
throwaway test keys for the library's own tests. Their secret halves were
never stored. They are not release keys, and nothing signed with them is to
be trusted.
