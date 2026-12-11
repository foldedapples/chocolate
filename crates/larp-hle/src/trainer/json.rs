//! A reader of JSON for the community packs (`packs.rs`): the whole
//! grammar, nothing kept of where a value stood but a path for a mistake's
//! message. Numbers are `f64`; an object keeps its members in file order.

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Json {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub(super) fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub(super) fn text(&self) -> Option<&str> {
        match self {
            Json::Text(s) => Some(s),
            _ => None,
        }
    }

    pub(super) fn number(&self) -> Option<f64> {
        match self {
            Json::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub(super) fn list(&self) -> Option<&[Json]> {
        match self {
            Json::List(l) => Some(l),
            _ => None,
        }
    }

    pub(super) fn members(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Object(m) => Some(m),
            _ => None,
        }
    }

    /// What the value is, for a mistake's message.
    pub(super) fn kind(&self) -> &'static str {
        match self {
            Json::Null => "null",
            Json::Bool(_) => "true/false",
            Json::Number(_) => "a number",
            Json::Text(_) => "text",
            Json::List(_) => "a list",
            Json::Object(_) => "an object",
        }
    }
}

/// The deepest nesting read: a file deeper than this is refused.
const DEEPEST: usize = 32;

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

/// `text` as JSON, or what is wrong with it and at which line.
pub(super) fn parse(text: &str) -> Result<Json, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut r = Reader { bytes: text.as_bytes(), at: 0 };
    let wrong = |r: &Reader, what: String| {
        let line = 1 + r.bytes[..r.at.min(r.bytes.len())].iter().filter(|b| **b == b'\n').count();
        format!("line {line}: {what}")
    };
    let value = match r.value(0) {
        Ok(v) => v,
        Err(e) => return Err(wrong(&r, e)),
    };
    r.space();
    if r.at != r.bytes.len() {
        return Err(wrong(&r, "text after the end of the value".into()));
    }
    Ok(value)
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.bytes.get(self.at).is_some_and(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r')) {
            self.at += 1;
        }
    }

    fn eat(&mut self, word: &str) -> bool {
        let is = self.bytes[self.at..].starts_with(word.as_bytes());
        if is {
            self.at += word.len();
        }
        is
    }

    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > DEEPEST {
            return Err("nested too deeply".into());
        }
        self.space();
        match self.bytes.get(self.at).copied() {
            None => Err("the file ends where a value should be".into()),
            Some(b'{') => {
                self.at += 1;
                let mut members: Vec<(String, Json)> = Vec::new();
                loop {
                    self.space();
                    if self.eat("}") {
                        break;
                    }
                    if !members.is_empty() {
                        if !self.eat(",") {
                            return Err("a comma or } expected".into());
                        }
                        self.space();
                    }
                    if self.bytes.get(self.at) != Some(&b'"') {
                        return Err("a member's name in quotes expected".into());
                    }
                    let name = self.string()?;
                    self.space();
                    if !self.eat(":") {
                        return Err(format!("a colon expected after \"{name}\""));
                    }
                    if members.iter().any(|(k, _)| *k == name) {
                        return Err(format!("\"{name}\" is given twice"));
                    }
                    let value = self.value(depth + 1)?;
                    members.push((name, value));
                }
                Ok(Json::Object(members))
            }
            Some(b'[') => {
                self.at += 1;
                let mut list = Vec::new();
                loop {
                    self.space();
                    if self.eat("]") {
                        break;
                    }
                    if !list.is_empty() && !self.eat(",") {
                        return Err("a comma or ] expected".into());
                    }
                    list.push(self.value(depth + 1)?);
                }
                Ok(Json::List(list))
            }
            Some(b'"') => self.string().map(Json::Text),
            Some(b't') if self.eat("true") => Ok(Json::Bool(true)),
            Some(b'f') if self.eat("false") => Ok(Json::Bool(false)),
            Some(b'n') if self.eat("null") => Ok(Json::Null),
            Some(b'-' | b'0'..=b'9') => {
                let start = self.at;
                while self.bytes.get(self.at).is_some_and(|b| matches!(b, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
                    self.at += 1;
                }
                let text = std::str::from_utf8(&self.bytes[start..self.at]).unwrap_or("");
                text.parse::<f64>().ok().filter(|n| n.is_finite()).map(Json::Number).ok_or_else(|| format!("{text} is not a number"))
            }
            Some(_) => Err("a value expected".into()),
        }
    }

    /// The string that starts at the quote the reader is on.
    fn string(&mut self) -> Result<String, String> {
        self.at += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let Some(&b) = self.bytes.get(self.at) else { return Err("the file ends inside quotes".into()) };
            self.at += 1;
            match b {
                b'"' => break,
                b'\\' => {
                    let Some(&e) = self.bytes.get(self.at) else { return Err("the file ends inside quotes".into()) };
                    self.at += 1;
                    let c = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut unit = self.hex4()?;
                            // A pair of surrogates is one character.
                            if (0xD800..0xDC00).contains(&unit) && self.eat("\\u") {
                                let low = self.hex4()?;
                                if (0xDC00..0xE000).contains(&low) {
                                    unit = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                                }
                            }
                            char::from_u32(unit).ok_or("a \\u escape that is no character")?
                        }
                        _ => return Err("an escape JSON does not have".into()),
                    };
                    out.extend(c.encode_utf8(&mut [0; 4]).as_bytes());
                }
                0..=0x1f => return Err("a control character inside quotes".into()),
                _ => out.push(b),
            }
        }
        String::from_utf8(out).map_err(|_| "text that is not UTF-8".into())
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let digits = self.bytes.get(self.at..self.at + 4).and_then(|d| std::str::from_utf8(d).ok()).ok_or("a \\u escape cut short")?;
        self.at += 4;
        u32::from_str_radix(digits, 16).map_err(|_| "a \\u escape that is not four hex digits".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_read() {
        let j = parse("\u{feff}{\"a\": [1, -2.5e1, true, null], \"b\": {\"c\": \"x\\n\\u00e9\\ud83d\\ude00\"}}").unwrap();
        assert_eq!(j.get("a").unwrap().list().unwrap(), [Json::Number(1.0), Json::Number(-25.0), Json::Bool(true), Json::Null]);
        assert_eq!(j.get("b").unwrap().get("c").unwrap().text(), Some("x\n\u{e9}\u{1f600}"));
        assert_eq!(parse("[]").unwrap(), Json::List(Vec::new()));
    }

    #[test]
    fn mistakes_name_their_line() {
        assert_eq!(parse("{\n\"a\": 1,\n\"a\": 2}").unwrap_err(), "line 3: \"a\" is given twice");
        assert_eq!(parse("{\"a\" 1}").unwrap_err(), "line 1: a colon expected after \"a\"");
        assert_eq!(parse("[1 2]").unwrap_err(), "line 1: a comma or ] expected");
        assert_eq!(parse("{} x").unwrap_err(), "line 1: text after the end of the value");
        assert_eq!(parse("\"a").unwrap_err(), "line 1: the file ends inside quotes");
        assert_eq!(parse("1e999").unwrap_err(), "line 1: 1e999 is not a number");
        assert!(parse(&"[".repeat(40)).unwrap_err().contains("nested too deeply"));
        assert_eq!(parse("").unwrap_err(), "line 1: the file ends where a value should be");
    }
}
