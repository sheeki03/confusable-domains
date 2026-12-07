// SPDX-License-Identifier: AGPL-3.0-only

//! Fuzz target for the UTS #39 skeletons.
//!
//! The input is read as text, with U+FFFD in place of what is not UTF-8, and
//! its skeletons are taken with the dataset compiled into the crate, in all
//! three directions.
//!
//! Properties, each of which holds for every input:
//!
//! - no function panics;
//! - `bidi_skeleton`, which may skip the reordering, gives what the full
//!   path gives, which never skips it;
//! - `skeleton` is `bidi_skeleton` for a left-to-right context;
//! - the reordering loses and adds no character: the sequences after rules
//!   L2 and L3 hold exactly the characters of the input, and rule L4
//!   replaces characters one for one;
//! - the full path is the internal skeleton of the sequence after rule L4;
//! - a skeleton has at most 16 times `MAX_PROTOTYPE_CODE_POINTS` characters
//!   for each character of the input, the bound the module documents: four
//!   for a decomposition, times the longest prototype, times four again.
//!
//! Skeleton idempotence is not asserted, because it does not hold.

#![no_main]

use confusable_domains::dataset::{Dataset, MAX_PROTOTYPE_CODE_POINTS};
use confusable_domains::skeleton::{
    bidi_skeleton, bidi_skeleton_full_path, bidi_skeleton_steps, internal_skeleton, skeleton,
    Direction,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let input = String::from_utf8_lossy(data);
    let dataset = Dataset::embedded();

    check_length(&input, &internal_skeleton(dataset, &input));

    for direction in [
        Direction::LeftToRight,
        Direction::RightToLeft,
        Direction::FirstStrong,
    ] {
        let result = bidi_skeleton(dataset, direction, &input);
        let full_path = bidi_skeleton_full_path(dataset, direction, &input);
        assert_eq!(
            result, full_path,
            "{direction:?}: bidi_skeleton and the full path differ for {input:?}"
        );
        check_length(&input, &result);

        let steps = bidi_skeleton_steps(direction, &input);
        let characters = sorted_characters(&input);
        assert_eq!(
            sorted_characters(&steps.reordered),
            characters,
            "{direction:?}: rule L2 lost or added a character of {input:?}"
        );
        assert_eq!(
            sorted_characters(&steps.marks_after_bases),
            characters,
            "{direction:?}: rule L3 lost or added a character of {input:?}"
        );
        assert_eq!(
            steps.mirrored.chars().count(),
            characters.len(),
            "{direction:?}: rule L4 changed the number of characters of {input:?}"
        );
        assert_eq!(
            internal_skeleton(dataset, &steps.mirrored),
            full_path,
            "{direction:?}: the full path is not the internal skeleton of its last step for {input:?}"
        );
    }

    assert_eq!(
        skeleton(dataset, &input),
        bidi_skeleton(dataset, Direction::LeftToRight, &input)
    );
});

/// The characters of `text` in code point order, so that two strings with
/// the same characters in another order compare equal.
fn sorted_characters(text: &str) -> Vec<char> {
    let mut characters: Vec<char> = text.chars().collect();
    characters.sort_unstable();
    characters
}

/// The documented bound on how much longer than its input a skeleton can be.
fn check_length(input: &str, skeleton: &str) {
    let limit = input.chars().count() * 4 * MAX_PROTOTYPE_CODE_POINTS * 4;
    let length = skeleton.chars().count();
    assert!(
        length <= limit,
        "a skeleton of {length} characters for {} characters of input: {input:?}",
        input.chars().count()
    );
}
