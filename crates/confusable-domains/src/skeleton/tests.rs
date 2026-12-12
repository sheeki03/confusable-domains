// SPDX-License-Identifier: AGPL-3.0-only

//! Unit tests for the skeleton functions: one behaviour each, with the
//! expected value worked out by hand from UTS #39 and UAX #9.
//!
//! Characters used throughout:
//!
//! | Character | Name | Bidi_Class |
//! |---|---|---|
//! | U+05D0 to U+05D3 | HEBREW LETTER ALEF, BET, GIMEL, DALET | R |
//! | U+0644, U+0628 | ARABIC LETTER LAM, BEH | AL |
//! | U+05C2 | HEBREW POINT SIN DOT, prototype U+0307 | NSM |
//! | U+0301 | COMBINING ACUTE ACCENT | NSM |
//! | U+064E | ARABIC FATHA, prototype U+0301 | NSM |
//! | U+200C, U+200D | ZERO WIDTH NON-JOINER, JOINER | BN |
//! | U+0001 | START OF HEADING, a control code | BN |

use super::*;

const DIRECTIONS: [Direction; 3] = [
    Direction::LeftToRight,
    Direction::RightToLeft,
    Direction::FirstStrong,
];

fn dataset() -> &'static Dataset {
    Dataset::embedded()
}

/// The internal skeleton with the embedded dataset.
fn internal(input: &str) -> String {
    internal_skeleton(dataset(), input)
}

/// The bidi skeleton with the embedded dataset. The function with the
/// shortcut and the one without it must agree.
fn bidi(direction: Direction, input: &str) -> String {
    let result = bidi_skeleton(dataset(), direction, input);
    assert_eq!(
        result,
        bidi_skeleton_full_path(dataset(), direction, input),
        "{direction:?} {input:?}"
    );
    result
}

/// R, R′ and R″ for `input`.
fn steps(direction: Direction, input: &str) -> [String; 3] {
    let steps = bidi_skeleton_steps(direction, input);
    // The full path is the internal skeleton of R″.
    assert_eq!(
        bidi_skeleton_full_path(dataset(), direction, input),
        internal(&steps.mirrored),
        "{direction:?} {input:?}"
    );
    [steps.reordered, steps.marks_after_bases, steps.mirrored]
}

/// R″ for `input`: the string in display order, before the internal
/// skeleton is taken.
fn displayed(direction: Direction, input: &str) -> String {
    let [_, _, mirrored] = steps(direction, input);
    mirrored
}

// The empty string.

#[test]
fn the_empty_string_has_an_empty_skeleton() {
    assert_eq!(internal(""), "");
    assert_eq!(skeleton(dataset(), ""), "");
    for direction in DIRECTIONS {
        assert_eq!(bidi(direction, ""), "");
        assert_eq!(steps(direction, ""), ["", "", ""]);
    }
}

// The internal skeleton.

#[test]
fn characters_are_replaced_by_their_prototypes() {
    // The example of UTS #39: LATIN SMALL LIGATURE OE.
    assert_eq!(internal("\u{153}"), "oe");
    // The two data lines UTS #39 shows: CYRILLIC SMALL LETTER ES and COPTIC
    // SMALL LETTER SIMA.
    assert_eq!(internal("\u{441}"), "c");
    assert_eq!(internal("\u{2CA5}"), "c");
    // The eight ASCII characters that have a prototype.
    assert_eq!(internal("1"), "l");
    assert_eq!(internal("I"), "l");
    assert_eq!(internal("|"), "l");
    assert_eq!(internal("0"), "O");
    assert_eq!(internal("m"), "rn");
    assert_eq!(internal("\""), "''");
    assert_eq!(internal("`"), "'");
    assert_eq!(internal("%"), "\u{BA}/\u{2080}");
    // Each character on its own, in order.
    assert_eq!(internal("m1m"), "rnlrn");
}

#[test]
fn only_eight_ascii_characters_have_a_prototype() {
    let mapped: String = (0u8..0x80)
        .map(char::from)
        .filter(|&c| dataset().prototype(c).is_some())
        .collect();
    assert_eq!(mapped, "\"%01I`m|");
}

#[test]
fn characters_without_a_prototype_are_kept() {
    for text in [
        "abc xyz-98",
        "\u{5D0}\u{5D1}",
        // Unassigned, private use, a noncharacter, a control code.
        "\u{378}",
        "\u{E000}",
        "\u{FDD0}",
        "\u{1}",
    ] {
        assert_eq!(internal(text), text, "{text:?}");
    }
}

#[test]
fn the_input_is_decomposed_before_the_prototypes_are_applied() {
    // LATIN CAPITAL LETTER I WITH CIRCUMFLEX has no prototype. Decomposed,
    // its I has one.
    assert_eq!(dataset().prototype('\u{CE}'), None);
    assert_eq!(internal("\u{CE}"), "l\u{302}");
    // LATIN SMALL LETTER O WITH DIAERESIS has the prototype ARABIC LETTER
    // TEH MARBUTA in the data, and it is never used: decomposed, the letter
    // is o and a diaeresis, and neither has a prototype.
    assert_eq!(dataset().prototype('\u{F6}'), Some("\u{629}"));
    assert_eq!(internal("\u{F6}"), "o\u{308}");
}

#[test]
fn default_ignorable_characters_are_removed() {
    for ignorable in [
        '\u{AD}',    // SOFT HYPHEN
        '\u{34F}',   // COMBINING GRAPHEME JOINER
        '\u{61C}',   // ARABIC LETTER MARK
        '\u{180E}',  // MONGOLIAN VOWEL SEPARATOR
        '\u{200B}',  // ZERO WIDTH SPACE
        '\u{200C}',  // ZERO WIDTH NON-JOINER
        '\u{200D}',  // ZERO WIDTH JOINER
        '\u{200E}',  // LEFT-TO-RIGHT MARK
        '\u{2060}',  // WORD JOINER
        '\u{FE0F}',  // VARIATION SELECTOR-16
        '\u{FEFF}',  // ZERO WIDTH NO-BREAK SPACE
        '\u{E0001}', // LANGUAGE TAG
    ] {
        assert_eq!(internal(&format!("a{ignorable}b")), "ab", "{ignorable:?}");
        assert_eq!(internal(&ignorable.to_string()), "", "{ignorable:?}");
    }
    // HANGUL FILLER has a prototype, and is removed before it is looked up.
    assert_eq!(dataset().prototype('\u{3164}'), Some("\u{1160}"));
    assert_eq!(internal("\u{3164}"), "");
}

#[test]
fn ignorable_characters_are_removed_after_the_first_normalisation() {
    // HEBREW POINT SIN DOT has combining class 25 and the acute accent 230,
    // so normalisation puts the point first. Its prototype is U+0307.
    assert_eq!(internal("e\u{301}\u{5C2}"), "e\u{307}\u{301}");
    // A joiner between the two marks stops the normalisation from swapping
    // them, and is removed only afterwards. The definition has these steps
    // in this order.
    assert_eq!(internal("e\u{301}\u{200D}\u{5C2}"), "e\u{301}\u{307}");
}

#[test]
fn the_result_is_decomposed_again() {
    // CYRILLIC SMALL LETTER SHORT I WITH TAIL has the prototype U+0439
    // U+0326: a letter that decomposes, and a comma below. Decomposed and
    // put in canonical order, the comma below comes before the breve.
    assert_eq!(dataset().prototype('\u{48B}'), Some("\u{439}\u{326}"));
    assert_eq!(internal("\u{48B}"), "\u{438}\u{326}\u{306}");
}

#[test]
fn the_internal_skeleton_is_not_idempotent() {
    // LATIN CAPITAL LETTER DZ WITH CARON has the prototype D and Z WITH
    // CARON. The caron, once it stands alone, has the prototype breve.
    let once = internal("\u{1C4}");
    assert_eq!(once, "DZ\u{30C}");
    assert_eq!(internal(&once), "DZ\u{306}");
}

#[test]
fn the_internal_skeleton_does_not_reorder() {
    assert_eq!(internal("\u{5D0}\u{5D1}"), "\u{5D0}\u{5D1}");
    assert_eq!(internal("\u{202E}abc"), "abc");
}

// The bidi skeleton: reordering.

#[test]
fn the_plain_skeleton_is_the_left_to_right_bidi_skeleton() {
    for text in [
        "paypal",
        "\u{5D0}\u{5D1}",
        "A1<\u{5E9}\u{5C2}",
        "a\u{202E}bc",
        "\u{661}-\u{662}",
    ] {
        assert_eq!(
            skeleton(dataset(), text),
            bidi(Direction::LeftToRight, text),
            "{text:?}"
        );
    }
    // And it is not the internal skeleton.
    assert_eq!(skeleton(dataset(), "\u{5D0}\u{5D1}"), "\u{5D1}\u{5D0}");
}

#[test]
fn the_plain_skeleton_does_not_take_its_direction_from_the_text() {
    // On the strings of the test above, a left-to-right context and the
    // direction of the first strong character give one result. On these
    // they do not: each begins with a right-to-left letter, so by first
    // strong the paragraph is right to left. The plain skeleton is the
    // left-to-right one, whatever the text begins with.
    for (text, left_to_right, first_strong) in [
        // HEBREW LETTER ALEF, LEFT PARENTHESIS. Left to right, the
        // parenthesis is between a right-to-left letter and the end of a
        // left-to-right paragraph, so it takes the paragraph's direction
        // and stays where it is. In a right-to-left paragraph it is at
        // level 1 with the alef: the two change places and it is mirrored.
        ("\u{5D0}(", "\u{5D0}(", ")\u{5D0}"),
        // The same with a mark that has no mirror image.
        ("\u{5D0}!", "\u{5D0}!", "!\u{5D0}"),
        // ARABIC LETTER LAM, then a. The a is at level 0 in a left-to-right
        // paragraph and at level 2 in a right-to-left one, where the line
        // is reversed around it.
        ("\u{644}a", "\u{644}a", "a\u{644}"),
    ] {
        assert_eq!(skeleton(dataset(), text), left_to_right, "{text:?}");
        assert_eq!(bidi(Direction::LeftToRight, text), left_to_right);
        assert_eq!(bidi(Direction::FirstStrong, text), first_strong);
        assert_eq!(bidi(Direction::RightToLeft, text), first_strong);
        assert_ne!(left_to_right, first_strong);
    }
}

#[test]
fn brackets_use_the_nearest_strong_character_across_isolates() {
    // N0: the nearest strong character is alef, not the initial Latin a.
    for inner in ["x", "\u{2066}x\u{2069}"] {
        let text = format!("a\u{5d0}\u{2066}{inner}\u{2069}(\u{5d1})");
        assert_eq!(bidi(Direction::LeftToRight, &text), "a(\u{5d1})x\u{5d0}");
        assert_eq!(bidi(Direction::FirstStrong, &text), "a(\u{5d1})x\u{5d0}");
        let nested = format!("\u{2066}{text}\u{2069}");
        assert_eq!(bidi(Direction::RightToLeft, &nested), "a(\u{5d1})x\u{5d0}");
    }
}

#[test]
fn bracket_stack_overflow_discards_even_the_earlier_pairs_of_that_sequence() {
    // BD16: at 64 unclosed openings the earlier (b) is no longer paired.
    // Test the displayed text before prototype substitution.
    for (count, tail) in [(63, "a(b)"), (64, "(a(b")] {
        let input = format!("a(b){}", "(".repeat(count));
        let steps = bidi_skeleton_steps(Direction::RightToLeft, &input);
        assert_eq!(steps.mirrored, format!("{}{tail}", ")".repeat(count)));
    }
    // A child's overflow must not discard its parent's (b).
    let nested = format!("a(b)\u{2066}{}\u{2069}", "(".repeat(64));
    let steps = bidi_skeleton_steps(Direction::RightToLeft, &nested);
    assert!(steps.mirrored.ends_with("a(b)"), "{steps:?}");
}

#[test]
fn right_to_left_text_is_put_in_display_order() {
    for direction in DIRECTIONS {
        // Two Hebrew letters are displayed right to left in any context.
        assert_eq!(bidi(direction, "\u{5D0}\u{5D1}"), "\u{5D1}\u{5D0}");
        // Two Latin letters are displayed left to right in any context.
        assert_eq!(bidi(direction, "ab"), "ab");
    }
    // Hebrew between Latin letters: the Hebrew is reversed where it stands,
    // and in a right-to-left context the whole line runs the other way.
    let text = "a\u{5D0}\u{5D1}b";
    assert_eq!(bidi(Direction::LeftToRight, text), "a\u{5D1}\u{5D0}b");
    assert_eq!(bidi(Direction::RightToLeft, text), "b\u{5D1}\u{5D0}a");
    // The first strong character is a, so the paragraph is left to right.
    assert_eq!(bidi(Direction::FirstStrong, text), "a\u{5D1}\u{5D0}b");
}

#[test]
fn the_direction_sets_the_paragraph_level() {
    // An exclamation mark at the end takes the direction of the paragraph.
    assert_eq!(bidi(Direction::LeftToRight, "\u{5D0}!"), "\u{5D0}!");
    assert_eq!(bidi(Direction::RightToLeft, "\u{5D0}!"), "!\u{5D0}");
    assert_eq!(bidi(Direction::FirstStrong, "\u{5D0}!"), "!\u{5D0}");

    assert_eq!(bidi(Direction::LeftToRight, "a!"), "a!");
    assert_eq!(bidi(Direction::RightToLeft, "a!"), "!a");
    assert_eq!(bidi(Direction::FirstStrong, "a!"), "a!");

    // The mark comes first here; the first strong character still decides.
    assert_eq!(bidi(Direction::FirstStrong, "!\u{5D0}"), "\u{5D0}!");
    assert_eq!(bidi(Direction::FirstStrong, "!a"), "!a");

    // With no strong character, first-strong is left to right. Digits are
    // not strong. In a right-to-left paragraph the digits change places and
    // the sign between them is mirrored; DIGIT ONE has the prototype l.
    assert_eq!(bidi(Direction::FirstStrong, "1<2"), "l<2");
    assert_eq!(bidi(Direction::LeftToRight, "1<2"), "l<2");
    assert_eq!(bidi(Direction::RightToLeft, "1<2"), "2>l");
}

// The bidi skeleton: rule L3.

#[test]
fn combining_marks_are_put_after_their_bases() {
    for direction in DIRECTIONS {
        // Alef with a point, then bet. Reversed, the point is before the
        // alef; rule L3 puts it back after.
        assert_eq!(
            steps(direction, "\u{5D0}\u{5C2}\u{5D1}"),
            [
                "\u{5D1}\u{5C2}\u{5D0}",
                "\u{5D1}\u{5D0}\u{5C2}",
                "\u{5D1}\u{5D0}\u{5C2}"
            ]
        );
        // Two marks on one base keep the order they are stored in.
        assert_eq!(
            steps(direction, "\u{5D0}\u{5C2}\u{301}\u{5D1}"),
            [
                "\u{5D1}\u{301}\u{5C2}\u{5D0}",
                "\u{5D1}\u{5D0}\u{5C2}\u{301}",
                "\u{5D1}\u{5D0}\u{5C2}\u{301}"
            ]
        );
        // An enclosing mark (General_Category Me) is a mark too.
        assert_eq!(
            displayed(direction, "\u{5D0}\u{20DD}\u{5D1}"),
            "\u{5D1}\u{5D0}\u{20DD}"
        );
    }
    // The skeleton is taken after that, so the point's prototype follows
    // the alef.
    assert_eq!(
        bidi(Direction::LeftToRight, "\u{5D0}\u{5C2}\u{5D1}"),
        "\u{5D1}\u{5D0}\u{307}"
    );
}

#[test]
fn marks_without_a_base_in_their_run_keep_their_order() {
    // In a right-to-left paragraph the two marks at the start are in the
    // run of the letters. They end up last, in stored order.
    assert_eq!(
        steps(Direction::RightToLeft, "\u{301}\u{5C2}\u{5D0}\u{5D1}"),
        [
            "\u{5D1}\u{5D0}\u{5C2}\u{301}",
            "\u{5D1}\u{5D0}\u{301}\u{5C2}",
            "\u{5D1}\u{5D0}\u{301}\u{5C2}"
        ]
    );
    // In a left-to-right paragraph they take the paragraph's direction and
    // stay in front.
    assert_eq!(
        displayed(Direction::LeftToRight, "\u{301}\u{5C2}\u{5D0}\u{5D1}"),
        "\u{301}\u{5C2}\u{5D1}\u{5D0}"
    );
}

#[test]
fn marks_in_a_left_to_right_run_are_not_moved() {
    for direction in DIRECTIONS {
        assert_eq!(displayed(direction, "a\u{301}b"), "a\u{301}b");
        // A digit after a Hebrew letter is a left-to-right run of its own,
        // and its accent stays behind it.
        assert_eq!(displayed(direction, "\u{5D0}1\u{301}"), "1\u{301}\u{5D0}");
    }
}

#[test]
fn a_character_removed_by_x9_does_not_part_a_mark_from_its_base() {
    for direction in DIRECTIONS {
        // Alef, joiner, point, bet. The base of the point is the alef.
        assert_eq!(
            steps(direction, "\u{5D0}\u{200D}\u{5C2}\u{5D1}"),
            [
                "\u{5D1}\u{5C2}\u{200D}\u{5D0}",
                "\u{5D1}\u{5D0}\u{200D}\u{5C2}",
                "\u{5D1}\u{5D0}\u{200D}\u{5C2}"
            ]
        );
        // Lam, fatha, beh, with a non-joiner after the fatha, before it, or
        // nowhere: one skeleton. The fatha stays with the lam.
        for text in [
            "\u{644}\u{64E}\u{628}",
            "\u{644}\u{64E}\u{200C}\u{628}",
            "\u{644}\u{200C}\u{64E}\u{628}",
        ] {
            assert_eq!(
                bidi(direction, text),
                "\u{628}\u{644}\u{301}",
                "{direction:?} {text:?}"
            );
        }
        // A control code is removed by rule X9 as well, and stays in the
        // skeleton because it is not default ignorable.
        assert_eq!(
            steps(direction, "\u{5D0}\u{1}\u{5C2}\u{5D1}"),
            [
                "\u{5D1}\u{5C2}\u{1}\u{5D0}",
                "\u{5D1}\u{5D0}\u{1}\u{5C2}",
                "\u{5D1}\u{5D0}\u{1}\u{5C2}"
            ]
        );
    }
}

#[test]
fn a_character_that_x9_keeps_is_a_base() {
    // RIGHT-TO-LEFT MARK is invisible, but the algorithm treats it as a
    // letter: the point after it is its mark, not the alef's.
    for direction in DIRECTIONS {
        assert_eq!(
            steps(direction, "\u{5D0}\u{200F}\u{5C2}"),
            [
                "\u{5C2}\u{200F}\u{5D0}",
                "\u{200F}\u{5C2}\u{5D0}",
                "\u{200F}\u{5C2}\u{5D0}"
            ]
        );
    }
}

#[test]
fn a_removed_character_has_the_level_of_the_character_before_it() {
    // In the left-to-right paragraph the control code is at the level of
    // the alef before it, so it is part of the reversed run. With no
    // combining mark present, rule L3 leaves it where rule L2 placed it.
    assert_eq!(
        steps(Direction::LeftToRight, "\u{5D0}\u{1}a"),
        ["\u{1}\u{5D0}a", "\u{1}\u{5D0}a", "\u{1}\u{5D0}a"]
    );
    assert_eq!(
        displayed(Direction::RightToLeft, "\u{5D0}\u{1}a"),
        "a\u{1}\u{5D0}"
    );
    // At the start of a paragraph it has the paragraph level.
    assert_eq!(
        displayed(Direction::LeftToRight, "\u{1}\u{5D0}"),
        "\u{1}\u{5D0}"
    );
    assert_eq!(
        displayed(Direction::RightToLeft, "\u{1}\u{5D0}"),
        "\u{5D0}\u{1}"
    );
}

#[test]
fn rule_l3_does_not_move_non_mark_x9_characters_without_combining_marks() {
    // Non-ignorable BN characters (control codes and noncharacters) have no
    // combining mark attached, so rule L3 must not move them across a base.
    for bn in ['\u{0}', '\u{1}', '\u{FDD0}'] {
        let between = format!("\u{5D0}{bn}\u{5D1}");
        let expected = format!("\u{5D1}{bn}\u{5D0}");
        assert_eq!(
            steps(Direction::LeftToRight, &between),
            [expected.clone(), expected.clone(), expected],
            "{bn:?}"
        );
        // Must not collide with the BN placed at the end (where rule L1
        // resets it to paragraph level 0).
        let trailing = format!("\u{5D0}\u{5D1}{bn}");
        assert_ne!(
            skeleton(dataset(), &between),
            skeleton(dataset(), &trailing),
            "{bn:?}"
        );
    }
}

#[test]
fn rule_l3_leaves_x9_characters_after_a_mark_in_place() {
    // NUL after the mark (between SinDot and Bet) stays between Bet and
    // Alef; only the base and its mark reverse.
    assert_eq!(
        steps(Direction::LeftToRight, "\u{5D0}\u{5C2}\u{0}\u{5D1}"),
        [
            "\u{5D1}\u{0}\u{5C2}\u{5D0}",
            "\u{5D1}\u{0}\u{5D0}\u{5C2}",
            "\u{5D1}\u{0}\u{5D0}\u{5C2}"
        ]
    );
    // NUL between Alef and SinDot: SinDot still looks past it to Alef.
    assert_eq!(
        steps(Direction::LeftToRight, "\u{5D0}\u{0}\u{5C2}\u{5D1}"),
        [
            "\u{5D1}\u{5C2}\u{0}\u{5D0}",
            "\u{5D1}\u{5D0}\u{0}\u{5C2}",
            "\u{5D1}\u{5D0}\u{0}\u{5C2}"
        ]
    );
    // Orphan marks with adjacent NUL in an RTL paragraph: only the marks
    // reverse back into stored order; the NUL stays where L2 placed it.
    assert_eq!(
        steps(Direction::RightToLeft, "\u{0}\u{301}\u{5C2}\u{5D0}"),
        [
            "\u{5D0}\u{5C2}\u{301}\u{0}",
            "\u{5D0}\u{301}\u{5C2}\u{0}",
            "\u{5D0}\u{301}\u{5C2}\u{0}"
        ]
    );
    assert_eq!(
        steps(Direction::RightToLeft, "\u{301}\u{5C2}\u{0}\u{5D0}"),
        [
            "\u{5D0}\u{0}\u{5C2}\u{301}",
            "\u{5D0}\u{0}\u{301}\u{5C2}",
            "\u{5D0}\u{0}\u{301}\u{5C2}"
        ]
    );
}

#[test]
fn white_space_at_the_end_of_a_line_has_the_paragraph_level() {
    // Rule L1. In a right-to-left paragraph the letters are at level 2 and
    // the space after them at level 1, so the space is displayed first.
    assert_eq!(displayed(Direction::LeftToRight, "ab "), "ab ");
    assert_eq!(displayed(Direction::RightToLeft, "ab "), " ab");
    assert_eq!(displayed(Direction::RightToLeft, "ab \t "), " \t ab");
    // White space that is not at the end stays between the letters.
    assert_eq!(displayed(Direction::RightToLeft, "a b"), "a b");
    // A removed character at the end of the line counts as white space
    // there: it has the paragraph level, not the level of the b before it.
    assert_eq!(displayed(Direction::RightToLeft, "ab\u{1}"), "\u{1}ab");
    // After a space at the end it is at the same level as the space. With
    // no combining mark present, rule L3 leaves them in L2 order.
    assert_eq!(
        steps(Direction::RightToLeft, "ab \u{1}"),
        ["\u{1} ab", "\u{1} ab", "\u{1} ab"]
    );
    // The rule holds inside an embedding too. RIGHT-TO-LEFT EMBEDDING, a,
    // a space, POP DIRECTIONAL FORMATTING: in the embedding the space
    // would be at level 1 and displayed before the a, which is at level 2.
    // At the end of the line it has the paragraph level 0 and stays put.
    assert_eq!(bidi(Direction::LeftToRight, "\u{202B}a \u{202C}"), "a ");
    // With a letter after the embedding the space is not at the end.
    assert_eq!(bidi(Direction::LeftToRight, "\u{202B}a \u{202C}b"), " ab");
}

// The bidi skeleton: rule L4.

#[test]
fn mirrored_characters_are_replaced_at_odd_levels() {
    for direction in DIRECTIONS {
        // Alef, then bet in parentheses. The line is reversed, which swaps
        // the parentheses; mirroring makes them face the right way again.
        assert_eq!(
            steps(direction, "\u{5D0}(\u{5D1})"),
            [")\u{5D1}(\u{5D0}", ")\u{5D1}(\u{5D0}", "(\u{5D1})\u{5D0}"]
        );
    }
}

#[test]
fn mirrored_characters_are_replaced_at_every_odd_level() {
    // Rule L4 is about odd levels, not about level 1. Each RIGHT-TO-LEFT
    // EMBEDDING or RIGHT-TO-LEFT ISOLATE inside right-to-left text raises
    // the level by two, to 3, 5 and so on.
    //
    // RLE, alef, RLE, LEFT PARENTHESIS, bet. The alef is at level 1, the
    // parenthesis and the bet at level 3. Rule L2 reverses the level-3 run
    // at levels 3, 2 and 1, and the alef with it at level 1: bet,
    // parenthesis, alef. The parenthesis is mirrored. The embedding
    // characters are default ignorable, so the skeleton does not have them.
    for direction in DIRECTIONS {
        assert_eq!(
            bidi(direction, "\u{202B}\u{5D0}\u{202B}(\u{5D1}"),
            "\u{5D1})\u{5D0}",
            "{direction:?}"
        );
        // Three embeddings: LESS-THAN SIGN and bet are at level 5.
        assert_eq!(
            bidi(direction, "\u{202B}\u{5D0}\u{202B}\u{202B}<\u{5D1}"),
            "\u{5D1}>\u{5D0}",
            "{direction:?}"
        );
    }

    // The same with isolates, which rule X9 does not remove, so every
    // character has a place. In a right-to-left paragraph: alef, RLI, LEFT
    // PARENTHESIS, bet, PDI. The parenthesis and the bet are at level 3.
    assert_eq!(
        steps(Direction::RightToLeft, "\u{5D0}\u{2067}(\u{5D1}\u{2069}"),
        [
            "\u{2069}\u{5D1}(\u{2067}\u{5D0}",
            "\u{2069}\u{5D1}(\u{2067}\u{5D0}",
            "\u{2069}\u{5D1})\u{2067}\u{5D0}"
        ]
    );
    assert_eq!(
        bidi(Direction::RightToLeft, "\u{5D0}\u{2067}(\u{5D1}\u{2069}"),
        "\u{5D1})\u{5D0}"
    );
    // In a left-to-right paragraph the isolate is at level 1: the alef is a
    // run of its own, then the isolate reversed, its parenthesis mirrored.
    assert_eq!(
        displayed(Direction::LeftToRight, "\u{5D0}\u{2067}(\u{5D1}\u{2069}"),
        "\u{5D0}\u{2067}\u{5D1})\u{2069}"
    );
    // Two isolates, one inside the other, in a right-to-left paragraph:
    // alef at level 1, bet at level 3, LEFT SQUARE BRACKET and gimel at
    // level 5.
    assert_eq!(
        steps(
            Direction::RightToLeft,
            "\u{5D0}\u{2067}\u{5D1}\u{2067}[\u{5D2}"
        ),
        [
            "\u{5D2}[\u{2067}\u{5D1}\u{2067}\u{5D0}",
            "\u{5D2}[\u{2067}\u{5D1}\u{2067}\u{5D0}",
            "\u{5D2}]\u{2067}\u{5D1}\u{2067}\u{5D0}"
        ]
    );
}

#[test]
fn nothing_is_mirrored_at_an_even_level() {
    for direction in DIRECTIONS {
        assert_eq!(displayed(direction, "a(b)"), "a(b)");
        assert_eq!(displayed(direction, "a<b"), "a<b");
    }
    // Level 2 inside right-to-left text is even too. In a right-to-left
    // paragraph the Latin letters and the parenthesis between them are at
    // level 2.
    assert_eq!(bidi(Direction::RightToLeft, "\u{5D0}a(b"), "a(b\u{5D0}");
    // RLE, alef, LEFT-TO-RIGHT EMBEDDING, LEFT PARENTHESIS, a: the
    // parenthesis and the a are at level 2, inside level 1.
    for direction in DIRECTIONS {
        assert_eq!(
            bidi(direction, "\u{202B}\u{5D0}\u{202A}(a"),
            "(a\u{5D0}",
            "{direction:?}"
        );
    }
}

#[test]
fn a_mirrored_character_without_a_glyph_is_kept() {
    // Alef, U+2140 DOUBLE-STRUCK N-ARY SUMMATION, U+226E NOT LESS-THAN and
    // LESS-THAN SIGN, in a right-to-left paragraph. The last two have a
    // mirroring glyph, U+226F and GREATER-THAN SIGN. U+2140 is mirrored in
    // display but has no glyph to be replaced by.
    assert_eq!(
        steps(Direction::RightToLeft, "\u{5D0}\u{2140}\u{226E}<"),
        [
            "<\u{226E}\u{2140}\u{5D0}",
            "<\u{226E}\u{2140}\u{5D0}",
            ">\u{226F}\u{2140}\u{5D0}"
        ]
    );
}

#[test]
fn mirroring_comes_before_the_internal_skeleton() {
    // As above. U+226F decomposes to > and U+0338, and U+2140 has the
    // prototype U+01A9.
    assert_eq!(
        bidi(Direction::RightToLeft, "\u{5D0}\u{2140}\u{226E}<"),
        ">>\u{338}\u{1A9}\u{5D0}"
    );
    // U+2329 LEFT-POINTING ANGLE BRACKET has the prototype U+276C. At an
    // odd level it becomes U+232A first, whose prototype is U+276D.
    assert_eq!(
        bidi(Direction::LeftToRight, "\u{5D0}\u{2329}"),
        "\u{5D0}\u{276C}"
    );
    assert_eq!(
        bidi(Direction::RightToLeft, "\u{5D0}\u{2329}"),
        "\u{276D}\u{5D0}"
    );
}

// The bidi skeleton: paragraphs.

#[test]
fn a_string_is_split_after_each_paragraph_separator() {
    fn split(input: &str) -> Vec<&str> {
        Properties::new().paragraphs(input).collect()
    }
    assert_eq!(split(""), Vec::<&str>::new());
    assert_eq!(split("a"), ["a"]);
    assert_eq!(split("a\n"), ["a\n"]);
    assert_eq!(split("\n"), ["\n"]);
    assert_eq!(split("a\n\nb"), ["a\n", "\n", "b"]);
    assert_eq!(split("a\r\nb"), ["a\r", "\n", "b"]);
    // LINE SEPARATOR, VERTICAL TAB and FORM FEED do not end a paragraph.
    assert_eq!(split("a\u{2028}b\u{B}c\u{C}d"), ["a\u{2028}b\u{B}c\u{C}d"]);
}

#[test]
fn seven_characters_end_a_paragraph() {
    let bidi_class = CodePointMapData::<BidiClass>::new();
    let separators: Vec<char> = ('\0'..=char::MAX)
        .filter(|&c| bidi_class.get(c) == BidiClass::ParagraphSeparator)
        .collect();
    assert_eq!(
        separators,
        ['\n', '\r', '\u{1C}', '\u{1D}', '\u{1E}', '\u{85}', '\u{2029}']
    );
    for separator in separators {
        // In a right-to-left paragraph the separator is at the paragraph
        // level and is displayed first; the next paragraph starts afresh.
        assert_eq!(
            displayed(Direction::RightToLeft, &format!("a{separator}b")),
            format!("{separator}ab"),
            "{separator:?}"
        );
    }
}

#[test]
fn paragraphs_are_reordered_one_by_one() {
    // Two paragraphs of Hebrew: each is reversed, and they keep their order.
    let text = "\u{5D0}\u{5D1}\n\u{5D2}\u{5D3}";
    assert_eq!(
        bidi(Direction::LeftToRight, text),
        "\u{5D1}\u{5D0}\n\u{5D3}\u{5D2}"
    );
    assert_eq!(
        bidi(Direction::RightToLeft, text),
        "\n\u{5D1}\u{5D0}\u{5D3}\u{5D2}"
    );

    assert_eq!(bidi(Direction::LeftToRight, "ab\ncd"), "ab\ncd");
    assert_eq!(bidi(Direction::RightToLeft, "ab\ncd"), "\nabcd");
    // CARRIAGE RETURN and LINE FEED are a paragraph each.
    assert_eq!(bidi(Direction::RightToLeft, "ab\r\ncd"), "\rab\ncd");

    for direction in DIRECTIONS {
        assert_eq!(bidi(direction, "\n"), "\n");
        assert_eq!(bidi(direction, "\n\n\n"), "\n\n\n");
        assert_eq!(bidi(direction, "\r\n"), "\r\n");
    }
}

#[test]
fn with_first_strong_each_paragraph_has_its_own_direction() {
    // The first paragraph starts with alef and is right to left; the second
    // starts with a and is left to right.
    assert_eq!(bidi(Direction::FirstStrong, "\u{5D0}!\na!"), "\n!\u{5D0}a!");
    assert_eq!(bidi(Direction::LeftToRight, "\u{5D0}!\na!"), "\u{5D0}!\na!");
    assert_eq!(bidi(Direction::RightToLeft, "\u{5D0}!\na!"), "\n!\u{5D0}!a");
}

#[test]
fn an_override_ends_with_its_paragraph() {
    // RIGHT-TO-LEFT OVERRIDE reverses ab, and has no effect on cd.
    assert_eq!(
        steps(Direction::LeftToRight, "\u{202E}ab\ncd"),
        ["\u{202E}ba\ncd", "\u{202E}ba\ncd", "\u{202E}ba\ncd"]
    );
    assert_eq!(bidi(Direction::LeftToRight, "\u{202E}ab\ncd"), "ba\ncd");
}

// The dataset argument.

/// A dataset that is not the embedded one. Its prototypes chain, a to b and
/// b to c, it gives HEBREW LETTER ALEF the prototype xy, and it has none of
/// the embedded dataset's mappings.
fn chained_dataset() -> Dataset {
    Dataset::from_unverified(
        b"confusable-domains-data\n\
          format-version 1\n\
          dataset-version 1\n\
          unicode-version 17.0.0\n\
          [confusables]\n\
          0061;0062\n\
          0062;0063\n\
          05D0;0078 0079\n\
          [idna2008]\n\
          0000..10FFFF;DISALLOWED\n",
    )
    .expect("the dataset parses")
}

#[test]
fn the_prototypes_come_from_the_dataset_passed_in() {
    let chained = chained_dataset();
    // What this dataset maps, the embedded one does not.
    assert_eq!(internal_skeleton(&chained, "a"), "b");
    assert_eq!(internal("a"), "a");
    assert_eq!(internal_skeleton(&chained, "\u{5D0}"), "xy");
    assert_eq!(internal("\u{5D0}"), "\u{5D0}");
    // What the embedded dataset maps, this one does not.
    assert_eq!(internal("m1\u{153}"), "rnloe");
    assert_eq!(internal_skeleton(&chained, "m1\u{153}"), "m1\u{153}");

    // The same through the bidi skeleton, with its shortcut and without,
    // and through the plain skeleton.
    for direction in DIRECTIONS {
        assert_eq!(bidi_skeleton(&chained, direction, "za"), "zb");
        assert_eq!(bidi_skeleton_full_path(&chained, direction, "za"), "zb");
        // Alef, bet: reordered, then the alef's prototype.
        assert_eq!(
            bidi_skeleton(&chained, direction, "\u{5D0}\u{5D1}"),
            "\u{5D1}xy"
        );
        assert_eq!(
            bidi_skeleton_full_path(&chained, direction, "\u{5D0}\u{5D1}"),
            "\u{5D1}xy"
        );
        assert_eq!(bidi(direction, "\u{5D0}\u{5D1}"), "\u{5D1}\u{5D0}");
    }
    assert_eq!(skeleton(&chained, "za"), "zb");
    assert_eq!(skeleton(&chained, "\u{5D0}\u{5D1}"), "\u{5D1}xy");
    assert_eq!(skeleton(dataset(), "za"), "za");
}

#[test]
fn a_prototype_is_applied_once() {
    // UTS #39 replaces each character by its prototype and does not look
    // the characters of that prototype up again. No prototype of the
    // embedded dataset holds a character that has a prototype itself, so
    // only another dataset can show it: here a has the prototype b, and b
    // has the prototype c.
    let chained = chained_dataset();
    assert_eq!(chained.prototype('a'), Some("b"));
    assert_eq!(chained.prototype('b'), Some("c"));
    assert_eq!(internal_skeleton(&chained, "a"), "b");
    assert_eq!(internal_skeleton(&chained, "b"), "c");
    assert_eq!(internal_skeleton(&chained, "ab"), "bc");
    for direction in DIRECTIONS {
        assert_eq!(bidi_skeleton(&chained, direction, "ab"), "bc");
        assert_eq!(bidi_skeleton_full_path(&chained, direction, "ab"), "bc");
    }
    assert_eq!(skeleton(&chained, "ab"), "bc");
    // Taking the skeleton again is what applies it again.
    assert_eq!(skeleton(&chained, &skeleton(&chained, "ab")), "cc");
}

#[test]
fn no_embedded_prototype_holds_a_character_that_has_a_prototype() {
    // What the test above says of the embedded dataset, over every scalar
    // value: the characters of a prototype, as the dataset has them, have
    // no prototype. Some do after they are decomposed, which is why the
    // internal skeleton is not idempotent; that is another matter.
    let mut prototypes = 0;
    for character in '\0'..=char::MAX {
        let Some(prototype) = dataset().prototype(character) else {
            continue;
        };
        prototypes += 1;
        for part in prototype.chars() {
            assert_eq!(
                dataset().prototype(part),
                None,
                "{part:?} in the prototype of {character:?}"
            );
        }
    }
    assert_eq!(prototypes, 6565);
}

// What the documentation says about the data.

#[test]
fn every_directional_control_is_default_ignorable() {
    let bidi_class = CodePointMapData::<BidiClass>::new();
    let default_ignorable = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    let mut controls = 0;
    for character in '\0'..=char::MAX {
        let is_control = matches!(
            bidi_class.get(character),
            BidiClass::LeftToRightEmbedding
                | BidiClass::RightToLeftEmbedding
                | BidiClass::LeftToRightOverride
                | BidiClass::RightToLeftOverride
                | BidiClass::PopDirectionalFormat
                | BidiClass::LeftToRightIsolate
                | BidiClass::RightToLeftIsolate
                | BidiClass::FirstStrongIsolate
                | BidiClass::PopDirectionalIsolate
        );
        if is_control {
            controls += 1;
            assert!(default_ignorable.contains(character), "{character:?}");
        }
    }
    // U+202A to U+202E and U+2066 to U+2069.
    assert_eq!(controls, 9);
    // The three directional marks are default ignorable too.
    for mark in ['\u{200E}', '\u{200F}', '\u{61C}'] {
        assert!(default_ignorable.contains(mark), "{mark:?}");
    }
}

#[test]
fn the_boundary_neutrals_that_stay_are_control_codes_and_noncharacters() {
    use icu_properties::props::NoncharacterCodePoint;

    let properties = Properties::new();
    let default_ignorable = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    let noncharacter = CodePointSetData::new::<NoncharacterCodePoint>();
    let mut control_codes = 0;
    let mut noncharacters = 0;
    for character in '\0'..=char::MAX {
        if properties.bidi_class.get(character) != BidiClass::BoundaryNeutral
            || default_ignorable.contains(character)
        {
            continue;
        }
        if properties.general_category.get(character) == GeneralCategory::Control {
            control_codes += 1;
        } else {
            assert!(noncharacter.contains(character), "{character:?}");
            noncharacters += 1;
        }
    }
    assert_eq!(control_codes, 55);
    assert_eq!(noncharacters, 66);
}

#[test]
fn a_character_decomposes_into_at_most_four() {
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let longest = ('\0'..=char::MAX)
        .map(|character| {
            nfd.normalize(character.encode_utf8(&mut [0; 4]))
                .chars()
                .count()
        })
        .max();
    assert_eq!(longest, Some(4));
}

#[test]
fn some_characters_have_a_full_stop_as_their_prototype() {
    // ARABIC-INDIC DIGIT ZERO and ONE DOT LEADER, for two.
    assert_eq!(dataset().prototype('\u{660}'), Some("."));
    assert_eq!(dataset().prototype('\u{2024}'), Some("."));
    assert_eq!(internal("a\u{2024}b"), "a.b");
}
