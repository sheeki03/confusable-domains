// SPDX-License-Identifier: AGPL-3.0-only

//! Fuzz target for strict IDNA2008 validation.
//!
//! The input is a name as bytes. It goes through `validate_bytes`, and
//! through `validate` as text, with U+FFFD in place of what is not UTF-8.
//!
//! Properties, each of which holds for every input:
//!
//! - no function panics;
//! - `validate_bytes` gives what `validate` gives for well-formed input, and
//!   `IllFormedUtf8` at the right offset otherwise;
//! - an accepted name validates again from its ASCII form and from its
//!   Unicode form, to the same result;
//! - the ASCII form of an accepted name is lower-case letters, digits,
//!   hyphens and dots, 1 to 253 bytes in labels of 1 to 63 bytes, with no dot
//!   at the end;
//! - nothing is mapped: each label of an accepted name is, byte for byte, the
//!   label at the same place in the ASCII form or in the Unicode form.

#![no_main]

use confusable_domains::dataset::Dataset;
use confusable_domains::idna2008::{
    validate, validate_bytes, validate_with, Idna2008Error, ValidName, MAX_LABEL_LEN, MAX_NAME_LEN,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let result = validate_bytes(data);

    match std::str::from_utf8(data) {
        Ok(name) => {
            assert_eq!(validate(name), result);
            check_name(name);
        }
        Err(error) => {
            assert_eq!(
                result,
                Err(Idna2008Error::IllFormedUtf8 {
                    valid_up_to: error.valid_up_to(),
                })
            );
            check_name(&String::from_utf8_lossy(data));
        }
    }
});

/// The properties of validation on well-formed input.
fn check_name(name: &str) {
    let result = validate(name);
    assert_eq!(validate_with(Dataset::embedded(), name), result);

    let valid = match result {
        Ok(valid) => valid,
        Err(error) => {
            // An error can be displayed.
            let _ = error.to_string();
            return;
        }
    };

    assert_eq!(
        validate(valid.ascii()).as_ref(),
        Ok(&valid),
        "{name:?} is valid and its ASCII form does not validate to the same result"
    );
    assert_eq!(
        validate(valid.unicode()).as_ref(),
        Ok(&valid),
        "{name:?} is valid and its Unicode form does not validate to the same result"
    );
    check_ascii_form(name, &valid);
    check_nothing_is_mapped(name, &valid);
}

/// What the documentation of `ValidName::ascii` says of the ASCII form.
fn check_ascii_form(name: &str, valid: &ValidName) {
    let ascii = valid.ascii();
    assert!(
        ascii.bytes().all(|byte| byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || byte == b'-'
            || byte == b'.'),
        "the ASCII form of {name:?} is {ascii:?}"
    );
    assert!(
        (1..=MAX_NAME_LEN).contains(&ascii.len()),
        "the ASCII form of {name:?} has {} bytes",
        ascii.len()
    );
    for label in ascii.split('.') {
        assert!(
            (1..=MAX_LABEL_LEN).contains(&label.len()),
            "the ASCII form of {name:?} has a label of {} bytes",
            label.len()
        );
    }
}

/// A valid name is returned as it was written: every label of the input is
/// the label at the same place in one of the two forms.
fn check_nothing_is_mapped(name: &str, valid: &ValidName) {
    let written: Vec<&str> = name.split('.').collect();
    let ascii: Vec<&str> = valid.ascii().split('.').collect();
    let unicode: Vec<&str> = valid.unicode().split('.').collect();
    assert_eq!(written.len(), ascii.len(), "{name:?}: {valid:?}");
    assert_eq!(written.len(), unicode.len(), "{name:?}: {valid:?}");
    for (index, label) in written.iter().enumerate() {
        assert!(
            ascii.get(index) == Some(label) || unicode.get(index) == Some(label),
            "label {index} of {name:?} is in neither form: {valid:?}"
        );
    }
}
