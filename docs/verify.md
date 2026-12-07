# Verifying a dataset release

This document says how to check that a dataset file is the one this project
released: with the minisign command-line tool, and with the library.

**The state today: no dataset release has been signed, and no release key has
been published.** [KEYS.md](../KEYS.md) will carry the key from the first
dataset release on. Until then there is no signature to verify, and sections
2 to 4 describe what will apply. Section 6 says how the dataset in this
repository can be checked now, without a signature.

## 1. What a dataset release consists of

The files to verify are these four.

| File | What it is |
|---|---|
| `confusable-domains-data-v<N>.txt` | The data file. `<N>` is the dataset version. [dataset-format.md](dataset-format.md) defines it. |
| `confusable-domains-data-v<N>.manifest.json` | The manifest: where the data came from, the digests of the sources and of the data file, and the licence of each part. |
| `confusable-domains-data-v<N>.txt.minisig` | A detached minisign signature of the data file. |
| `confusable-domains-data-v<N>.manifest.json.minisig` | A detached minisign signature of the manifest. |

The crate has one data file compiled into it, and
`confusable_domains::versions()` gives its dataset version.

A release on GitHub will carry two more files: `Unicode-3.0.txt`, the text of
the licence the data is under, and `conformance-report.md`, the counts of
every conformance suite at the released tag. Its notes will name the Unicode
version, the dataset version, the crate version and the IANA tables the tests
use, say why the data is Unicode 17.0.0, and list the SHA-256 digest of every
file of the release. `cargo run -p xtask -- release-notes <tag>` prints the
part of the notes that does not depend on the files.

Releases will be made by the workflow `.github/workflows/release.yml`, when a
tag `data-v<N>` or `v<version>` is pushed. Before it creates a release, the
workflow rebuilds the data file and the manifest from the pinned sources on
Linux and on macOS and compares each build with the committed files, and it
runs the commands of section 3 itself, as they are written there, with the
key from `KEYS.md`. If the signature files or the key are missing, it stops
at its first step and creates nothing.

## 2. The key

Signatures are made with [minisign](https://jedisct1.github.io/minisign/).
The release key will be an **Ed25519** minisign key, and signatures will be in
minisign's default mode for such a key, which is **prehashed**. Their files
end in `.minisig`.

Two things follow from what the library can read:

- The library verifies Ed25519 signatures only. Versions of minisign after
  0.12 create a key of another kind, SLH-DSA, unless `-E` is given, and write
  such signatures to files that end in `.minisig2`. The library does not read
  those.
- The library accepts prehashed signatures only. A signature made in
  minisign's legacy mode, with `-l`, is rejected even if it is otherwise
  valid.

Take the public key from `KEYS.md` in a copy of the repository you trust, or
from a second place that `KEYS.md` names. Do not take it from the place the
files came from: whoever can replace a file there can replace a key next to
it.

A minisign public key is one line of base64. In the commands below,
`PUBLIC_KEY` stands for that line.

## 3. With the minisign command-line tool

With the four files of a release in the current directory, three commands
check them. The example is for dataset version 1.

Check the signature of the data file:

```sh
minisign -V -H -P "$PUBLIC_KEY" \
    -x confusable-domains-data-v1.txt.minisig \
    -m confusable-domains-data-v1.txt
```

Check the signature of the manifest:

```sh
minisign -V -H -P "$PUBLIC_KEY" \
    -x confusable-domains-data-v1.manifest.json.minisig \
    -m confusable-domains-data-v1.manifest.json
```

Check that the manifest describes this data file:

```sh
shasum -a 256 confusable-domains-data-v1.txt
```

The options: `-V` verifies; `-H` requires the signature to be prehashed, as
the library does; `-P` gives the public key; `-x` names the signature file;
`-m` names the file that was signed.

What to expect:

- Each `minisign` command must end with exit status 0 and report that the
  signature and the comment signature are verified. It also prints the
  signature's trusted comment, which is signed too. With any other outcome,
  do not use the file.
- The digest that `shasum` prints must equal `provenance.data_file.sha256`
  in the manifest, and the file's length in bytes must equal
  `provenance.data_file.size`. On systems without `shasum`, `sha256sum`
  prints the same digest.

The versions of a dataset are in the first four lines of the data file, and
the signature covers them. Read them there, not in the file name:

```sh
head -n 4 confusable-domains-data-v1.txt
```

## 4. With the library

`Dataset::from_verified` takes the bytes of the data file, the text of the
signature file and the public key. It checks the signature before it parses a
single byte, and it returns a dataset only if the signature holds and the
data is a valid dataset.

```rust
use confusable_domains::dataset::Dataset;

/// Loads a released data file. `public_key` is the key from KEYS.md, and
/// `lowest_dataset_version` is the oldest dataset the caller accepts.
fn load_release(
    data: &[u8],
    signature: &str,
    public_key: &str,
    lowest_dataset_version: u32,
) -> Result<Dataset, String> {
    // The signature first. The data is parsed only if it holds.
    let dataset = Dataset::from_verified(data, signature, public_key)
        .map_err(|error| format!("not a verified dataset: {error}"))?;

    // The versions come from the signed header of the data.
    let unicode_version = confusable_domains::versions().unicode_version;
    if dataset.unicode_version() != unicode_version {
        return Err(format!(
            "the dataset is Unicode {}, and this build works with Unicode {unicode_version}",
            dataset.unicode_version()
        ));
    }
    if dataset.dataset_version() < lowest_dataset_version {
        return Err(format!(
            "dataset version {} is older than {lowest_dataset_version}",
            dataset.dataset_version()
        ));
    }
    Ok(dataset)
}
```

The public key may be given as the base64 line alone or as the two lines of
a minisign `.pub` file.

When verification fails, the error says why:

| Error | Meaning |
|---|---|
| `TooLarge` | The data is longer than 4 MiB. Nothing else was looked at. |
| `InvalidPublicKey` | The key is not an Ed25519 minisign public key. |
| `MalformedSignature` | The signature text is not a minisign signature file. |
| `UnsupportedSignatureAlgorithm` | The signature is of a kind the library does not read. |
| `KeyIdMismatch` | The signature names another key. |
| `LegacySignature` | The signature is in legacy mode. |
| `SignatureMismatch` | The signature does not verify for this data and this key, or its trusted comment was changed. |
| any other variant | The signature holds, and the signed data is not a valid dataset. |

The two checks after `from_verified` in the example are the caller's, because
the library does not make them:

- **The Unicode version.** The functions that take a dataset combine it with
  character data of the Unicode version the crate was built with. A dataset
  of another Unicode version loads, and results would mix the two.
- **Freshness.** A valid signature shows that the key holder signed this
  file. It does not show that the file is the newest one: an older signed
  dataset verifies just as well. A caller that must not go back to an older
  dataset compares the dataset version with the lowest one it accepts.

## 5. What a signature covers

- **Every byte of the file**, and so the three versions in the header of a
  data file.
- **The trusted comment** of the signature file.
- **Not the untrusted comment**, the first line of a signature file. Its text
  after `untrusted comment: ` can be changed without making the signature
  invalid, and neither the library nor this procedure uses it. The library
  still requires the four-line minisign structure (`untrusted comment: ` on
  line 1 and no trailing lines after line 4), and rejects public keys that do
  not carry the `Ed` header or encode a non-canonical or small-order Ed25519
  point.
- **Not the file name.**
- **Not the key identifier's honesty.** The identifier in a key and in a
  signature is a label that whoever makes a key can choose. A signature by
  another key that carries the same identifier is rejected by the signature
  check itself, as `SignatureMismatch`.

## 6. What can be checked today

No release has been signed, so the dataset in this repository is checked by
rebuilding it. The data file is derived mechanically from two Unicode files
that are pinned in `data/sources/` by their SHA-256 digests.

```sh
cargo run -p xtask -- verify-sources
cargo run -p xtask -- check-dataset
```

The first command fails if a file under `data/sources/` does not have the
digest that `data/sources/SHA256SUMS` records for it. The second builds the
data file and the manifest again from the pinned sources and fails unless the
committed files are the same, byte for byte. `data/SOURCES.md` gives the
address each source file was published at, so the digests can be compared
with the originals.

The dataset compiled into the crate is that committed data file. When the
library loads it with `Dataset::embedded()`, it checks no signature: the file
is part of the crate's source and is trusted the way the code is.

## 7. Test keys

The keys and signatures under
`crates/confusable-domains/tests/fixtures/signatures/` are throwaway test
material for the library's own tests. Their secret halves were never stored.
They are not release keys, and nothing signed with them is to be trusted.
