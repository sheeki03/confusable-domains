// SPDX-License-Identifier: AGPL-3.0-only

//! Fuzz target for the Punycode codec.
//!
//! The input is read as text, with U+FFFD in place of what is not UTF-8. It
//! is given to `encode` as a string to encode and to `decode` as a Punycode
//! form to decode.
//!
//! Properties, each of which holds for every input:
//!
//! - neither function panics;
//! - `encode` fails for one reason only, that the encoding would be longer
//!   than `MAX_ENCODED_LEN` bytes;
//! - whatever `encode` returns is ASCII and at most `MAX_ENCODED_LEN` bytes;
//! - `decode(encode(x)) == x` whenever `encode(x)` succeeds, for the input
//!   and for whatever `decode` made of the input.
//!
//! The last two rest on the length limit. A string within it has at most
//! 3,855 characters, and for that many the 32-bit numbers of the codec
//! cannot overflow, in the encoder or in the decoder. Without the limit
//! there are strings of 3,856 characters that the encoder encodes and the
//! decoder cannot read back; the seed `decoder-overflow` is one.
//!
//! `encode(decode(s)) == s` is not asserted, because it does not hold: the
//! decoder reads digits in either case.

#![no_main]

use confusable_domains::punycode::{decode, encode, PunycodeError, MAX_ENCODED_LEN};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let input = String::from_utf8_lossy(data);

    encode_then_decode(&input);
    if let Ok(decoded) = decode(&input) {
        // A string the decoder produced is a string like any other.
        encode_then_decode(&decoded);
    }
});

/// Checks that `text`, if it can be encoded, comes back from its encoding.
fn encode_then_decode(text: &str) {
    let encoded = match encode(text) {
        Ok(encoded) => encoded,
        Err(error) => {
            assert_eq!(error, PunycodeError::TooLong, "{text:?}");
            return;
        }
    };
    assert!(encoded.is_ascii(), "{text:?} encodes to {encoded:?}");
    assert!(
        encoded.len() <= MAX_ENCODED_LEN,
        "{text:?} encodes to {} bytes",
        encoded.len()
    );
    assert_eq!(
        decode(&encoded).as_deref(),
        Ok(text),
        "decode(encode(x)) is not x, with encode(x) = {encoded:?}"
    );
}
