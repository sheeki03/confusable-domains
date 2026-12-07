// SPDX-License-Identifier: AGPL-3.0-only

//! Property tests for the skeleton functions, over generated strings.
//!
//! The strings come from a fixed generator with fixed seeds, so every run,
//! on every platform, tests the same strings. Nothing here reads a file or
//! uses a crate the library does not already depend on.
//!
//! The properties:
//!
//! 1. **The shortcut is safe.** For a string with no character of
//!    Bidi_Class R, AL, AN, RLE, RLO or RLI, in a left-to-right context,
//!    the display order is the stored order, and so the bidi skeleton
//!    computed in full equals the internal skeleton. This is checked on
//!    generated strings and on every string of up to four characters over
//!    an alphabet that has all 17 other classes.
//! 2. **The shortcut is not taken too often.** The three strings that have
//!    no R or AL character and are still reordered take the full path, and
//!    each of the six classes has a string that shows why it is on the
//!    list.
//! 3. **The reordering is sound for any string**, in all three directions:
//!    the function with the shortcut equals the one without; the display
//!    order is a rearrangement of the input; rule L3 only rearranges and
//!    rule L4 only replaces a character by its mirroring glyph; paragraphs
//!    do not affect one another; the order is the one the level runs of
//!    `unicode-bidi` give for each paragraph; and the characters that rule
//!    X9 keeps come out exactly as if the ones it removes had been taken
//!    out of the text beforehand.

use std::collections::BTreeSet;

use unicode_bidi::BidiInfo;

use super::*;

const DIRECTIONS: [Direction; 3] = [
    Direction::LeftToRight,
    Direction::RightToLeft,
    Direction::FirstStrong,
];

/// The six classes that rule the shortcut out.
const REORDERING_CLASSES: [BidiClass; 6] = [
    BidiClass::RightToLeft,
    BidiClass::ArabicLetter,
    BidiClass::ArabicNumber,
    BidiClass::RightToLeftEmbedding,
    BidiClass::RightToLeftOverride,
    BidiClass::RightToLeftIsolate,
];

/// Characters of the 17 Bidi classes the shortcut allows. Among them are
/// characters with a prototype, characters that decompose, default
/// ignorable characters, brackets and other mirrored characters, combining
/// marks of all three kinds, and characters outside the Basic Multilingual
/// Plane.
const WITHOUT_REORDERING: &[char] = &[
    // L: letters, a spacing mark, LEFT-TO-RIGHT MARK, HANGUL FILLER.
    'a',
    'b',
    'm',
    'I',
    '\u{E9}',
    '\u{153}',
    '\u{430}',
    '\u{903}',
    '\u{200E}',
    '\u{3164}',
    // EN: European digits, one of them from the supplementary planes.
    '0',
    '1',
    '2',
    '\u{6F1}',
    '\u{1D7CF}',
    // ES
    '-',
    '+',
    // ET
    '#',
    '$',
    '%',
    '\u{20AC}',
    // CS
    ',',
    '.',
    '/',
    ':',
    // NSM: nonspacing and enclosing marks, two of them default ignorable.
    '\u{301}',
    '\u{5C2}',
    '\u{20DD}',
    '\u{34F}',
    '\u{FE0F}',
    // BN: control codes, a noncharacter, and default ignorable characters.
    '\u{1}',
    '\u{7F}',
    '\u{AD}',
    '\u{200C}',
    '\u{200D}',
    '\u{FDD0}',
    '\u{E0001}',
    // B
    '\n',
    '\r',
    '\u{1C}',
    '\u{85}',
    '\u{2029}',
    // S
    '\t',
    '\u{1F}',
    // WS
    ' ',
    '\u{2028}',
    '\u{3000}',
    // ON: punctuation, bracket pairs, mirrored characters.
    '!',
    '"',
    '(',
    ')',
    '[',
    ']',
    '<',
    '>',
    '\u{AB}',
    '\u{BB}',
    '\u{2140}',
    '\u{226E}',
    '\u{2329}',
    '\u{232A}',
    // LRE, LRO, PDF
    '\u{202A}',
    '\u{202D}',
    '\u{202C}',
    // LRI, FSI, PDI
    '\u{2066}',
    '\u{2068}',
    '\u{2069}',
];

/// Characters of the six classes that rule the shortcut out.
const WITH_REORDERING: &[char] = &[
    // R: Hebrew letters, one that decomposes, RIGHT-TO-LEFT MARK, and a
    // Phoenician letter from the supplementary planes.
    '\u{5D0}',
    '\u{5D1}',
    '\u{5E9}',
    '\u{FB1D}',
    '\u{200F}',
    '\u{10900}',
    // AL: Arabic letters, one that decomposes, ARABIC LETTER MARK.
    '\u{627}',
    '\u{628}',
    '\u{644}',
    '\u{6C0}',
    '\u{61C}',
    // AN: Arabic-Indic digits, ARABIC NUMBER SIGN, a Hanifi Rohingya digit.
    '\u{600}',
    '\u{661}',
    '\u{662}',
    '\u{10D30}',
    // RLE, RLO, RLI
    '\u{202B}',
    '\u{202E}',
    '\u{2067}',
];

/// One character of each of the 17 classes the shortcut allows, and a pair
/// of brackets, for the exhaustive test.
const ONE_OF_EACH: &[char] = &[
    'a',        // L
    '1',        // EN
    '-',        // ES
    '%',        // ET
    ',',        // CS
    '\u{301}',  // NSM
    '\u{AD}',   // BN
    '\n',       // B
    '\t',       // S
    ' ',        // WS
    '!',        // ON
    '(',        // ON, an opening bracket
    ')',        // ON, a closing bracket
    '\u{202A}', // LRE
    '\u{202D}', // LRO
    '\u{202C}', // PDF
    '\u{2066}', // LRI
    '\u{2068}', // FSI
    '\u{2069}', // PDI
];

fn dataset() -> &'static Dataset {
    Dataset::embedded()
}

fn classes_of(characters: &[char]) -> BTreeSet<BidiClass> {
    let bidi_class = CodePointMapData::<BidiClass>::new();
    characters.iter().map(|&c| bidi_class.get(c)).collect()
}

fn has_class(text: &str, class: BidiClass) -> bool {
    let bidi_class = CodePointMapData::<BidiClass>::new();
    text.chars().any(|c| bidi_class.get(c) == class)
}

fn sorted(text: &str) -> Vec<char> {
    let mut characters: Vec<char> = text.chars().collect();
    characters.sort_unstable();
    characters
}

/// A deterministic source of numbers: the SplitMix64 generator. It is here
/// so that the tests need no crate for random numbers and give the same
/// strings everywhere.
struct Generator {
    state: u64,
}

impl Generator {
    fn new(seed: u64) -> Generator {
        Generator { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A number below `bound`, which must not be zero.
    fn below(&mut self, bound: usize) -> usize {
        usize::try_from(self.next() % bound as u64).expect("below a usize")
    }

    /// A string of 0 to `longest` characters, each drawn from `alphabet`.
    fn string(&mut self, alphabet: &[char], longest: usize) -> String {
        let length = self.below(longest + 1);
        (0..length)
            .map(|_| alphabet[self.below(alphabet.len())])
            .collect()
    }
}

/// Asserts the heart of the first property for one string: in a
/// left-to-right context the shortcut applies, and the full reordering
/// leaves the string as it is stored.
fn assert_order_is_kept(text: &str) {
    assert!(
        reordering_changes_nothing(Direction::LeftToRight, text),
        "{text:?}"
    );
    let steps = bidi_skeleton_steps(Direction::LeftToRight, text);
    assert_eq!(steps.reordered, text, "rule L2 moved something");
    assert_eq!(steps.marks_after_bases, text, "rule L3 moved something");
    assert_eq!(steps.mirrored, text, "rule L4 replaced something");
}

/// Asserts the first property for one string: the order is kept, and the
/// function with the shortcut and the one without both give the internal
/// skeleton.
fn assert_shortcut_is_safe(text: &str) {
    assert_order_is_kept(text);
    let internal = internal_skeleton(dataset(), text);
    assert_eq!(
        bidi_skeleton_full_path(dataset(), Direction::LeftToRight, text),
        internal,
        "{text:?}"
    );
    assert_eq!(
        bidi_skeleton(dataset(), Direction::LeftToRight, text),
        internal,
        "{text:?}"
    );
    assert_eq!(skeleton(dataset(), text), internal, "{text:?}");
}

// The alphabets are what the tests take them to be.

#[test]
fn the_alphabets_cover_the_bidi_classes() {
    let bidi_class = CodePointMapData::<BidiClass>::new();
    let all: BTreeSet<BidiClass> = ('\0'..=char::MAX).map(|c| bidi_class.get(c)).collect();
    assert_eq!(all.len(), 23, "Bidi classes in Unicode");

    let reordering: BTreeSet<BidiClass> = REORDERING_CLASSES.into_iter().collect();
    assert_eq!(reordering.len(), 6);
    assert_eq!(classes_of(WITH_REORDERING), reordering);

    let without = classes_of(WITHOUT_REORDERING);
    assert!(without.is_disjoint(&reordering));
    assert_eq!(without.len(), 17);
    assert_eq!(classes_of(ONE_OF_EACH), without);
    // Between them the two alphabets have every class.
    assert_eq!(without.union(&reordering).count(), all.len());
}

// 1. The shortcut is safe.

#[test]
fn without_the_six_classes_the_full_path_equals_the_shortcut() {
    let mut generator = Generator::new(0x0001);
    for _ in 0..10_000 {
        assert_shortcut_is_safe(&generator.string(WITHOUT_REORDERING, 24));
    }
    // Longer strings, which nest embeddings and isolates more deeply.
    for _ in 0..200 {
        assert_shortcut_is_safe(&generator.string(WITHOUT_REORDERING, 400));
    }
}

#[test]
fn every_short_string_without_the_six_classes_keeps_its_order() {
    let mut strings = 0;
    let mut indices: Vec<usize> = Vec::new();
    loop {
        let text: String = indices.iter().map(|&index| ONE_OF_EACH[index]).collect();
        // The skeletons as well for the 7,240 strings of up to three
        // characters; for the rest, that the order is kept, which is what
        // the skeletons being equal rests on.
        if indices.len() <= 3 {
            assert_shortcut_is_safe(&text);
        } else {
            assert_order_is_kept(&text);
        }
        strings += 1;

        // The next string: count up in base 19, and grow by one character
        // when every position has wrapped round.
        let mut position = indices.len();
        loop {
            if position == 0 {
                indices.push(0);
                break;
            }
            position -= 1;
            indices[position] += 1;
            if indices[position] < ONE_OF_EACH.len() {
                break;
            }
            indices[position] = 0;
        }
        if indices.len() > 4 {
            break;
        }
    }
    // 1 + 19 + 19 * 19 + 19 * 19 * 19 + 19 * 19 * 19 * 19.
    assert_eq!(strings, 137_561);
}

#[test]
fn deep_nesting_without_the_six_classes_keeps_its_order() {
    // More levels than the 125 the algorithm allows, so that the overflow
    // rules run as well.
    for opening in ['\u{202A}', '\u{202D}', '\u{2066}', '\u{2068}', '('] {
        for closing in ['\u{202C}', '\u{2069}', ')'] {
            let text = format!(
                "{}a1-2,3 %!{}b",
                opening.to_string().repeat(200),
                closing.to_string().repeat(200)
            );
            assert_shortcut_is_safe(&text);
        }
    }
}

// 2. The shortcut is not taken too often.

#[test]
fn the_counter_examples_take_the_full_path() {
    // Each has no character of class R or AL, which is the condition
    // UTS #39 gives for skipping the reordering, and each is displayed in
    // another order than it is stored in.
    for (text, displayed, expected, internal) in [
        // ARABIC-INDIC DIGIT ONE, HYPHEN-MINUS, ARABIC-INDIC DIGIT TWO. The
        // digit one has the prototype l.
        (
            "\u{661}-\u{662}",
            "\u{662}-\u{661}",
            "\u{662}-l",
            "l-\u{662}",
        ),
        // RIGHT-TO-LEFT OVERRIDE before bc.
        ("a\u{202E}bc", "a\u{202E}cb", "acb", "abc"),
        // RIGHT-TO-LEFT ISOLATE around a parenthesis and a letter. The
        // parenthesis is mirrored.
        ("\u{2067}(a\u{2069}", "\u{2067}a)\u{2069}", "a)", "(a"),
    ] {
        assert!(!has_class(text, BidiClass::RightToLeft), "{text:?}");
        assert!(!has_class(text, BidiClass::ArabicLetter), "{text:?}");

        assert!(
            !reordering_changes_nothing(Direction::LeftToRight, text),
            "{text:?} would take the shortcut"
        );
        let steps = bidi_skeleton_steps(Direction::LeftToRight, text);
        assert_eq!(steps.mirrored, displayed, "{text:?}");
        assert_eq!(
            bidi_skeleton(dataset(), Direction::LeftToRight, text),
            expected,
            "{text:?}"
        );
        assert_eq!(skeleton(dataset(), text), expected, "{text:?}");
        assert_eq!(
            bidi_skeleton_full_path(dataset(), Direction::LeftToRight, text),
            expected,
            "{text:?}"
        );
        // The shortcut would have given another answer.
        assert_eq!(internal_skeleton(dataset(), text), internal, "{text:?}");
        assert_ne!(expected, internal);
    }
}

#[test]
fn each_of_the_six_classes_can_change_the_result() {
    // For each class, a string that has that class and none of the other
    // five, and whose bidi skeleton is not its internal skeleton. Leaving
    // the class off the list would give the wrong answer for the string.
    for (class, text, expected) in [
        (BidiClass::RightToLeft, "\u{5D0}\u{5D1}", "\u{5D1}\u{5D0}"),
        (BidiClass::ArabicLetter, "\u{644}\u{628}", "\u{628}\u{644}"),
        (BidiClass::ArabicNumber, "\u{661}-\u{662}", "\u{662}-l"),
        // In a right-to-left embedding the mark at the end comes first.
        (BidiClass::RightToLeftEmbedding, "\u{202B}a!", "!a"),
        (BidiClass::RightToLeftOverride, "a\u{202E}bc", "acb"),
        (BidiClass::RightToLeftIsolate, "\u{2067}(a\u{2069}", "a)"),
    ] {
        for other in REORDERING_CLASSES {
            assert_eq!(has_class(text, other), other == class, "{text:?}");
        }
        assert!(!reordering_changes_nothing(Direction::LeftToRight, text));
        assert_eq!(
            bidi_skeleton(dataset(), Direction::LeftToRight, text),
            expected,
            "{text:?}"
        );
        assert_ne!(internal_skeleton(dataset(), text), expected, "{text:?}");
    }
}

#[test]
fn the_shortcut_is_for_the_left_to_right_direction_only() {
    for text in ["", "a", "abc", "a(b)", "1-2"] {
        assert!(reordering_changes_nothing(Direction::LeftToRight, text));
        assert!(!reordering_changes_nothing(Direction::RightToLeft, text));
        assert!(!reordering_changes_nothing(Direction::FirstStrong, text));
    }
    // In a right-to-left context even plain ASCII is reordered.
    assert_eq!(
        bidi_skeleton(dataset(), Direction::RightToLeft, "a(b)!"),
        "!a(b)"
    );
}

#[test]
fn one_character_of_the_six_classes_rules_the_shortcut_out() {
    let mut generator = Generator::new(0x0002);
    for _ in 0..2_000 {
        let text = generator.string(WITHOUT_REORDERING, 12);
        assert!(reordering_changes_nothing(Direction::LeftToRight, &text));
        // The same string with one such character put in somewhere.
        let extra = WITH_REORDERING[generator.below(WITH_REORDERING.len())];
        let mut characters: Vec<char> = text.chars().collect();
        characters.insert(generator.below(characters.len() + 1), extra);
        let text: String = characters.into_iter().collect();
        assert!(
            !reordering_changes_nothing(Direction::LeftToRight, &text),
            "{text:?}"
        );
    }
}

// 3. The reordering is sound for any string.

/// The checks of the third property on one string and one direction.
fn assert_reordering_is_sound(properties: &Properties, direction: Direction, text: &str) {
    let context = format!("{direction:?} {text:?}");
    let steps = bidi_skeleton_steps(direction, text);

    // The function with the shortcut, the one without, and the steps agree.
    let full = bidi_skeleton_full_path(dataset(), direction, text);
    assert_eq!(bidi_skeleton(dataset(), direction, text), full, "{context}");
    assert_eq!(
        internal_skeleton(dataset(), &steps.mirrored),
        full,
        "{context}"
    );

    // Rule L2 and rule L3 rearrange; they add and drop nothing.
    assert_eq!(sorted(&steps.reordered), sorted(text), "{context}");
    assert_eq!(
        sorted(&steps.marks_after_bases),
        sorted(&steps.reordered),
        "{context}"
    );
    // Rule L4 changes a character into its mirroring glyph or leaves it.
    assert_eq!(
        steps.mirrored.chars().count(),
        steps.marks_after_bases.chars().count(),
        "{context}"
    );
    for (before, after) in steps.marks_after_bases.chars().zip(steps.mirrored.chars()) {
        if before != after {
            assert_eq!(
                properties.mirroring_glyph.get(before).mirroring_glyph,
                Some(after),
                "{context}"
            );
        }
    }

    // unicode-bidi, given the whole string, finds the same paragraphs and
    // gives each the same display order. The order is read from its level
    // runs. Its `reorder_line` is not used for this: that function returns
    // a line as it is stored when no level is odd before rule L1, and rule
    // L1 can still put white space at the end of a right-to-left paragraph
    // on an odd level.
    let info =
        BidiInfo::new_with_data_source(&properties.bidi_class, text, direction.paragraph_level());
    let mut reordered_by_unicode_bidi = String::new();
    let mut paragraph_by_paragraph = BidiSkeletonSteps {
        reordered: String::new(),
        marks_after_bases: String::new(),
        mirrored: String::new(),
    };
    let mut kept_only = String::new();
    for paragraph in &info.paragraphs {
        let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
        for run in runs {
            let level = levels[run.start];
            let run = &text[run];
            if level.is_rtl() {
                reordered_by_unicode_bidi.extend(run.chars().rev());
            } else {
                reordered_by_unicode_bidi.push_str(run);
            }
        }
        // Each paragraph on its own, as a string of its own.
        let alone = &text[paragraph.range.clone()];
        let steps_alone = bidi_skeleton_steps(direction, alone);
        paragraph_by_paragraph
            .reordered
            .push_str(&steps_alone.reordered);
        paragraph_by_paragraph
            .marks_after_bases
            .push_str(&steps_alone.marks_after_bases);
        paragraph_by_paragraph
            .mirrored
            .push_str(&steps_alone.mirrored);
        kept_only.push_str(&displayed_without_removed_characters(
            properties, direction, alone,
        ));
    }
    assert_eq!(steps.reordered, reordered_by_unicode_bidi, "{context}");
    assert_eq!(steps, paragraph_by_paragraph, "{context}");

    // Rule X9: the characters it keeps are where they would be if the ones
    // it removes had never been in the text.
    let kept: String = steps
        .mirrored
        .chars()
        .filter(|&c| !properties.is_removed_by_x9(c))
        .collect();
    assert_eq!(kept, kept_only, "{context}");
}

/// R″ of one paragraph, computed the way rule X9 is worded: the levels are
/// resolved for the whole paragraph, then the characters the rule removes
/// are taken out, and only then is the line reordered, its marks moved and
/// its characters mirrored. With no removed character left, the base of a
/// mark is simply the nearest character before it that is not a mark.
fn displayed_without_removed_characters(
    properties: &Properties,
    direction: Direction,
    paragraph: &str,
) -> String {
    let info = ParagraphBidiInfo::new_with_data_source(
        &properties.bidi_class,
        paragraph,
        direction.paragraph_level(),
    );
    let levels = info.reordered_levels_per_char(0..paragraph.len());
    let kept: Vec<Placed> = paragraph
        .chars()
        .zip(levels)
        .filter(|&(character, _)| !properties.is_removed_by_x9(character))
        .map(|(character, level)| Placed { character, level })
        .collect();
    let kept_levels: Vec<Level> = kept.iter().map(|placed| placed.level).collect();
    let mut line: Vec<Placed> = BidiInfo::reorder_visual(&kept_levels)
        .into_iter()
        .map(|stored| kept[stored])
        .collect();
    for run in line.chunk_by_mut(|left, right| left.level == right.level) {
        if run[0].level.is_rtl() {
            for cluster in run.split_inclusive_mut(|placed| !properties.is_mark(placed.character)) {
                cluster.reverse();
            }
        }
    }
    properties.mirror(&mut line);
    line.iter().map(|placed| placed.character).collect()
}

#[test]
fn the_reordering_is_sound_for_generated_strings() {
    let properties = Properties::new();
    let everything: Vec<char> = WITHOUT_REORDERING
        .iter()
        .chain(WITH_REORDERING)
        .copied()
        .collect();
    let mut generator = Generator::new(0x0003);
    for round in 0..4_500 {
        // Two rounds in three favour the characters that reorder, so that
        // right-to-left runs are long enough to have something in them.
        let text = if round % 3 == 0 {
            generator.string(&everything, 16)
        } else {
            let length = generator.below(17);
            (0..length)
                .map(|_| {
                    if generator.below(2) == 0 {
                        WITH_REORDERING[generator.below(WITH_REORDERING.len())]
                    } else {
                        everything[generator.below(everything.len())]
                    }
                })
                .collect()
        };
        for direction in DIRECTIONS {
            assert_reordering_is_sound(&properties, direction, &text);
        }
    }
    // Longer strings.
    for _ in 0..60 {
        let text = generator.string(&everything, 300);
        for direction in DIRECTIONS {
            assert_reordering_is_sound(&properties, direction, &text);
        }
    }
}

#[test]
fn the_reordering_is_sound_for_deep_nesting() {
    let properties = Properties::new();
    // Each control 200 times, past the depth limit of 125, around text
    // that has both directions, digits, a mark, brackets and a separator.
    let body = "a\u{5D0}\u{5C2}1(\u{661})\t\u{627}!";
    for opening in [
        "\u{202A}",
        "\u{202B}",
        "\u{202D}",
        "\u{202E}",
        "\u{2066}",
        "\u{2067}",
        "\u{2068}",
        "\u{202B}\u{202A}",
        "\u{2067}\u{2066}",
        "\u{202E}\u{2067}",
        "(",
    ] {
        for closing in ["\u{202C}", "\u{2069}", "\u{2069}\u{202C}", ")", ""] {
            let text = format!("{}{body}{}{body}", opening.repeat(200), closing.repeat(200));
            for direction in DIRECTIONS {
                assert_reordering_is_sound(&properties, direction, &text);
            }
        }
    }
}

#[test]
fn many_paragraphs_are_handled_one_by_one() {
    // 20,000 paragraphs. Each is reversed on its own, and the separator of
    // a right-to-left paragraph comes first.
    let text = "\u{5D0}\u{5D1}\n".repeat(20_000);
    assert_eq!(
        bidi_skeleton(dataset(), Direction::LeftToRight, &text),
        "\u{5D1}\u{5D0}\n".repeat(20_000)
    );
    assert_eq!(
        bidi_skeleton(dataset(), Direction::RightToLeft, &text),
        "\n\u{5D1}\u{5D0}".repeat(20_000)
    );
    assert_eq!(
        bidi_skeleton(dataset(), Direction::FirstStrong, &text),
        "\n\u{5D1}\u{5D0}".repeat(20_000)
    );
}
