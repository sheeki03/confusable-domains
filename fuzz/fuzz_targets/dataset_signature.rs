// SPDX-License-Identifier: AGPL-3.0-only

//! Fuzz target for the signature check of a dataset.
//!
//! The input is three parts, separated by its first two NUL bytes: a public
//! key, the text of a signature file, and a data file. The key and the
//! signature are read as text, with U+FFFD in place of what is not UTF-8.
//! All three go to `Dataset::from_verified`.
//!
//! Properties, each of which holds for every input:
//!
//! - `from_verified` does not panic, whatever the key, the signature text
//!   and the data are;
//! - a dataset it returns is the dataset `from_unverified` parses from the
//!   same data: verifying adds a check and changes nothing else, so data
//!   that is not a dataset is never accepted with a signature;
//! - a key given as the two lines of a `.pub` file gives the result that
//!   its second line gives alone.
//!
//! That a signature is refused when it should be is not asserted here. The
//! target cannot tell which of its inputs carry a signature that holds;
//! the library's tests on signed fixtures assert each refusal by name.

#![no_main]

use confusable_domains::dataset::Dataset;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut parts = data.splitn(3, |byte| *byte == 0);
    let key = String::from_utf8_lossy(parts.next().unwrap_or_default());
    let signature = String::from_utf8_lossy(parts.next().unwrap_or_default());
    let payload = parts.next().unwrap_or_default();

    let result = Dataset::from_verified(payload, &signature, &key);
    match &result {
        Ok(dataset) => assert_eq!(
            Dataset::from_unverified(payload).as_ref(),
            Ok(dataset),
            "a verified dataset is not what the same data parses to"
        ),
        Err(error) => {
            // An error can be displayed.
            let _ = error.to_string();
        }
    }

    // The two forms of a public key.
    let mut lines = key.lines();
    if let (Some(comment), Some(encoded), None) = (lines.next(), lines.next(), lines.next()) {
        if comment.starts_with("untrusted comment:") {
            assert_eq!(
                Dataset::from_verified(payload, &signature, encoded),
                result,
                "the key file {key:?} and its second line give different results"
            );
        }
    }
});
