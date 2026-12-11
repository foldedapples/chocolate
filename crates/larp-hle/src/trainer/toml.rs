//! A small reader for the subset of TOML the menu's files use: comments,
//! `key = value` lines, `[table]` and `[[array of tables]]` headers, and
//! values that are strings (basic and literal), integers (decimal, `0x`,
//! `0b`, `_` between digits), floats, booleans, arrays (over several
//! lines, a comma after the last item allowed) and inline tables. No
//! dates, no multi-line strings, no dotted keys. The workspace has no TOML
//! crate, and the files are ours.

use std::fmt;

/// A value, and for a table the line each key was set on.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Array(Vec<Value>),
    Table(Table),
}

/// A table: its keys in the order they were given.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    /// The line its header was on (0 for the root and inline tables).
    pub line: usize,
    pub entries: Vec<(String, Value, usize)>,
}

impl Table {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.entries.iter().find(|(k, _, _)| k == key).map(|(_, v, _)| v)
    }

    /// The line `key` was set on.
    #[cfg(test)]
    pub fn line_of(&self, key: &str) -> Option<usize> {
        self.entries.iter().find(|(k, _, _)| k == key).map(|(_, _, l)| *l)
    }

    /// The tables of the array of tables `key` (`[[key]]`).
    #[cfg(test)]
    pub fn tables(&self, key: &str) -> Vec<&Table> {
        match self.get(key) {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|v| match v {
                    Value::Table(t) => Some(t),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    #[cfg(test)]
    pub fn table(&self, key: &str) -> Option<&Table> {
        match self.get(key) {
            Some(Value::Table(t)) => Some(t),
            _ => None,
        }
    }

    fn set(&mut self, key: String, value: Value, line: usize) -> Result<(), Error> {
        if self.get(&key).is_some() {
            return Err(Error { line, what: format!("`{key}` is given twice") });
        }
        self.entries.push((key, value, line));
        Ok(())
    }
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    /// An integer or a float, as a float.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }

}

/// What is wrong, and on which line (from 1).
#[derive(Debug, Clone, PartialEq)]
pub struct Error {
    pub line: usize,
    pub what: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.what)
    }
}

/// The most arrays and inline tables a value may sit inside.
const DEEPEST: usize = 32;

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
    line: usize,
}

impl Reader<'_> {
    fn error<T>(&self, what: impl Into<String>) -> Result<T, Error> {
        Err(Error { line: self.line, what: what.into() })
    }

    fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let c = self.peek()?;
        self.at += 1;
        if c == b'\n' {
            self.line += 1;
        }
        Some(c)
    }

    /// Past spaces and tabs (and newlines and comments, if `lines`).
    fn skip(&mut self, lines: bool) {
        while let Some(c) = self.peek() {
            match c {
                b' ' | b'\t' | b'\r' => {
                    self.bump();
                }
                b'\n' if lines => {
                    self.bump();
                }
                b'#' if lines => {
                    while self.peek().is_some_and(|c| c != b'\n') {
                        self.bump();
                    }
                }
                _ => break,
            }
        }
    }

    /// The rest of the line holds nothing but a comment.
    fn end_of_line(&mut self) -> Result<(), Error> {
        self.skip(false);
        match self.peek() {
            None | Some(b'\n') => Ok(()),
            Some(b'#') => {
                while self.peek().is_some_and(|c| c != b'\n') {
                    self.bump();
                }
                Ok(())
            }
            Some(c) => self.error(format!("`{}` after the value: one `key = value` a line", c as char)),
        }
    }

    fn key(&mut self) -> Result<String, Error> {
        self.skip(false);
        match self.peek() {
            Some(b'"') => self.basic(),
            Some(b'\'') => self.literal(),
            _ => {
                let from = self.at;
                while self.peek().is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') {
                    self.bump();
                }
                if from == self.at {
                    return self.error("a key was expected");
                }
                Ok(String::from_utf8_lossy(&self.text[from..self.at]).into_owned())
            }
        }
    }

    fn basic(&mut self) -> Result<String, Error> {
        self.bump();
        let mut out = Vec::new();
        loop {
            match self.bump() {
                None | Some(b'\n') => return self.error("a string is not closed on its line"),
                Some(b'"') => break,
                Some(b'\\') => match self.bump() {
                    Some(b'n') => out.push(b'\n'),
                    Some(b't') => out.push(b'\t'),
                    Some(b'r') => out.push(b'\r'),
                    Some(b'"') => out.push(b'"'),
                    Some(b'\\') => out.push(b'\\'),
                    Some(b'u') => {
                        let hex = self.text.get(self.at..self.at + 4).unwrap_or_default();
                        let code = std::str::from_utf8(hex)
                            .ok()
                            .and_then(|h| u32::from_str_radix(h, 16).ok())
                            .and_then(char::from_u32);
                        let Some(c) = code else { return self.error("a bad \\u escape") };
                        self.at += 4;
                        out.extend_from_slice(c.to_string().as_bytes());
                    }
                    _ => return self.error("an unknown escape in a string"),
                },
                Some(c) => out.push(c),
            }
        }
        String::from_utf8(out).or_else(|_| self.error("a string that is not UTF-8"))
    }

    fn literal(&mut self) -> Result<String, Error> {
        self.bump();
        let from = self.at;
        loop {
            match self.bump() {
                None | Some(b'\n') => return self.error("a string is not closed on its line"),
                Some(b'\'') => break,
                Some(_) => {}
            }
        }
        String::from_utf8(self.text[from..self.at - 1].to_vec()).or_else(|_| self.error("a string that is not UTF-8"))
    }

    fn value(&mut self, depth: usize) -> Result<Value, Error> {
        // Arrays and inline tables nest by recursion: a file of `[[[[…` would
        // overflow the stack at every start, before the title runs.
        if depth > DEEPEST {
            return self.error(format!("values nest more than {DEEPEST} deep"));
        }
        self.skip(false);
        match self.peek() {
            Some(b'"') => self.basic().map(Value::Str),
            Some(b'\'') => self.literal().map(Value::Str),
            Some(b'[') => {
                self.bump();
                let mut items = Vec::new();
                loop {
                    self.skip(true);
                    if self.peek() == Some(b']') {
                        self.bump();
                        break;
                    }
                    items.push(self.value(depth + 1)?);
                    self.skip(true);
                    match self.bump() {
                        Some(b',') => {}
                        Some(b']') => break,
                        _ => return self.error("an array's items are split by commas and it ends with `]`"),
                    }
                }
                Ok(Value::Array(items))
            }
            Some(b'{') => {
                self.bump();
                let mut table = Table::default();
                self.skip(false);
                if self.peek() == Some(b'}') {
                    self.bump();
                    return Ok(Value::Table(table));
                }
                loop {
                    let key = self.key()?;
                    self.skip(false);
                    if self.bump() != Some(b'=') {
                        return self.error(format!("`=` was expected after `{key}`"));
                    }
                    let v = self.value(depth + 1)?;
                    let line = self.line;
                    table.set(key, v, line)?;
                    self.skip(false);
                    match self.bump() {
                        Some(b',') => {}
                        Some(b'}') => break,
                        _ => return self.error("an inline table's items are split by commas and it ends with `}`"),
                    }
                }
                Ok(Value::Table(table))
            }
            _ => {
                let from = self.at;
                while self
                    .peek()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'+' | b'.'))
                {
                    self.bump();
                }
                let word = String::from_utf8_lossy(&self.text[from..self.at]).into_owned();
                scalar(&word).ok_or(()).or_else(|()| {
                    self.error(if word.is_empty() { "a value was expected".to_owned() } else { format!("`{word}` is not a value") })
                })
            }
        }
    }
}

/// A bare value: a boolean, an integer or a float.
fn scalar(word: &str) -> Option<Value> {
    match word {
        "true" => return Some(Value::Bool(true)),
        "false" => return Some(Value::Bool(false)),
        "inf" | "+inf" => return Some(Value::Float(f64::INFINITY)),
        "-inf" => return Some(Value::Float(f64::NEG_INFINITY)),
        "" => return None,
        _ => {}
    }
    // Underscores only between digits.
    let bytes = word.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'_' && !(i > 0 && i + 1 < bytes.len() && bytes[i - 1].is_ascii_hexdigit() && bytes[i + 1].is_ascii_hexdigit()) {
            return None;
        }
    }
    let clean = word.replace('_', "");
    let (negative, digits) = match clean.as_bytes()[0] {
        b'-' => (true, &clean[1..]),
        b'+' => (false, &clean[1..]),
        _ => (false, clean.as_str()),
    };
    let radix = |prefix: &str, radix: u32| {
        digits.strip_prefix(prefix).and_then(|d| {
            let v = i64::from_str_radix(d, radix).ok().or_else(|| u64::from_str_radix(d, radix).ok().map(|u| u as i64))?;
            Some(Value::Int(if negative { v.wrapping_neg() } else { v }))
        })
    };
    if let Some(v) = radix("0x", 16).or_else(|| radix("0b", 2)).or_else(|| radix("0o", 8)) {
        return Some(v);
    }
    if !digits.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'-' | b'+')) {
        return None;
    }
    if digits.bytes().all(|c| c.is_ascii_digit()) {
        return clean.parse::<i64>().ok().map(Value::Int);
    }
    clean.parse::<f64>().ok().map(Value::Float)
}

/// Reads a whole file. The root table holds each `[table]` as a table
/// value and each `[[name]]` as an array of tables.
pub fn parse(text: &str) -> Result<Table, Error> {
    let mut r = Reader { text: text.as_bytes(), at: 0, line: 1 };
    let mut root = Table::default();
    // Where `key = value` lines go: the root, a table, or the last table
    // of an array of tables.
    #[derive(Clone)]
    enum Into {
        Root,
        Table(String),
        Last(String),
    }
    let mut into = Into::Root;
    loop {
        r.skip(true);
        let Some(c) = r.peek() else { break };
        let line = r.line;
        if c == b'[' {
            r.bump();
            let array = r.peek() == Some(b'[');
            if array {
                r.bump();
            }
            let name = r.key()?;
            r.skip(false);
            let close: &[u8] = if array { b"]]" } else { b"]" };
            if !r.text[r.at..].starts_with(close) {
                return r.error(format!("`{}` was expected after `{name}`", String::from_utf8_lossy(close)));
            }
            r.at += close.len();
            r.end_of_line()?;
            let fresh = Table { line, entries: Vec::new() };
            if array {
                match root.entries.iter_mut().find(|(k, _, _)| *k == name) {
                    Some((_, Value::Array(items), _)) => items.push(Value::Table(fresh)),
                    Some(_) => return Err(Error { line, what: format!("`{name}` is both a value and an array of tables") }),
                    None => root.set(name.clone(), Value::Array(vec![Value::Table(fresh)]), line)?,
                }
                into = Into::Last(name);
            } else {
                root.set(name.clone(), Value::Table(fresh), line)?;
                into = Into::Table(name);
            }
            continue;
        }
        let key = r.key()?;
        r.skip(false);
        if r.bump() != Some(b'=') {
            return Err(Error { line, what: format!("`=` was expected after `{key}`") });
        }
        let value = r.value(0)?;
        r.end_of_line()?;
        let table = match &into {
            Into::Root => &mut root,
            Into::Table(name) | Into::Last(name) => {
                let Some((_, v, _)) = root.entries.iter_mut().find(|(k, _, _)| k == name) else {
                    unreachable!("the header made it")
                };
                match v {
                    Value::Table(t) => t,
                    Value::Array(items) => match items.last_mut() {
                        Some(Value::Table(t)) => t,
                        _ => unreachable!("the header pushed a table"),
                    },
                    _ => unreachable!("the header made a table"),
                }
            }
        };
        table.set(key, value, line)?;
    }
    Ok(root)
}

/// A string as a TOML basic string.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalars() {
        let t = parse("a = 1\nb = -0x10\nc = 1_000\nd = 2.5\ne = true\nf = 'x\\y'\ng = \"q\\\"\\u0041\"\nh = 1e3\n").unwrap();
        assert_eq!(t.get("a"), Some(&Value::Int(1)));
        assert_eq!(t.get("b"), Some(&Value::Int(-16)));
        assert_eq!(t.get("c"), Some(&Value::Int(1000)));
        assert_eq!(t.get("d"), Some(&Value::Float(2.5)));
        assert_eq!(t.get("e"), Some(&Value::Bool(true)));
        assert_eq!(t.get("f"), Some(&Value::Str("x\\y".into())));
        assert_eq!(t.get("g"), Some(&Value::Str("q\"A".into())));
        assert_eq!(t.get("h"), Some(&Value::Float(1000.0)));
        assert_eq!(t.line_of("c"), Some(3));
    }

    #[test]
    fn large_hex_is_bits() {
        let t = parse("a = 0xFFFFFFFFFFFFFFFF").unwrap();
        assert_eq!(t.get("a"), Some(&Value::Int(-1)));
    }

    #[test]
    fn tables_and_arrays() {
        let text = "# top\nformat = 1\n[meta]\ngame = \"x\" # trailing\n\n[[cheat]]\nid = \"a\"\nbytes = [1, 2,\n  3, # c\n]\n[[cheat]]\nid = \"b\"\ncall = { rva = 0x10, args = [] }\n";
        let t = parse(text).unwrap();
        assert_eq!(t.get("format"), Some(&Value::Int(1)));
        assert_eq!(t.table("meta").unwrap().get("game"), Some(&Value::Str("x".into())));
        let cheats = t.tables("cheat");
        assert_eq!(cheats.len(), 2);
        assert_eq!(cheats[0].line, 6);
        assert_eq!(cheats[0].get("bytes"), Some(&Value::Array(vec![Value::Int(1), Value::Int(2), Value::Int(3)])));
        let call = match cheats[1].get("call") {
            Some(Value::Table(t)) => t,
            other => panic!("{other:?}"),
        };
        assert_eq!(call.get("rva"), Some(&Value::Int(16)));
        assert_eq!(call.get("args"), Some(&Value::Array(Vec::new())));
    }

    #[test]
    fn deep_nesting_is_an_error_not_a_stack_overflow() {
        let deep = format!("x = {}1{}", "[".repeat(200_000), "]".repeat(200_000));
        assert!(parse(&deep).unwrap_err().what.contains("nest"));
        let tables = format!("x = {}1{}", "{a = ".repeat(100_000), "}".repeat(100_000));
        assert!(parse(&tables).is_err());
        let ok = format!("x = {}1{}", "[".repeat(DEEPEST), "]".repeat(DEEPEST));
        assert!(parse(&ok).is_ok());
    }

    #[test]
    fn errors_have_lines() {
        assert_eq!(parse("a = 1\na = 2").unwrap_err().line, 2);
        assert_eq!(parse("\n\nx = [1 2]").unwrap_err().line, 3);
        assert_eq!(parse("x = \"open").unwrap_err().line, 1);
        assert!(parse("x = 1 y = 2").is_err());
        assert!(parse("[a\nx = 1").is_err());
        assert!(parse("x = 1__0").is_err());
        assert!(parse("x = nope").is_err());
        assert!(parse("[t]\n[t]").is_err());
    }

    #[test]
    fn quote_round_trips() {
        let s = "a \"b\" \\ c\n";
        let t = parse(&format!("k = {}", quote(s))).unwrap();
        assert_eq!(t.get("k").unwrap().as_str(), Some(s));
    }
}
