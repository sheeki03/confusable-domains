// SPDX-License-Identifier: AGPL-3.0-only

//! A small JSON writer with one fixed output form.
//!
//! The manifest must be the same bytes on every platform and in every run, so
//! it is written here by hand: members keep the order they were given in,
//! indentation is two spaces, every member and element is on its own line,
//! line ends are line feeds and the document ends with one.

/// A JSON value. Objects keep their members in insertion order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Json {
    /// An unsigned integer.
    Number(u64),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Json>),
    /// An object, as an ordered list of members.
    Object(Vec<(&'static str, Json)>),
}

impl Json {
    /// A string value.
    pub(crate) fn string(value: impl Into<String>) -> Json {
        Json::String(value.into())
    }

    /// Renders the value as a complete document that ends with a line feed.
    pub(crate) fn render(&self) -> String {
        let mut out = String::new();
        self.write(0, &mut out);
        out.push('\n');
        out
    }

    fn write(&self, depth: usize, out: &mut String) {
        match self {
            Json::Number(n) => out.push_str(&n.to_string()),
            Json::String(s) => write_string(s, out),
            Json::Array(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push_str("[\n");
                for (index, item) in items.iter().enumerate() {
                    indent(depth + 1, out);
                    item.write(depth + 1, out);
                    out.push_str(if index + 1 < items.len() { ",\n" } else { "\n" });
                }
                indent(depth, out);
                out.push(']');
            }
            Json::Object(members) => {
                if members.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push_str("{\n");
                for (index, (key, value)) in members.iter().enumerate() {
                    indent(depth + 1, out);
                    write_string(key, out);
                    out.push_str(": ");
                    value.write(depth + 1, out);
                    out.push_str(if index + 1 < members.len() {
                        ",\n"
                    } else {
                        "\n"
                    });
                }
                indent(depth, out);
                out.push('}');
            }
        }
    }
}

fn indent(depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

/// Writes `s` as a JSON string. Quotation marks, backslashes and control
/// characters are escaped; every other character is written as it is.
fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_nested_values_in_the_fixed_form() {
        let value = Json::Object(vec![
            ("b", Json::Number(1)),
            ("a", Json::Array(vec![Json::string("x"), Json::string("y")])),
            (
                "c",
                Json::Array(vec![Json::Object(vec![("k", Json::Number(0))])]),
            ),
        ]);
        let expected = "{\n  \"b\": 1,\n  \"a\": [\n    \"x\",\n    \"y\"\n  ],\n  \"c\": [\n    {\n      \"k\": 0\n    }\n  ]\n}\n";
        assert_eq!(value.render(), expected);
    }

    #[test]
    fn keeps_member_order_and_never_sorts() {
        let value = Json::Object(vec![("z", Json::Number(1)), ("a", Json::Number(2))]);
        assert_eq!(value.render(), "{\n  \"z\": 1,\n  \"a\": 2\n}\n");
    }

    #[test]
    fn escapes_strings() {
        let value = Json::string("a\"b\\c\nd\u{1}e");
        assert_eq!(value.render(), "\"a\\\"b\\\\c\\u000ad\\u0001e\"\n");
    }

    #[test]
    fn renders_empty_containers() {
        assert_eq!(Json::Array(vec![]).render(), "[]\n");
        assert_eq!(Json::Object(vec![]).render(), "{}\n");
    }
}
