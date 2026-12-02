//! Python-compatible text helpers.
//!
//! The converter's output is defined by what Python's `str()`, `repr()`,
//! `str.title()`, `str.strip()` and `pathlib.Path` produce, so the pieces of
//! those that leak into the output live here, in one place.

use std::path::{Path, PathBuf};

use crate::extractor::Value;

/// Python's `bool(value)` for an extracted value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::None => false,
        Value::Int(n) => *n != 0,
        Value::Str(s) => !s.is_empty(),
        Value::List(l) => !l.is_empty(),
        Value::Form { .. } => true,
    }
}

/// Python's `str(value)`: strings print raw, everything else as its `repr`.
pub fn py_str(v: &Value) -> String {
    match v {
        Value::Str(s) => s.clone(),
        other => py_repr(other),
    }
}

/// Python's `repr(value)` for the values the extractor produces: `None`,
/// `int`, `str`, `list`, and the `{'_form': ..., '_args': [...]}` dict.
pub fn py_repr(v: &Value) -> String {
    match v {
        Value::None => "None".to_string(),
        Value::Int(n) => n.to_string(),
        Value::Str(s) => repr_str(s),
        Value::List(items) => repr_list(items),
        Value::Form { form, args } => {
            format!(
                "{{'_form': {}, '_args': {}}}",
                repr_str(form),
                repr_list(args)
            )
        }
    }
}

/// `repr` of a Python list of values.
pub fn repr_list(items: &[Value]) -> String {
    let parts: Vec<String> = items.iter().map(py_repr).collect();
    format!("[{}]", parts.join(", "))
}

/// Python's `repr(str)`: single quotes unless the text has a `'` and no `"`.
fn repr_str(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if !is_printable(c) => {
                let n = u32::from(c);
                if n <= 0xff {
                    out.push_str(&format!("\\x{n:02x}"));
                } else if n <= 0xffff {
                    out.push_str(&format!("\\u{n:04x}"));
                } else {
                    out.push_str(&format!("\\U{n:08x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Approximation of Python's `str.isprintable` for one character: Rust has no
/// general-category table, so this lists the controls, separators, format and
/// private-use characters that matter in practice (exact for ASCII/Latin-1).
fn is_printable(c: char) -> bool {
    if c == ' ' {
        return true;
    }
    let n = u32::from(c);
    !(c.is_control()
        || c.is_whitespace()
        || n == 0xad
        || (0x200b..=0x200f).contains(&n)
        || (0x2028..=0x202e).contains(&n)
        || (0x2060..=0x206f).contains(&n)
        || n == 0xfeff
        || (0xe000..=0xf8ff).contains(&n))
}

/// Whether `c` is whitespace to Python's `str.strip()` / `int()`.
pub fn is_py_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// Whether Python's `s.strip()` would be empty.
pub fn strip_is_empty(s: &str) -> bool {
    s.chars().all(is_py_space)
}

/// Python's `int(text)` for a token: surrounding whitespace, an optional sign,
/// and decimal digits with single underscores between them. ASCII digits only,
/// and values beyond `i128` read as `None` (Python has bignums).
pub fn python_int(text: &str) -> Option<i128> {
    let t = text.trim_matches(is_py_space);
    let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
    {
        return None;
    }
    if !digits.chars().all(|c| c.is_ascii_digit() || c == '_') {
        return None;
    }
    let clean: String = digits.chars().filter(|c| *c != '_').collect();
    let n: i128 = clean.parse().ok()?;
    Some(if t.starts_with('-') { -n } else { n })
}

/// Python's `str.title()`: upper-case the first cased letter of each run of
/// cased letters and lower-case the rest.
pub fn title(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_cased = false;
    for c in s.chars() {
        let cased = c.is_lowercase() || c.is_uppercase();
        if prev_cased {
            out.extend(c.to_lowercase());
        } else {
            out.extend(c.to_uppercase());
        }
        prev_cased = cased;
    }
    out
}

/// `str(Path(p))`: drops empty and `.` components and trailing slashes.
pub fn norm_path(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    let rooted = s.starts_with('/');
    let parts: Vec<&str> = s
        .split('/')
        .filter(|c| !c.is_empty() && *c != ".")
        .collect();
    let body = parts.join("/");
    match (rooted, body.is_empty()) {
        (true, _) => PathBuf::from(format!("/{body}")),
        (false, true) => PathBuf::from("."),
        (false, false) => PathBuf::from(body),
    }
}

/// `Path(p).name`: the last component, or `""` for `.` and `/`.
pub fn path_name(p: &Path) -> String {
    let s = p.to_string_lossy();
    s.split('/')
        .rfind(|c| !c.is_empty() && *c != ".")
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(x: &str) -> Value {
        Value::Str(x.to_string())
    }

    #[test]
    fn repr_matches_python() {
        assert_eq!(py_repr(&s("a")), "'a'");
        assert_eq!(py_repr(&s("it's")), "\"it's\"");
        assert_eq!(py_repr(&s("it's \"x\"")), "'it\\'s \"x\"'");
        assert_eq!(py_repr(&s("a\nb\\")), "'a\\nb\\\\'");
        assert_eq!(py_repr(&s("\x0c")), "'\\x0c'");
        assert_eq!(py_repr(&Value::None), "None");
        assert_eq!(
            py_repr(&Value::List(vec![
                s("A"),
                Value::Int(-3),
                Value::List(vec![])
            ])),
            "['A', -3, []]"
        );
        assert_eq!(
            py_repr(&Value::Form {
                form: "PLUS".into(),
                args: vec![Value::Int(1), s("x")]
            }),
            "{'_form': 'PLUS', '_args': [1, 'x']}"
        );
    }

    #[test]
    fn python_int_cases() {
        assert_eq!(python_int("42"), Some(42));
        assert_eq!(python_int("-1"), Some(-1));
        assert_eq!(python_int("+5"), Some(5));
        assert_eq!(python_int("007"), Some(7));
        assert_eq!(python_int("1_000"), Some(1000));
        assert_eq!(python_int("\x0c5"), Some(5));
        assert_eq!(python_int("1__0"), None);
        assert_eq!(python_int("_1"), None);
        assert_eq!(python_int("-"), None);
        assert_eq!(python_int("1.5"), None);
        assert_eq!(python_int("P?NORTH"), None);
    }

    #[test]
    fn title_and_paths() {
        assert_eq!(title("zork1 the-game"), "Zork1 The-Game");
        assert_eq!(title("source"), "Source");
        assert_eq!(title("3d"), "3D");
        assert_eq!(norm_path(Path::new("./a//b/")), PathBuf::from("a/b"));
        assert_eq!(norm_path(Path::new("")), PathBuf::from("."));
        assert_eq!(norm_path(Path::new("/a/./b")), PathBuf::from("/a/b"));
        assert_eq!(path_name(Path::new("games/zork1/source/")), "source");
        assert_eq!(path_name(Path::new(".")), "");
        assert_eq!(path_name(Path::new("..")), "..");
    }
}
