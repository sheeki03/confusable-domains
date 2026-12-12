# Fuzz targets

This directory holds the fuzz targets of `confusable-domains`. They are run
with [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz), which drives
libFuzzer. `docs/conformance.md`, section 11, says when CI runs them.

The crate here is not part of the repository's workspace. It needs a nightly
compiler, and the workspace builds with stable Rust and with Rust 1.83. It has
its own lock file, `Cargo.lock`, which is committed.

The CI workflow checks that lock file with cargo-deny, by the rules of
`deny.toml` in this directory, which are the rules of the workspace with one
addition. `libfuzzer-sys` carries the libFuzzer sources of LLVM, which are
under the University of Illinois/NCSA Open Source License, and that licence
is allowed for that one crate. It is linked into the fuzz targets and never
into the library.

## The targets

Every property a target asserts is a theorem: it holds for every input, so a
failure is a bug in the library and never bad luck. Each target's file under
`fuzz_targets/` lists its properties in full.

| Target | Input | What it asserts, besides that nothing panics |
|---|---|---|
| `dataset_parser` | a data file | A file the parser accepts is the one valid spelling of its content, by a second reader in the target; the dataset's lookups return what the file's lines say; the functions that take a dataset work with any dataset the parser accepts, and a name accepted with one has an ASCII form of lower-case letters, digits, hyphens and dots. |
| `dataset_signature` | a public key, a signature file and a data file | A dataset that `Dataset::from_verified` returns is the dataset the same data parses to without a signature, so data that is not a dataset is never accepted with one; a key given as a key file gives the result its key line gives alone. |
| `punycode` | text | `decode(encode(x)) == x` whenever `encode(x)` succeeds; an encoding is ASCII and within the length limit; `encode` fails only when the encoding would be above that limit. |
| `uts46` | a name, as bytes | The ASCII form of a name is lower-case letters, digits, hyphens and dots within the DNS length limits, and is its own ASCII form; the ASCII form and the Unicode form convert to each other; the byte entry points agree with the string ones. |
| `idna2008` | a name, as bytes | An accepted name validates again, from its ASCII form and from its Unicode form, to the same result; nothing is mapped; the byte entry point agrees with the string one. |
| `skeleton` | text | The skeleton with the shortcut that skips the reordering equals the skeleton without it, in every direction; the reordering loses no character and adds none; a skeleton is within the documented length bound. |

Two statements that look like properties are not asserted, because they do
not hold: `encode(decode(s)) == s`, since the Punycode decoder reads digits in
either case; and skeleton idempotence. Even the internal skeleton changes
on a second pass for 13 individual Unicode 17.0.0 characters. The public
skeleton also reorders bidirectional text.

## Running them

Install cargo-fuzz and the nightly toolchain that
`.github/workflows/fuzz.yml` pins:

```sh
cargo install cargo-fuzz --version 0.13.2 --locked
rustup toolchain install nightly-2026-12-06 --profile minimal
```

Then, from the root of the repository:

```sh
# Run every committed input through its target, once.
RUSTUP_TOOLCHAIN=nightly-2026-12-06 fuzz/fuzz.sh replay

# Fuzz every target for 300 seconds.
RUSTUP_TOOLCHAIN=nightly-2026-12-06 fuzz/fuzz.sh run 300

# The same for one target.
FUZZ_TARGETS=skeleton RUSTUP_TOOLCHAIN=nightly-2026-12-06 fuzz/fuzz.sh run 300
```

`fuzz/fuzz.sh` is the script the workflow runs. In a timed run, the inputs
the fuzzer finds go to `target/fuzz-corpus/<target>/`, or to the directory
given as a third argument, and after a clean run that directory is minimized
with libFuzzer's `-merge=1` so cached nightly corpora stay compact. The
committed corpus is read and never written to. An input is at most 4,096
bytes, and one that takes more than 60 seconds counts as a failure.

When a target fails, libFuzzer writes the input to
`fuzz/artifacts/<target>/` and prints the panic message. To run that input
again:

```sh
cargo +nightly-2026-12-06 fuzz run <target> fuzz/artifacts/<target>/<file>
```

A plain `cargo fuzz run <target>` also works. It writes what it finds into
`fuzz/corpus/<target>/`, next to the committed inputs; remove any unwanted
generated files before committing. Until they are removed, or added to the
list described below, the test of the corpus list in `xtask` fails.

## The committed corpus

`fuzz/corpus/<target>/` holds the seed inputs each target starts from, which
are also the inputs the deterministic CI check replays. Every file in
`fuzz/corpus/<target>/` is checked by `fuzz/fuzz.sh replay` on every pull
request.

`fuzz/corpus/SHA256SUMS` lists every input with its SHA-256 digest. Many
inputs hold characters that cannot be seen, and some are not UTF-8, so a
changed, lost or added input would not show in a review of the directory. A
unit test of `xtask` fails if the directory and the list disagree, or if a
target has no input. `xxd fuzz/corpus/<target>/<file>` shows the bytes of an
input.

To add a seed or regression input:

1. Put the file in `fuzz/corpus/<target>/`.
2. Write the list again:

   ```sh
   (cd fuzz/corpus && find . -type f ! -name SHA256SUMS | sed 's|^\./||' | LC_ALL=C sort | xargs shasum -a 256 > SHA256SUMS)
   ```

3. Run `RUSTUP_TOOLCHAIN=nightly-2026-12-06 fuzz/fuzz.sh replay` and
   `cargo test -p xtask --locked`.

## When a target fails

The failure is a bug in the library or a property that is not a theorem.
Either way:

1. Keep the input from `fuzz/artifacts/<target>/`.
2. Reproduce it as a unit test of the library, in the module the bug is in,
   and fix the library. If the property was wrong, correct the target and say
   why in its header.
3. Copy the input into `fuzz/corpus/<target>/` and write the list again, as
   above, so that the replay covers it from then on.
