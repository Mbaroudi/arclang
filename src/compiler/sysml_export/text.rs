//! Names and literals of the SysML v2 textual notation, as the profile
//! writes them (`spec/SYSML_PROFILE.md`): a declared name is the ArcLang
//! name as written, quoted when it is not a basic identifier or is a
//! reserved word; a short name is the element's id; references go by short
//! name, the one name that is unique.

use crate::compiler::quantity::Quantity;

/// Reserved words of the SysML v2 textual notation: a name spelled like
/// one is only usable quoted.
const KEYWORDS: &[&str] = &[
    "about", "abstract", "accept", "action", "actor", "after", "alias", "all", "allocate", "allocation", "analysis", "and", "as",
    "assert", "assign", "assume", "at", "attribute", "bind", "binding", "by", "calc", "case", "comment", "concern", "connect",
    "connection", "constant", "constraint", "crosses", "decide", "def", "default", "defined", "dependency", "derived", "do", "doc",
    "else", "end", "entry", "enum", "event", "exhibit", "exit", "expose", "false", "feature", "filter", "first", "flow", "for",
    "fork", "frame", "from", "hastype", "if", "implies", "import", "in", "include", "individual", "inout", "interface", "istype",
    "item", "join", "language", "library", "locale", "loop", "merge", "message", "meta", "metadata", "nonunique", "not", "null",
    "objective", "occurrence", "of", "or", "ordered", "out", "package", "parallel", "part", "perform", "port", "private",
    "protected", "public", "redefines", "ref", "references", "render", "rendering", "rep", "require", "requirement", "return",
    "satisfy", "send", "snapshot", "specializes", "stakeholder", "standard", "state", "subject", "subsets", "succession",
    "terminate", "then", "timeslice", "to", "transition", "true", "until", "use", "variant", "variation", "verification", "verify",
    "via", "view", "viewpoint", "when", "while", "xor",
];

/// A name as SysML writes it: as is when it is a basic identifier that is
/// not reserved, else in the unrestricted form `'...'`.
pub fn name(raw: &str) -> String {
    let mut chars = raw.chars();
    let basic = match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => chars.all(|c| c.is_ascii_alphanumeric() || c == '_'),
        _ => false,
    };
    if basic && !KEYWORDS.contains(&raw) {
        raw.to_string()
    } else {
        format!("'{}'", raw.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

/// `<'LC-001'>`: the short name of an element of this id.
pub fn short(id: &str) -> String {
    format!("<{}>", name(id))
}

/// A short name and a name, as a declaration writes them: `<'LC-1'> 'Radar'`.
/// An element whose id is its name is written by its name alone: the name
/// is what a reader takes for the id when there is no short name.
pub fn declared(id: &str, display: &str) -> String {
    if id.is_empty() || id == display {
        return name(display);
    }
    format!("{} {}", short(id), name(display))
}

/// `Withdraw a link (CAP-2)`: a name made distinct in its namespace by the
/// element's id. [`undisambiguated`] reads it back.
pub fn disambiguated(display: &str, id: &str) -> String {
    format!("{display} ({id})")
}

/// The name an element was given, from the name a namespace holds it by:
/// ` (<short name>)` at its end is taken off.
pub fn undisambiguated<'a>(name: &'a str, short_name: Option<&str>) -> &'a str {
    short_name
        .and_then(|short| name.strip_suffix(&format!(" ({short})")))
        .filter(|plain| !plain.is_empty())
        .unwrap_or(name)
}

pub fn string(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `doc /* ... */`, the end marker of the comment made harmless. Each line after the first
/// starts with ` * `, which a reader of the language takes off (see `comment_body`): a line of
/// the text that itself starts with a star, or with spaces, comes back as it was written.
pub fn doc(text: &str) -> String {
    format!("doc /* {} */", text.replace("*/", "* /").replace('\n', "\n * "))
}

/// The text of a comment from what stands between `/*` and `*/`, as the language reads it: on
/// each line after the first, the white space before a star, the star and one space after it
/// are not part of the text.
pub fn comment_body(raw: &str) -> String {
    let mut lines = raw.split('\n');
    let mut body = lines.next().unwrap_or("").to_string();
    for line in lines {
        body.push('\n');
        match line.trim_start().strip_prefix('*') {
            Some(rest) => body.push_str(rest.strip_prefix(' ').unwrap_or(rest)),
            None => body.push_str(line),
        }
    }
    body.trim().to_string()
}

pub fn number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        // A decimal stays decimal: `800.0` is a Real, `800` an Integer.
        format!("{}.0", n as i64)
    } else {
        n.to_string()
    }
}

pub fn quantity(q: &Quantity) -> String {
    // SysML's °C is a temperature difference: a level in °C is written in K.
    let value = if q.spec().offset != 0.0 { q.canonical() } else { q.value };
    let value = if value.fract() == 0.0 && value.abs() < 1e15 { format!("{}", value as i64) } else { format!("{}", fifteen_digits(value)) };
    format!("{value} [{}]", q.spec().sysml)
}

/// The value to the fifteen digits a number is written with: what a
/// conversion adds beyond them (`293.15000000000003`) is not written, and a
/// small value (`0.1 nF` in farads) is not rounded away.
fn fifteen_digits(value: f64) -> f64 {
    format!("{value:.14e}").parse().unwrap_or(value)
}

/// The SysML scalar type an ArcLang data type name stands for.
pub fn scalar_type(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "string" | "str" | "text" => Some("String"),
        "int" | "integer" | "int32" | "int64" | "uint8" | "uint16" | "uint32" | "uint64" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64" => Some("Integer"),
        "float" | "double" | "real" | "f32" | "f64" | "number" => Some("Real"),
        "bool" | "boolean" => Some("Boolean"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_quoted_only_when_they_must_be() {
        assert_eq!(name("Radar"), "Radar");
        assert_eq!(name("Radar Sensor"), "'Radar Sensor'");
        assert_eq!(name("LC-001"), "'LC-001'");
        assert_eq!(name("part"), "'part'");
        assert_eq!(name("it's"), "'it\\'s'");
    }

    #[test]
    fn a_declaration_has_its_id_as_short_name() {
        assert_eq!(declared("LC-1", "Radar Sensor"), "<'LC-1'> 'Radar Sensor'");
        assert_eq!(declared("Radar", "Radar"), "Radar");
        assert_eq!(declared("", "Radar"), "Radar");
    }

    #[test]
    fn a_decimal_keeps_its_point() {
        assert_eq!(number(800.0), "800.0");
        assert_eq!(number(0.5), "0.5");
    }

    #[test]
    fn a_quantity_is_written_with_the_digits_it_has() {
        let written = |text: &str| quantity(&Quantity::parse(text).unwrap());
        assert!(written("0.0000000001 s").starts_with("0.0000000001 ["), "{}", written("0.0000000001 s"));
        assert!(written("0.1234567891234 s").starts_with("0.1234567891234 ["), "{}", written("0.1234567891234 s"));
        assert!(written("20 °C").starts_with("293.15 ["), "{}", written("20 °C"));
        assert!(written("85 %").starts_with("85 ["), "{}", written("85 %"));
    }
}

#[cfg(test)]
mod comment_tests {
    use super::{comment_body, doc};

    fn read(written: &str) -> String {
        comment_body(written.strip_prefix("doc /*").and_then(|rest| rest.strip_suffix("*/")).expect("a doc comment"))
    }

    #[test]
    fn a_line_that_starts_with_a_star_or_with_spaces_comes_back_as_written() {
        for text in ["one line", "limits:\n\t\t\t* vertical\n\t\t\t* horizontal", "a\n\n    indented\n* star", "a\n * b"] {
            assert_eq!(read(&doc(text)), text);
            // Indented by the writer of a nested body, as `Emitter::line` does.
            let nested = doc(text).replace('\n', "\n        ");
            assert_eq!(read(&nested), text);
        }
    }

    #[test]
    fn a_comment_written_by_hand_loses_its_margin_of_stars() {
        assert_eq!(comment_body("\n     * first\n     * second\n     "), "first\nsecond");
        assert_eq!(comment_body(" kept\n   as it is "), "kept\n   as it is");
    }
}
