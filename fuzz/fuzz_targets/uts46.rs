// SPDX-License-Identifier: AGPL-3.0-only

//! Fuzz target for UTS #46 processing.
//!
//! The input is a name as bytes. It goes through the byte entry points, and
//! through the string entry points as text, with U+FFFD in place of what is
//! not UTF-8.
//!
//! Properties, each of which holds for every input:
//!
//! - no function panics;
//! - the byte entry points give what the string entry points give for
//!   well-formed input, and `IllFormedUtf8` at the right offset otherwise;
//! - an ASCII form, when there is one, is ASCII: lower-case letters, digits,
//!   hyphens and dots, 1 to 253 bytes in labels of 1 to 63 bytes, with no dot
//!   at the end;
//! - an ASCII form is its own ASCII form;
//! - a name that has an ASCII form has a Unicode form without error, and
//!   each of the two forms converts to the other;
//! - a Unicode form without error is its own Unicode form.

#![no_main]

use confusable_domains::uts46::{
    to_ascii, to_ascii_bytes, to_unicode, to_unicode_bytes, Uts46Error,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let (shown, unicode_result) = to_unicode_bytes(data);
    let ascii_result = to_ascii_bytes(data);

    match std::str::from_utf8(data) {
        Ok(name) => {
            assert_eq!(to_unicode(name), (shown, unicode_result));
            assert_eq!(to_ascii(name), ascii_result);
            check_name(name);
        }
        Err(error) => {
            let expected = Uts46Error::IllFormedUtf8 {
                valid_up_to: error.valid_up_to(),
            };
            assert_eq!(unicode_result, Err(expected));
            assert_eq!(ascii_result, Err(expected));
            // The string returned with the error is documented to be the one
            // for the input as `String::from_utf8_lossy` reads it.
            let lossy = String::from_utf8_lossy(data);
            assert_eq!(shown, to_unicode(&lossy).0);
            check_name(&lossy);
        }
    }
});

/// The properties of the two operations on well-formed input.
fn check_name(name: &str) {
    let (unicode, unicode_result) = to_unicode(name);
    let ascii_result = to_ascii(name);

    // Errors can be displayed.
    for error in [unicode_result.err(), ascii_result.clone().err()]
        .into_iter()
        .flatten()
    {
        let _ = error.to_string();
    }

    if unicode_result.is_ok() {
        assert_eq!(
            to_unicode(&unicode),
            (unicode.clone(), Ok(())),
            "the Unicode form of {name:?} is not its own Unicode form"
        );
    }

    let Ok(ascii) = ascii_result else {
        return;
    };
    check_ascii_form(name, &ascii);
    assert_eq!(
        to_ascii(&ascii),
        Ok(ascii.clone()),
        "the ASCII form of {name:?} is not its own ASCII form"
    );
    assert_eq!(
        unicode_result,
        Ok(()),
        "{name:?} has the ASCII form {ascii:?} and an error in ToUnicode"
    );
    assert_eq!(
        to_unicode(&ascii),
        (unicode.clone(), Ok(())),
        "the ASCII form of {name:?} does not convert to its Unicode form"
    );
    assert_eq!(
        to_ascii(&unicode),
        Ok(ascii),
        "the Unicode form of {name:?} does not convert to its ASCII form"
    );
}

/// What the documentation of `to_ascii` says of its result.
fn check_ascii_form(name: &str, ascii: &str) {
    assert!(
        ascii.bytes().all(|byte| byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || byte == b'-'
            || byte == b'.'),
        "the ASCII form of {name:?} is {ascii:?}"
    );
    assert!(
        (1..=253).contains(&ascii.len()),
        "the ASCII form of {name:?} has {} bytes",
        ascii.len()
    );
    for label in ascii.split('.') {
        assert!(
            (1..=63).contains(&label.len()),
            "the ASCII form of {name:?} has a label of {} bytes",
            label.len()
        );
    }
}
