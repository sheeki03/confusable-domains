// SPDX-License-Identifier: AGPL-3.0-only

//! The Punycode sample strings of RFC 3492, through the raw codec.
//!
//! Source: A. Costello, "Punycode: A Bootstring encoding of Unicode for
//! Internationalized Domain Names in Applications (IDNA)", RFC 3492, March
//! 2003, section 7.1, "Sample strings", samples (A) to (S).
//! <https://www.rfc-editor.org/rfc/rfc3492#section-7.1>
//!
//! Every sample is here as the RFC prints it: the code points in the RFC's
//! own `u+XXXX` notation, line for line, and the string after `Punycode:`.
//! The only change is in sample (H), whose Punycode string the RFC breaks
//! over two lines with a backslash; here it is one string.
//!
//! Three hard assertions:
//!
//! 1. There are 19 samples, lettered A to S.
//! 2. Decoding is exact: `decode` of each Punycode string is the sample's
//!    code points.
//! 3. Encoding is compared ignoring ASCII case: `encode` of each sample's
//!    code points is the Punycode string, up to the case of ASCII letters.
//!
//! The reason for ignoring case in 3 is the mixed-case annotation of the
//! RFC's appendix A, which lets the case of a letter in the Punycode string
//! suggest that a character be shown in upper case. The samples write the
//! code points concerned with an upper-case `U+`. All but one of them are
//! upper-case ASCII letters, where the annotation changes nothing: the
//! letter is copied as it is. The one other is the first code point of
//! sample (I), `U+043F`, and the Punycode string of (I) is the only one
//! with an upper-case digit, the `D` in `...fbaDotc...`. The annotation
//! does not change which code points a string decodes to, and this codec
//! does not write it, so for (I) `encode` gives the printed string in lower
//! case. The suite asserts exactly that: 18 samples encode to the printed
//! string byte for byte, and (I) differs in the case of that one letter.
//!
//! The sample strings come from the RFC, which carries this notice:
//!
//! > Copyright (C) The Internet Society (2003).  All Rights Reserved.
//! >
//! > This document and translations of it may be copied and furnished to
//! > others, and derivative works that comment on or otherwise explain it
//! > or assist in its implementation may be prepared, copied, published
//! > and distributed, in whole or in part, without restriction of any
//! > kind, provided that the above copyright notice and this paragraph are
//! > included on all such copies and derivative works.  However, this
//! > document itself may not be modified in any way, such as by removing
//! > the copyright notice or references to the Internet Society or other
//! > Internet organizations, except as needed for the purpose of
//! > developing Internet standards in which case the procedures for
//! > copyrights defined in the Internet Standards process must be
//! > followed, or as required to translate it into languages other than
//! > English.

use conformance::record;
use confusable_domains::punycode::{decode, encode};

/// One sample of RFC 3492 section 7.1.
struct Sample {
    /// The letter the RFC gives the sample, `(A)` to `(S)`.
    letter: char,
    /// The code points, as printed: `u+XXXX` or `U+XXXX`, separated by
    /// spaces, one element per line of the RFC.
    code_points: &'static [&'static str],
    /// The text after `Punycode:`.
    punycode: &'static str,
}

const SAMPLES: &[Sample] = &[
    Sample {
        letter: 'A',
        code_points: &[
            "u+0644 u+064A u+0647 u+0645 u+0627 u+0628 u+062A u+0643 u+0644",
            "u+0645 u+0648 u+0634 u+0639 u+0631 u+0628 u+064A u+061F",
        ],
        punycode: "egbpdaj6bu4bxfgehfvwxn",
    },
    Sample {
        letter: 'B',
        code_points: &["u+4ED6 u+4EEC u+4E3A u+4EC0 u+4E48 u+4E0D u+8BF4 u+4E2D u+6587"],
        punycode: "ihqwcrb4cv8a8dqg056pqjye",
    },
    Sample {
        letter: 'C',
        code_points: &["u+4ED6 u+5011 u+7232 u+4EC0 u+9EBD u+4E0D u+8AAA u+4E2D u+6587"],
        punycode: "ihqwctvzc91f659drss3x8bo0yb",
    },
    Sample {
        letter: 'D',
        code_points: &[
            "U+0050 u+0072 u+006F u+010D u+0070 u+0072 u+006F u+0073 u+0074",
            "u+011B u+006E u+0065 u+006D u+006C u+0075 u+0076 u+00ED u+010D",
            "u+0065 u+0073 u+006B u+0079",
        ],
        punycode: "Proprostnemluvesky-uyb24dma41a",
    },
    Sample {
        letter: 'E',
        code_points: &[
            "u+05DC u+05DE u+05D4 u+05D4 u+05DD u+05E4 u+05E9 u+05D5 u+05D8",
            "u+05DC u+05D0 u+05DE u+05D3 u+05D1 u+05E8 u+05D9 u+05DD u+05E2",
            "u+05D1 u+05E8 u+05D9 u+05EA",
        ],
        punycode: "4dbcagdahymbxekheh6e0a7fei0b",
    },
    Sample {
        letter: 'F',
        code_points: &[
            "u+092F u+0939 u+0932 u+094B u+0917 u+0939 u+093F u+0928 u+094D",
            "u+0926 u+0940 u+0915 u+094D u+092F u+094B u+0902 u+0928 u+0939",
            "u+0940 u+0902 u+092C u+094B u+0932 u+0938 u+0915 u+0924 u+0947",
            "u+0939 u+0948 u+0902",
        ],
        punycode: "i1baa7eci9glrd9b2ae1bj0hfcgg6iyaf8o0a1dig0cd",
    },
    Sample {
        letter: 'G',
        code_points: &[
            "u+306A u+305C u+307F u+3093 u+306A u+65E5 u+672C u+8A9E u+3092",
            "u+8A71 u+3057 u+3066 u+304F u+308C u+306A u+3044 u+306E u+304B",
        ],
        punycode: "n8jok5ay5dzabd5bym9f0cm5685rrjetr6pdxa",
    },
    Sample {
        letter: 'H',
        code_points: &[
            "u+C138 u+ACC4 u+C758 u+BAA8 u+B4E0 u+C0AC u+B78C u+B4E4 u+C774",
            "u+D55C u+AD6D u+C5B4 u+B97C u+C774 u+D574 u+D55C u+B2E4 u+BA74",
            "u+C5BC u+B9C8 u+B098 u+C88B u+C744 u+AE4C",
        ],
        punycode: "989aomsvi5e83db1d2a355cv1e0vak1dwrv93d5xbh15a0dt30a5jpsd879ccm6fea98c",
    },
    Sample {
        letter: 'I',
        code_points: &[
            "U+043F u+043E u+0447 u+0435 u+043C u+0443 u+0436 u+0435 u+043E",
            "u+043D u+0438 u+043D u+0435 u+0433 u+043E u+0432 u+043E u+0440",
            "u+044F u+0442 u+043F u+043E u+0440 u+0443 u+0441 u+0441 u+043A",
            "u+0438",
        ],
        punycode: "b1abfaaepdrnnbgefbaDotcwatmq2g4l",
    },
    Sample {
        letter: 'J',
        code_points: &[
            "U+0050 u+006F u+0072 u+0071 u+0075 u+00E9 u+006E u+006F u+0070",
            "u+0075 u+0065 u+0064 u+0065 u+006E u+0073 u+0069 u+006D u+0070",
            "u+006C u+0065 u+006D u+0065 u+006E u+0074 u+0065 u+0068 u+0061",
            "u+0062 u+006C u+0061 u+0072 u+0065 u+006E U+0045 u+0073 u+0070",
            "u+0061 u+00F1 u+006F u+006C",
        ],
        punycode: "PorqunopuedensimplementehablarenEspaol-fmd56a",
    },
    Sample {
        letter: 'K',
        code_points: &[
            "U+0054 u+1EA1 u+0069 u+0073 u+0061 u+006F u+0068 u+1ECD u+006B",
            "u+0068 u+00F4 u+006E u+0067 u+0074 u+0068 u+1EC3 u+0063 u+0068",
            "u+1EC9 u+006E u+00F3 u+0069 u+0074 u+0069 u+1EBF u+006E u+0067",
            "U+0056 u+0069 u+1EC7 u+0074",
        ],
        punycode: "TisaohkhngthchnitingVit-kjcr8268qyxafd2f1b9g",
    },
    Sample {
        letter: 'L',
        code_points: &["u+0033 u+5E74 U+0042 u+7D44 u+91D1 u+516B u+5148 u+751F"],
        punycode: "3B-ww4c5e180e575a65lsy2b",
    },
    Sample {
        letter: 'M',
        code_points: &[
            "u+5B89 u+5BA4 u+5948 u+7F8E u+6075 u+002D u+0077 u+0069 u+0074",
            "u+0068 u+002D U+0053 U+0055 U+0050 U+0045 U+0052 u+002D U+004D",
            "U+004F U+004E U+004B U+0045 U+0059 U+0053",
        ],
        punycode: "-with-SUPER-MONKEYS-pc58ag80a8qai00g7n9n",
    },
    Sample {
        letter: 'N',
        code_points: &[
            "U+0048 u+0065 u+006C u+006C u+006F u+002D U+0041 u+006E u+006F",
            "u+0074 u+0068 u+0065 u+0072 u+002D U+0057 u+0061 u+0079 u+002D",
            "u+305D u+308C u+305E u+308C u+306E u+5834 u+6240",
        ],
        punycode: "Hello-Another-Way--fc4qua05auwb3674vfr0b",
    },
    Sample {
        letter: 'O',
        code_points: &["u+3072 u+3068 u+3064 u+5C4B u+6839 u+306E u+4E0B u+0032"],
        punycode: "2-u9tlzr9756bt3uc0v",
    },
    Sample {
        letter: 'P',
        code_points: &[
            "U+004D u+0061 u+006A u+0069 u+3067 U+004B u+006F u+0069 u+3059",
            "u+308B u+0035 u+79D2 u+524D",
        ],
        punycode: "MajiKoi5-783gue6qz075azm5e",
    },
    Sample {
        letter: 'Q',
        code_points: &["u+30D1 u+30D5 u+30A3 u+30FC u+0064 u+0065 u+30EB u+30F3 u+30D0"],
        punycode: "de-jg4avhby1noc0d",
    },
    Sample {
        letter: 'R',
        code_points: &["u+305D u+306E u+30B9 u+30D4 u+30FC u+30C9 u+3067"],
        punycode: "d9juau41awczczp",
    },
    Sample {
        letter: 'S',
        code_points: &[
            "u+002D u+003E u+0020 u+0024 u+0031 u+002E u+0030 u+0030 u+0020",
            "u+003C u+002D",
        ],
        punycode: "-> $1.00 <--",
    },
];

/// Reads the RFC's notation: `u+` or `U+` and four hexadecimal digits.
fn code_point(token: &str) -> char {
    let digits = token
        .strip_prefix("u+")
        .or_else(|| token.strip_prefix("U+"))
        .unwrap_or_else(|| panic!("not a code point: {token:?}"));
    assert_eq!(digits.len(), 4, "{token:?}");
    let value = u32::from_str_radix(digits, 16).unwrap_or_else(|_| panic!("{token:?}"));
    char::from_u32(value).unwrap_or_else(|| panic!("not a scalar value: {token:?}"))
}

fn tokens(sample: &Sample) -> impl Iterator<Item = &'static str> {
    sample.code_points.iter().flat_map(|line| line.split(' '))
}

fn text_of(sample: &Sample) -> String {
    tokens(sample).map(code_point).collect()
}

#[test]
fn rfc3492_punycode_samples() {
    // 1. Nineteen samples, A to S, in order.
    assert_eq!(SAMPLES.len(), 19);
    let letters: String = SAMPLES.iter().map(|sample| sample.letter).collect();
    assert_eq!(letters, "ABCDEFGHIJKLMNOPQRS");

    let mut code_points = 0;
    let mut decode_exact = 0;
    let mut encode_exact = 0;
    let mut encode_case_only = Vec::new();
    let mut failures = Vec::new();
    for sample in SAMPLES {
        let letter = sample.letter;
        let text = text_of(sample);
        code_points += text.chars().count();

        // 2. Decoding is exact.
        match decode(sample.punycode) {
            Ok(decoded) if decoded == text => decode_exact += 1,
            other => failures.push(format!("({letter}) decode gave {other:?}, not {text:?}")),
        }

        // 3. Encoding, ignoring ASCII case.
        match encode(&text) {
            Ok(encoded) if encoded == sample.punycode => encode_exact += 1,
            Ok(encoded) if encoded.eq_ignore_ascii_case(sample.punycode) => {
                encode_case_only.push((letter, encoded));
            }
            other => failures.push(format!(
                "({letter}) encode gave {other:?}, not {:?}",
                sample.punycode
            )),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert_eq!(decode_exact, 19, "samples that decode exactly");
    assert_eq!(
        encode_exact + encode_case_only.len(),
        19,
        "samples that encode to the printed string, ignoring ASCII case"
    );

    // The one sample whose printed string carries the annotation.
    assert_eq!(encode_exact, 18);
    assert_eq!(
        encode_case_only,
        [('I', "b1abfaaepdrnnbgefbadotcwatmq2g4l".to_string())]
    );
    let printed = SAMPLES
        .iter()
        .find(|sample| sample.letter == 'I')
        .map(|sample| sample.punycode);
    assert_eq!(printed, Some("b1abfaaepdrnnbgefbaDotcwatmq2g4l"));

    // The samples hold 355 code points between them, 24 of them written
    // with an upper-case `U+`: a check on the transcription, counted from
    // the text of the RFC by a separate script.
    assert_eq!(code_points, 355);
    // What the upper-case `U+` marks: every upper-case ASCII letter, and
    // the first code point of sample (I).
    let mut annotated = 0;
    let mut annotated_not_ascii = Vec::new();
    for sample in SAMPLES {
        for token in tokens(sample) {
            let c = code_point(token);
            let marked = token.starts_with("U+");
            if c.is_ascii() {
                assert_eq!(
                    marked,
                    c.is_ascii_uppercase(),
                    "({}) {token}",
                    sample.letter
                );
            } else if marked {
                annotated_not_ascii.push((sample.letter, token));
            }
            annotated += usize::from(marked);
        }
    }
    assert_eq!(annotated, 24);
    assert_eq!(annotated_not_ascii, [('I', "U+043F")]);

    record(
        "rfc3492_punycode_samples",
        &[
            ("samples", &SAMPLES.len()),
            ("code_points", &code_points),
            ("decode_exact", &decode_exact),
            ("encode_exact", &encode_exact),
            ("encode_differs_in_ascii_case_only", &encode_case_only.len()),
            ("failures", &failures.len()),
        ],
    );
}
