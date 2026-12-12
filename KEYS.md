# Dataset signing keys

## Current key

Use this Ed25519 public key to verify both the data file and its provenance
manifest, starting with dataset version 1. The key is also distributed as
[`release.pub`](crates/confusable-domains/release.pub) in the library crate.

```minisign-public-key
RWRp9qByv5ke+6Nl0F6SzRX/RpwV8A/gFhj9t34BTKqgxke0t/41PGKa
```

- Minisign key ID: `FB1E99BF72A0F669`
- SHA-256 of the base64 line, without a line ending:
  `0a6a96bab246a76769baac83a74ae905a845445e9ffa093bf11b02d3be53b9b3`

Pin the full key from a trusted copy. A key ID is not proof of identity.
A checksum or public key downloaded with an untrusted file cannot authenticate
it. Compare against a previously verified checkout or confirm the fingerprint
with the maintainer through a separate trusted channel. See [Verifying a
dataset](docs/verify.md) for the commands and rollback checks.

## Changes of key

Before accepting a replacement, check the rotation notice and confirm the new
key independently. For routine rotation, the notice should be signed with the
previous key. In case of suspected compromise, stop accepting new signatures
from the affected key and use an independent channel. Retired keys and the
versions they signed will be listed here, separately from the current key.

The keys in the test fixtures are never release keys.
