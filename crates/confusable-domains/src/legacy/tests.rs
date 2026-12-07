// SPDX-License-Identifier: AGPL-3.0-only

//! Tests of the legacy module.
//!
//! The first part holds the unit tests of the baseline that apply here,
//! each under the name it has in tirith v0.5.0 and in the same order. The
//! strings are the baseline's, written with escapes. Where the baseline
//! only looked for `xn--` in a result, the whole expected string is
//! asserted; those strings were made with another Punycode implementation,
//! the codec of the Python standard library.
//!
//! The second part tests what the port adds or settles.

use super::*;

fn dataset() -> &'static Dataset {
    Dataset::embedded()
}

// ---------------------------------------------------------------------------
// Ported from homoglyph.rs.
// ---------------------------------------------------------------------------

#[test]
fn test_analyze_cyrillic_i() {
    let evidence = analyze_hostname("\u{456}nstall");
    assert_eq!(evidence.raw, "\u{456}nstall");
    assert!(!evidence.non_ascii.is_empty());
    assert_eq!(evidence.non_ascii[0].code_point(), "U+0456");
    assert!(evidence.non_ascii[0]
        .description()
        .contains("looks like Latin 'i'"));
    assert_eq!(
        evidence.non_ascii[0].description(),
        "Cyrillic '\u{456}' (looks like Latin 'i')"
    );
}

#[test]
fn test_escape_to_ascii_punycode() {
    let evidence = analyze_hostname("parad\u{456}gm.xyz");
    assert!(evidence.escaped().contains("xn--"));
    assert_eq!(evidence.escaped(), "xn--paradgm-vog.xyz");
}

#[test]
fn test_escape_pure_ascii() {
    let evidence = analyze_hostname("example.com");
    assert_eq!(evidence.escaped(), "example.com");
    assert_eq!(evidence.ascii.as_deref(), Ok("example.com"));
}

#[test]
fn test_escape_google_cyrillic() {
    // Two of U+043E, CYRILLIC SMALL LETTER O.
    let evidence = analyze_hostname("g\u{43E}\u{43E}gle.com");
    assert!(evidence.escaped().contains("xn--"));
    assert_eq!(evidence.escaped(), "xn--ggle-55da.com");
}

#[test]
fn test_escape_mixed_labels() {
    // Only the label with the homoglyph becomes Punycode; the ASCII labels
    // stay as they are.
    let evidence = analyze_hostname("\u{430}pple.example.com");
    assert!(evidence.escaped().contains("xn--"));
    assert!(evidence.escaped().contains("example.com"));
    assert_eq!(evidence.escaped(), "xn--pple-43d.example.com");
}

#[test]
fn test_byte_offsets_correct() {
    let evidence = analyze_hostname("a\u{456}b");
    assert_eq!(evidence.non_ascii.len(), 1);
    // `a` is one byte, so the Cyrillic letter starts at offset 1.
    assert_eq!(evidence.non_ascii[0].offset, 1);
}

#[test]
fn test_hex_bytes_format() {
    let evidence = analyze_hostname("\u{456}");
    assert_eq!(evidence.non_ascii.len(), 1);
    // U+0456 is the bytes D1 96 in UTF-8.
    assert_eq!(evidence.non_ascii[0].hex_bytes(), "d1 96");
}

#[test]
fn test_multiple_suspicious_chars() {
    // U+0430 and two of U+0440, then `le`.
    let evidence = analyze_hostname("\u{430}\u{440}\u{440}le");
    assert_eq!(evidence.non_ascii.len(), 3);
}

// `test_evidence_serialization` is not ported: the evidence types here have
// no serialised form.

// ---------------------------------------------------------------------------
// Ported from confusables.rs. The baseline's `is_confusable` is
// `Dataset::prototype` here and its `skeleton` is `skeleton::skeleton`.
// ---------------------------------------------------------------------------

#[test]
fn test_cyrillic_a() {
    assert_eq!(dataset().prototype('\u{430}'), Some("a"));
}

#[test]
fn test_ascii_not_confusable() {
    assert_eq!(dataset().prototype('a'), None);
}

#[test]
fn test_skeleton() {
    assert_eq!(skeleton(dataset(), "\u{430}"), "a");
}

#[test]
fn test_confusable_domain() {
    assert!(are_confusable(dataset(), "g\u{456}thub.com", "github.com"));
}

// ---------------------------------------------------------------------------
// Ported from rules/hostname.rs.
// ---------------------------------------------------------------------------

#[test]
fn mixed_script_description_has_deterministic_script_order() {
    let mut results = std::collections::BTreeSet::new();
    for _ in 0..64 {
        let found = mixed_script_label("p\u{430}ypal").expect("the label mixes two scripts");
        results.insert(found.scripts);
    }
    assert_eq!(results.len(), 1, "{results:?}");
    assert_eq!(results.into_iter().next(), Some(vec!["Cyrillic", "Latin"]));
}

// `lookalike_tld_flags_file_name_tlds_but_not_developer_tlds` is not ported:
// the rule it tests stays in tirith.

// ---------------------------------------------------------------------------
// analyze_hostname.
// ---------------------------------------------------------------------------

/// The baseline's 28 descriptions, as its source has them: the code point
/// and the whole text. Read from `homoglyph.rs` by a script, not from the
/// table in this module.
const BASELINE_DESCRIPTIONS: [(char, &str); 28] = [
    ('\u{430}', "Cyrillic '\u{430}' (looks like Latin 'a')"),
    ('\u{435}', "Cyrillic '\u{435}' (looks like Latin 'e')"),
    ('\u{43E}', "Cyrillic '\u{43E}' (looks like Latin 'o')"),
    ('\u{440}', "Cyrillic '\u{440}' (looks like Latin 'p')"),
    ('\u{441}', "Cyrillic '\u{441}' (looks like Latin 'c')"),
    ('\u{443}', "Cyrillic '\u{443}' (looks like Latin 'y')"),
    ('\u{445}', "Cyrillic '\u{445}' (looks like Latin 'x')"),
    ('\u{456}', "Cyrillic '\u{456}' (looks like Latin 'i')"),
    ('\u{458}', "Cyrillic '\u{458}' (looks like Latin 'j')"),
    ('\u{455}', "Cyrillic '\u{455}' (looks like Latin 's')"),
    ('\u{501}', "Cyrillic '\u{501}' (looks like Latin 'd')"),
    ('\u{261}', "Latin Small Letter Script G (looks like 'g')"),
    ('\u{578}', "Armenian '\u{578}' (looks like Latin 'n')"),
    ('\u{561}', "Armenian '\u{561}' (looks like Latin 'u')"),
    ('\u{391}', "Greek '\u{391}' (looks like Latin 'A')"),
    ('\u{392}', "Greek '\u{392}' (looks like Latin 'B')"),
    ('\u{395}', "Greek '\u{395}' (looks like Latin 'E')"),
    ('\u{397}', "Greek '\u{397}' (looks like Latin 'H')"),
    ('\u{399}', "Greek '\u{399}' (looks like Latin 'I')"),
    ('\u{39A}', "Greek '\u{39A}' (looks like Latin 'K')"),
    ('\u{39C}', "Greek '\u{39C}' (looks like Latin 'M')"),
    ('\u{39D}', "Greek '\u{39D}' (looks like Latin 'N')"),
    ('\u{39F}', "Greek '\u{39F}' (looks like Latin 'O')"),
    ('\u{3A1}', "Greek '\u{3A1}' (looks like Latin 'P')"),
    ('\u{3A4}', "Greek '\u{3A4}' (looks like Latin 'T')"),
    ('\u{3A7}', "Greek '\u{3A7}' (looks like Latin 'X')"),
    ('\u{396}', "Greek '\u{396}' (looks like Latin 'Z')"),
    ('\u{3BF}', "Greek '\u{3BF}' (looks like Latin 'o')"),
];

fn describe(character: char) -> String {
    let evidence = analyze_hostname(character.encode_utf8(&mut [0; 4]));
    assert_eq!(evidence.non_ascii.len(), 1, "{character:?}");
    evidence.non_ascii[0].description()
}

#[test]
fn the_28_descriptions_of_the_baseline_are_kept() {
    for (character, description) in BASELINE_DESCRIPTIONS {
        assert_eq!(describe(character), description);
    }
}

#[test]
fn every_other_character_is_described_by_its_script() {
    // Over every character that is not ASCII: exactly the 28 have a
    // description of their own, and each of the others is described as
    // "<script> character" with the long name of its script.
    let scripts = CodePointMapData::<Script>::new();
    let listed: Vec<char> = BASELINE_DESCRIPTIONS.iter().map(|&(c, _)| c).collect();
    let mut with_own_description = 0;
    let mut by_script = 0;
    for character in '\u{80}'..=char::MAX {
        let found = NonAsciiChar {
            offset: 0,
            character,
            script: script_name(scripts.get(character)),
        };
        let description = found.description();
        if listed.contains(&character) {
            with_own_description += 1;
            assert!(description.contains("looks like"), "{character:?}");
        } else {
            by_script += 1;
            assert_eq!(description, format!("{} character", found.script));
        }
    }
    assert_eq!(with_own_description, 28);
    // 1,112,064 scalar values, less the 128 of ASCII and the 28.
    assert_eq!(by_script, 0x110000 - 0x800 - 0x80 - 28);
}

#[test]
fn script_names_are_the_long_names_of_the_script_property() {
    for (character, script, description) in [
        // CYRILLIC SMALL LETTER BE.
        ('\u{431}', "Cyrillic", "Cyrillic character"),
        // A CJK ideograph.
        ('\u{4E2D}', "Han", "Han character"),
        // LATIN SMALL LETTER E WITH ACUTE.
        ('\u{E9}', "Latin", "Latin character"),
        // MULTIPLICATION SIGN belongs to no single script.
        ('\u{D7}', "Common", "Common character"),
        // COMBINING ACUTE ACCENT takes the script of its base.
        ('\u{301}', "Inherited", "Inherited character"),
        // OLD ITALIC LETTER A: a name of two words has an underscore.
        ('\u{10300}', "Old_Italic", "Old_Italic character"),
        // A code point that is not assigned, a noncharacter, and a
        // private-use code point.
        ('\u{378}', "Unknown", "Unknown character"),
        ('\u{FFFF}', "Unknown", "Unknown character"),
        ('\u{E000}', "Unknown", "Unknown character"),
    ] {
        let evidence = analyze_hostname(character.encode_utf8(&mut [0; 4]));
        assert_eq!(evidence.non_ascii.len(), 1, "{character:?}");
        assert_eq!(evidence.non_ascii[0].script, script, "{character:?}");
        assert_eq!(evidence.non_ascii[0].description(), description);
    }
}

#[test]
fn every_script_value_has_a_long_name() {
    // The fallback name is for a value the data has no name for. With the
    // data in use no character has such a value: the only characters named
    // "Unknown" are those whose script is Unknown.
    let scripts = CodePointMapData::<Script>::new();
    for character in '\0'..=char::MAX {
        let script = scripts.get(character);
        let name = PropertyNamesLongBorrowed::<Script>::new().get(script);
        assert!(name.is_some(), "{character:?}");
        assert_eq!(name == Some(NO_SCRIPT_NAME), script == Script::Unknown);
    }
}

#[test]
fn offsets_are_byte_offsets_and_code_points_have_at_least_four_digits() {
    // A three-byte character, an ASCII letter, a four-byte character, a
    // two-byte character.
    let evidence = analyze_hostname("\u{4E2D}a\u{1F600}\u{E9}");
    let found: Vec<(usize, char, String, String)> = evidence
        .non_ascii
        .iter()
        .map(|c| (c.offset, c.character, c.code_point(), c.hex_bytes()))
        .collect();
    assert_eq!(
        found,
        [
            (0, '\u{4E2D}', "U+4E2D".to_string(), "e4 b8 ad".to_string()),
            (
                4,
                '\u{1F600}',
                "U+1F600".to_string(),
                "f0 9f 98 80".to_string()
            ),
            (8, '\u{E9}', "U+00E9".to_string(), "c3 a9".to_string()),
        ]
    );
    // Each offset is where the character is in the string.
    for character in &evidence.non_ascii {
        assert!(evidence.raw[character.offset..].starts_with(character.character));
    }
    assert_eq!(
        NonAsciiChar {
            offset: 0,
            character: '\u{10FFFF}',
            script: "Unknown",
        }
        .code_point(),
        "U+10FFFF"
    );
}

#[test]
fn an_ascii_name_has_no_evidence_and_is_its_own_ascii_form() {
    for name in ["example.com", "a", "xn--bcher-kva.example"] {
        let evidence = analyze_hostname(name);
        assert_eq!(evidence.raw, name);
        assert!(evidence.non_ascii.is_empty(), "{name:?}");
        assert_eq!(evidence.ascii.as_deref(), Ok(name));
        assert_eq!(evidence.escaped(), name);
    }
}

#[test]
fn the_ascii_form_is_that_of_uts46_to_ascii() {
    for name in [
        "",
        ".",
        "a..b",
        "example.",
        "EXAMPLE.com",
        "B\u{FC}cher.example",
        "my_host.ex\u{430}mple.com",
        "-a.example",
        "\u{4E2D}\u{6587}.example",
        "not a hostname",
    ] {
        let evidence = analyze_hostname(name);
        assert_eq!(evidence.ascii, uts46::to_ascii(name), "{name:?}");
        match &evidence.ascii {
            Ok(ascii) => assert_eq!(evidence.escaped(), ascii),
            Err(_) => assert_eq!(evidence.escaped(), name),
        }
    }
}

#[test]
fn a_name_without_an_ascii_form_keeps_its_evidence() {
    // The baseline's URL parser accepted an underscore; ToASCII with STD3
    // rules does not. The characters are listed all the same, and
    // `escaped` falls back to the name as given.
    let name = "my_host.ex\u{430}mple.com";
    let evidence = analyze_hostname(name);
    assert_eq!(evidence.ascii, Err(Uts46Error::Processing));
    assert_eq!(evidence.escaped(), name);
    assert_eq!(evidence.non_ascii.len(), 1);
    assert_eq!(evidence.non_ascii[0].offset, 10);

    let evidence = analyze_hostname("a..b");
    assert_eq!(evidence.ascii, Err(Uts46Error::DnsLength));
    assert_eq!(evidence.escaped(), "a..b");

    // The empty string has a result too.
    let evidence = analyze_hostname("");
    assert_eq!(evidence.raw, "");
    assert!(evidence.non_ascii.is_empty());
    assert_eq!(evidence.ascii, Err(Uts46Error::DnsLength));
}

#[test]
fn upper_case_is_mapped_in_the_ascii_form_and_kept_in_the_evidence() {
    // LATIN CAPITAL LETTER U WITH DIAERESIS.
    let evidence = analyze_hostname("B\u{DC}CHER.example");
    assert_eq!(evidence.ascii.as_deref(), Ok("xn--bcher-kva.example"));
    assert_eq!(evidence.non_ascii.len(), 1);
    assert_eq!(evidence.non_ascii[0].character, '\u{DC}');
}

// ---------------------------------------------------------------------------
// mixed_script_label.
// ---------------------------------------------------------------------------

#[test]
fn a_label_in_one_script_is_not_reported() {
    for name in [
        "",
        ".",
        "paypal.com",
        "www.example.co.uk",
        // Russian, both labels in Cyrillic.
        "\u{43F}\u{43E}\u{447}\u{442}\u{430}.\u{440}\u{444}",
        // A Cyrillic label and a Latin label: mixed across labels only.
        "\u{43F}\u{43E}\u{447}\u{442}\u{430}.com",
        // Latin with a precomposed letter.
        "caf\u{E9}.example",
        // Han only.
        "\u{4E2D}\u{6587}.example",
    ] {
        assert_eq!(mixed_script_label(name), None, "{name:?}");
    }
}

#[test]
fn digits_hyphens_and_marks_do_not_count() {
    // The baseline skipped the hyphen and the ASCII digits by name. They
    // are Common, so skipping Common covers them.
    let scripts = CodePointMapData::<Script>::new();
    for character in "-0123456789".chars() {
        assert_eq!(scripts.get(character), Script::Common, "{character:?}");
    }
    for name in [
        // Cyrillic letters with a hyphen and digits.
        "\u{430}-1.\u{431}2",
        "a-1.b2",
        // A Latin letter and COMBINING ACUTE ACCENT, which is Inherited.
        // NFC has no single character for q with an acute.
        "q\u{301}",
        // Katakana with KATAKANA-HIRAGANA PROLONGED SOUND MARK, which is
        // Common by the Script property and has both scripts only in
        // Script_Extensions.
        "\u{30B5}\u{30FC}\u{30D3}\u{30B9}",
        // Greek with MIDDLE DOT, which is Common.
        "\u{3B1}\u{B7}\u{3B2}",
    ] {
        assert_eq!(mixed_script_label(name), None, "{name:?}");
    }
}

#[test]
fn the_first_mixing_label_is_reported_with_its_index() {
    // The second and the third label both mix; the second is reported.
    let found = mixed_script_label("example.p\u{430}ypal.g\u{3BF}\u{3BF}gle.com").unwrap();
    assert_eq!(found.index, 1);
    assert_eq!(found.label, "p\u{430}ypal");
    assert_eq!(found.scripts, ["Cyrillic", "Latin"]);

    let found = mixed_script_label("p\u{430}ypal").unwrap();
    assert_eq!(found.index, 0);

    // The last label.
    let found = mixed_script_label("a.b.c\u{441}").unwrap();
    assert_eq!((found.index, found.label.as_str()), (2, "c\u{441}"));
}

#[test]
fn script_names_are_sorted_and_each_is_listed_once() {
    // Latin, Cyrillic and Greek letters, with the Latin one first and each
    // script twice.
    let found = mixed_script_label("a\u{430}\u{3B1}b\u{431}\u{3B2}").unwrap();
    assert_eq!(found.scripts, ["Cyrillic", "Greek", "Latin"]);
    // Whatever the order in the label.
    let found = mixed_script_label("\u{3B1}\u{430}a").unwrap();
    assert_eq!(found.scripts, ["Cyrillic", "Greek", "Latin"]);
}

#[test]
fn the_label_is_reported_in_normalization_form_c() {
    // `l` and COMBINING ACUTE ACCENT compose to U+013A.
    let found = mixed_script_label("p\u{430}ypal\u{301}.com").unwrap();
    assert_eq!(found.label, "p\u{430}ypa\u{13A}");
    // An ideographic full stop is not a label separator here, and NFC does
    // not turn it into one: the whole name is one label.
    let found = mixed_script_label("p\u{430}ypal\u{3002}com").unwrap();
    assert_eq!((found.index, found.label.chars().count()), (0, 10));
}

#[test]
fn honest_mixtures_are_reported_too() {
    // Japanese: two Han characters and a Hiragana one. The function gives
    // evidence; it does not judge.
    let found = mixed_script_label("\u{65E5}\u{672C}\u{306E}.example").unwrap();
    assert_eq!(found.scripts, ["Han", "Hiragana"]);
}

#[test]
fn an_unassigned_code_point_counts_as_the_script_unknown() {
    let found = mixed_script_label("a\u{378}").unwrap();
    assert_eq!(found.scripts, ["Latin", "Unknown"]);
    // On its own it is one script.
    assert_eq!(mixed_script_label("\u{378}\u{379}"), None);
}

// ---------------------------------------------------------------------------
// within_one_edit.
// ---------------------------------------------------------------------------

/// The Levenshtein distance by the textbook table, one row at a time: an
/// independent answer to compare `within_one_edit` with.
fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut next = vec![i + 1];
        for (j, &y) in b.iter().enumerate() {
            let replace = row[j] + usize::from(x != y);
            let remove = row[j + 1] + 1;
            let insert = next[j] + 1;
            next.push(replace.min(remove).min(insert));
        }
        row = next;
    }
    row[b.len()]
}

#[test]
fn the_reference_distance_is_the_levenshtein_distance() {
    for (a, b, distance) in [
        ("", "", 0),
        ("", "abc", 3),
        ("abc", "", 3),
        ("kitten", "sitting", 3),
        ("flaw", "lawn", 2),
        ("github", "gihtub", 2),
        ("a", "b", 1),
    ] {
        assert_eq!(levenshtein(a, b), distance, "{a:?} {b:?}");
    }
}

#[test]
fn within_one_edit_agrees_with_the_distance_on_every_short_pair() {
    // Every string of up to five characters over three letters, one of
    // them two bytes long: 364 strings and 132,496 ordered pairs.
    let alphabet = ['a', 'b', '\u{436}'];
    let mut strings = vec![String::new()];
    let mut start = 0;
    for _ in 0..5 {
        let end = strings.len();
        for index in start..end {
            for letter in alphabet {
                let mut longer = strings[index].clone();
                longer.push(letter);
                strings.push(longer);
            }
        }
        start = end;
    }
    assert_eq!(strings.len(), 364);

    let mut pairs = 0;
    let mut within = 0;
    for a in &strings {
        for b in &strings {
            pairs += 1;
            let expected = levenshtein(a, b) <= 1;
            assert_eq!(within_one_edit(a, b), expected, "{a:?} {b:?}");
            within += usize::from(expected);
        }
    }
    assert_eq!(pairs, 132_496);
    // The pairs at distance 0 or 1, counted by a separate script with the
    // full table: the 364 equal pairs and 5,712 pairs one edit apart.
    assert_eq!(within, 6_076);
}

#[test]
fn within_one_edit_examples() {
    for (a, b) in [
        ("", ""),
        ("", "a"),
        ("a", ""),
        ("a", "b"),
        ("github.com", "github.com"),
        ("github.com", "githuh.com"),
        ("github.com", "xithub.com"),
        ("github.com", "github.con"),
        ("github.com", "ggithub.com"),
        ("github.com", "github.comm"),
        ("github.com", "gthub.com"),
        ("github.com", "github.co"),
        // One character of two bytes for one of one byte.
        ("g\u{456}thub.com", "github.com"),
    ] {
        assert!(within_one_edit(a, b), "{a:?} {b:?}");
        assert!(within_one_edit(b, a), "{b:?} {a:?}");
    }
    for (a, b) in [
        ("", "ab"),
        ("ab", "ba"),
        ("github.com", "gihtub.com"),
        ("github.com", "gitlab.com"),
        ("github.com", "github.io"),
        ("abc", "abcde"),
        // The comparison is exact: case counts, here twice.
        ("GitHub.com", "github.com"),
        // Nothing is normalised: a precomposed letter and its decomposition
        // are two edits apart, one replacement and one insertion.
        ("caf\u{E9}", "cafe\u{301}"),
    ] {
        assert!(!within_one_edit(a, b), "{a:?} {b:?}");
        assert!(!within_one_edit(b, a), "{b:?} {a:?}");
    }
}

// ---------------------------------------------------------------------------
// are_confusable.
// ---------------------------------------------------------------------------

#[test]
fn are_confusable_compares_skeletons_label_by_label() {
    let dataset = dataset();
    for (a, b) in [
        ("github.com", "github.com"),
        ("p\u{430}ypal.com", "paypal.com"),
        // ASCII case does not matter.
        ("GITHUB.com", "github.COM"),
        ("G\u{456}tHub.com", "github.com"),
        // `rn` is the prototype of `m`, and DIGIT ONE has the prototype
        // `l`.
        ("rnicrosoft.com", "microsoft.com"),
        ("paypa1.com", "paypal.com"),
        // A label that looks alike, further left.
        ("www.g\u{456}thub.com", "www.github.com"),
        ("", ""),
    ] {
        assert!(are_confusable(dataset, a, b), "{a:?} {b:?}");
        assert!(are_confusable(dataset, b, a), "{b:?} {a:?}");
    }
    for (a, b) in [
        ("github.com", "gitlab.com"),
        ("paypal.com", "paypol.com"),
        // Another number of labels.
        ("github.com", "github.com.example"),
        ("github.com", "www.github.com"),
        ("github.com", "github.com."),
        // The labels in another order.
        ("com.github", "github.com"),
        // A full-width full stop does not separate labels and has no
        // prototype.
        ("github\u{FF0E}com", "github.com"),
        ("", "a"),
    ] {
        assert!(!are_confusable(dataset, a, b), "{a:?} {b:?}");
        assert!(!are_confusable(dataset, b, a), "{b:?} {a:?}");
    }
}

#[test]
fn only_ascii_is_lower_cased() {
    let dataset = dataset();
    // CYRILLIC CAPITAL LETTER A has the prototype `A`, the capital, so
    // without lower-casing beyond ASCII it does not match a small `a`.
    assert_eq!(dataset.prototype('\u{410}'), Some("A"));
    assert!(!are_confusable(dataset, "\u{410}pple.com", "apple.com"));
    // After the mapping of UTS #46, which lower-cases every letter, it
    // does.
    let (mapped, result) = uts46::to_unicode("\u{410}pple.com");
    assert_eq!(result, Ok(()));
    assert_eq!(mapped, "\u{430}pple.com");
    assert!(are_confusable(dataset, &mapped, "apple.com"));
}

#[test]
fn right_to_left_labels_keep_their_place() {
    let dataset = dataset();
    // Two Hebrew labels. Taken as one string the skeleton would have the
    // second label first; label by label, each stays in its position.
    let name = "\u{5D0}\u{5D1}.\u{5D2}\u{5D3}";
    let swapped = "\u{5D2}\u{5D3}.\u{5D0}\u{5D1}";
    assert!(are_confusable(dataset, name, name));
    assert!(!are_confusable(dataset, name, swapped));
}

// ---------------------------------------------------------------------------
// confusable_match.
// ---------------------------------------------------------------------------

fn matched(host: &str, known: &[&str]) -> Option<(usize, MatchKind)> {
    confusable_match(dataset(), host, known).map(|found| {
        assert_eq!(found.known, known[found.index]);
        (found.index, found.kind)
    })
}

#[test]
fn a_skeleton_match_is_found() {
    let known = ["example.com", "github.com", "paypal.com"];
    assert_eq!(
        matched("g\u{456}thub.com", &known),
        Some((1, MatchKind::Skeleton))
    );
    assert_eq!(
        matched("p\u{430}yp\u{430}l.com", &known),
        Some((2, MatchKind::Skeleton))
    );
    // Without a character outside ASCII.
    assert_eq!(
        matched("rnicrosoft.com", &["microsoft.com"]),
        Some((0, MatchKind::Skeleton))
    );
}

#[test]
fn the_name_itself_is_not_a_match() {
    let known = ["example.com", "github.com"];
    for host in ["github.com", "GitHub.com", "GITHUB.COM", "example.com"] {
        assert_eq!(matched(host, &known), None, "{host:?}");
    }
    // An entry in upper case is the same name too, and a later entry can
    // still match.
    assert_eq!(matched("github.com", &["GitHub.COM"]), None);
    assert_eq!(
        matched("github.com", &["GitHub.COM", "g\u{456}thub.com"]),
        Some((1, MatchKind::Skeleton))
    );
}

#[test]
fn the_entry_is_returned_as_the_list_has_it() {
    let known = ["GitHub.com".to_string()];
    let found = confusable_match(dataset(), "g\u{456}thub.com", &known).unwrap();
    assert_eq!(found.known, "GitHub.com");
    assert_eq!(found.index, 0);
    assert_eq!(found.kind, MatchKind::Skeleton);
}

#[test]
fn a_one_edit_match_is_found() {
    let known = ["example.com", "github.com"];
    for host in ["githuh.com", "github.con", "ggithub.com", "gthub.com"] {
        assert_eq!(
            matched(host, &known),
            Some((1, MatchKind::OneEdit)),
            "{host:?}"
        );
    }
    // Two edits away from both.
    assert_eq!(matched("gihtub.com", &known), None);
    assert_eq!(matched("unrelated.example", &known), None);
}

#[test]
fn a_skeleton_match_comes_before_a_one_edit_match_for_the_same_entry() {
    // One Cyrillic letter for a Latin one is also one edit.
    assert!(within_one_edit("g\u{456}thub.com", "github.com"));
    assert_eq!(
        matched("g\u{456}thub.com", &["github.com"]),
        Some((0, MatchKind::Skeleton))
    );
}

#[test]
fn the_first_entry_that_matches_is_returned() {
    // The first entry is one edit away and the second has an equal
    // skeleton. The entries are tried in order, so the first wins.
    assert_eq!(
        matched("g\u{456}thub.com", &["gxthub.com", "github.com"]),
        Some((0, MatchKind::OneEdit))
    );
    assert_eq!(
        matched("g\u{456}thub.com", &["github.com", "gxthub.com"]),
        Some((0, MatchKind::Skeleton))
    );
}

#[test]
fn a_short_known_name_is_not_compared_by_edit_distance() {
    // The baseline's example: both are real registries.
    assert_eq!(matched("gcr.io", &["ghcr.io"]), None);
    assert_eq!(matched("ghcr.io", &["gcr.io"]), None);
    // Seven bytes are too short and eight are enough.
    assert_eq!("abc.com".len(), 7);
    assert_eq!(matched("abd.com", &["abc.com"]), None);
    assert_eq!("abcd.com".len(), ONE_EDIT_MIN_KNOWN_LEN);
    assert_eq!(
        matched("abce.com", &["abcd.com"]),
        Some((0, MatchKind::OneEdit))
    );
    // It is the length of the known name that counts: a host of seven
    // bytes against a name of eight.
    assert_eq!(
        matched("abc.com", &["abcd.com"]),
        Some((0, MatchKind::OneEdit))
    );
    assert_eq!(matched("abcd.com", &["abc.com"]), None);
    // A short name still matches by skeleton.
    assert_eq!(
        matched("\u{430}b.io", &["ab.io"]),
        Some((0, MatchKind::Skeleton))
    );
}

#[test]
fn the_length_difference_is_counted_in_bytes() {
    // One character added in both cases. A character of three bytes keeps
    // the difference at three; one of four bytes takes it to four, and the
    // names are not compared.
    assert_eq!(ONE_EDIT_MAX_LEN_DIFFERENCE, 3);
    assert!(within_one_edit("github\u{4E2D}.com", "github.com"));
    assert_eq!(
        matched("github\u{4E2D}.com", &["github.com"]),
        Some((0, MatchKind::OneEdit))
    );
    assert!(within_one_edit("github\u{1F600}.com", "github.com"));
    assert_eq!(matched("github\u{1F600}.com", &["github.com"]), None);
}

#[test]
fn labels_are_split_at_the_full_stop_only() {
    let known = ["github.com"];
    // More labels: no skeleton match, and too far for one edit.
    assert_eq!(matched("github.com.example.net", &known), None);
    // A full-width full stop and an ideographic full stop are characters
    // of one long label, so the skeletons differ. Each is one replacement
    // away, and that is what is reported.
    assert_eq!(
        matched("github\u{FF0E}com", &known),
        Some((0, MatchKind::OneEdit))
    );
    assert_eq!(
        matched("github\u{3002}com", &known),
        Some((0, MatchKind::OneEdit))
    );
    // A dot at the end is another label.
    assert_eq!(
        matched("github.com.", &known),
        Some((0, MatchKind::OneEdit))
    );
}

#[test]
fn an_a_label_is_compared_as_the_text_it_is() {
    // "github" with U+0456 for its second letter, in its two forms.
    let unicode = "g\u{456}thub.com";
    let ascii = "xn--gthub-n2e.com";
    assert_eq!(uts46::to_ascii(unicode).as_deref(), Ok(ascii));
    let known = ["github.com"];
    // The Unicode form has the skeleton of the known name. The ASCII form
    // is other letters, and too far away for one edit.
    assert_eq!(matched(unicode, &known), Some((0, MatchKind::Skeleton)));
    assert_eq!(matched(ascii, &known), None);
    assert!(!are_confusable(dataset(), ascii, "github.com"));
    // Decoded first, it is found.
    let (decoded, result) = uts46::to_unicode(ascii);
    assert_eq!(result, Ok(()));
    assert_eq!(decoded, unicode);
    assert_eq!(matched(&decoded, &known), Some((0, MatchKind::Skeleton)));
    // The same holds for the list: an entry in ASCII form is not decoded
    // either, so the two forms of one name do not count as equal.
    assert_eq!(matched(unicode, &[ascii]), None);
}

#[test]
fn an_empty_list_and_an_empty_name() {
    let none: [&str; 0] = [];
    assert_eq!(matched("github.com", &none), None);
    assert_eq!(matched("", &none), None);
    assert_eq!(matched("", &["", "github.com"]), None);
    assert_eq!(matched("github.com", &[""]), None);
}

#[test]
fn the_list_may_hold_strings_or_slices() {
    let slices = ["github.com"];
    let strings = vec!["github.com".to_string()];
    let from_slices = confusable_match(dataset(), "g\u{456}thub.com", &slices);
    let from_strings = confusable_match(dataset(), "g\u{456}thub.com", &strings);
    assert_eq!(from_slices, from_strings);
    assert!(from_slices.is_some());
}

#[test]
fn a_match_agrees_with_the_two_comparisons() {
    // For every pair of a small set of names: what `confusable_match`
    // says about one known name is what `are_confusable` and
    // `within_one_edit` say, with the rules of the loop around them.
    let dataset = dataset();
    let names = [
        "github.com",
        "GitHub.com",
        "g\u{456}thub.com",
        "githuh.com",
        "gthub.com",
        "gcr.io",
        "ghcr.io",
        "rnicrosoft.com",
        "microsoft.com",
        "github\u{1F600}.com",
        "www.github.com",
        "",
    ];
    for host in names {
        for known in names {
            let expected = if host.eq_ignore_ascii_case(known) {
                None
            } else if are_confusable(dataset, host, known) {
                Some(MatchKind::Skeleton)
            } else if known.len() >= 8
                && known.len().abs_diff(host.len()) <= 3
                && within_one_edit(&host.to_ascii_lowercase(), &known.to_ascii_lowercase())
            {
                Some(MatchKind::OneEdit)
            } else {
                None
            };
            let found = confusable_match(dataset, host, &[known]).map(|found| found.kind);
            assert_eq!(found, expected, "{host:?} against {known:?}");
        }
    }
}

// ---------------------------------------------------------------------------
// The dataset argument.
// ---------------------------------------------------------------------------

/// A dataset that is not the embedded one: x has the prototype y, and no
/// other character has one.
fn x_looks_like_y() -> Dataset {
    Dataset::from_unverified(
        b"confusable-domains-data\n\
          format-version 1\n\
          dataset-version 1\n\
          unicode-version 17.0.0\n\
          [confusables]\n\
          0078;0079\n\
          [idna2008]\n\
          0000..10FFFF;DISALLOWED\n",
    )
    .expect("the dataset parses")
}

#[test]
fn are_confusable_takes_both_skeletons_from_the_dataset_passed_in() {
    let other = x_looks_like_y();
    // With this dataset x and y have one skeleton, and with the embedded
    // one they do not. Each order is asserted: a comparison that took the
    // skeleton of one side from the embedded dataset would get one of the
    // two wrong.
    assert!(are_confusable(&other, "x.test", "y.test"));
    assert!(are_confusable(&other, "y.test", "x.test"));
    assert!(!are_confusable(dataset(), "x.test", "y.test"));
    assert!(!are_confusable(dataset(), "y.test", "x.test"));
    // What the embedded dataset has as look-alikes, this one does not.
    assert!(are_confusable(dataset(), "paypa1.test", "paypal.test"));
    assert!(are_confusable(dataset(), "paypal.test", "paypa1.test"));
    assert!(!are_confusable(&other, "paypa1.test", "paypal.test"));
    assert!(!are_confusable(&other, "paypal.test", "paypa1.test"));
}

#[test]
fn confusable_match_takes_both_skeletons_from_the_dataset_passed_in() {
    let other = x_looks_like_y();
    let kind = |dataset: &Dataset, host: &str, known: &str| {
        confusable_match(dataset, host, &[known]).map(|found| found.kind)
    };
    // The known names are shorter than eight bytes, so nothing here is a
    // match by edit distance: a match is a match of skeletons.
    assert_eq!(kind(&other, "x.test", "y.test"), Some(MatchKind::Skeleton));
    assert_eq!(kind(&other, "y.test", "x.test"), Some(MatchKind::Skeleton));
    assert_eq!(kind(dataset(), "x.test", "y.test"), None);
    assert_eq!(kind(dataset(), "y.test", "x.test"), None);
    // DIGIT ONE for the l: equal skeletons with the embedded dataset. With
    // the other one the skeletons differ, and the two names, which are long
    // enough for it, are one edit apart.
    assert_eq!(
        kind(dataset(), "paypa1.test", "paypal.test"),
        Some(MatchKind::Skeleton)
    );
    assert_eq!(
        kind(&other, "paypa1.test", "paypal.test"),
        Some(MatchKind::OneEdit)
    );
    assert_eq!(
        kind(dataset(), "pa1.io", "pal.io"),
        Some(MatchKind::Skeleton)
    );
    assert_eq!(kind(&other, "pa1.io", "pal.io"), None);
}

// ---------------------------------------------------------------------------
// The source.
// ---------------------------------------------------------------------------

#[test]
fn the_source_is_ascii() {
    // This module is about characters that look like other characters. In
    // its source every character outside ASCII is written as an escape, so
    // that what is on the screen is what the compiler reads.
    for (file, text) in [
        ("legacy.rs", include_str!("../legacy.rs")),
        ("legacy/tests.rs", include_str!("tests.rs")),
    ] {
        for (number, line) in text.split('\n').enumerate() {
            assert!(line.is_ascii(), "{file}, line {}", number + 1);
        }
    }
}
