use std::collections::{BTreeMap, HashMap};
use std::fmt;

/// Nesting deeper than this is refused, so a hostile file cannot cost more than it is worth.
const MAX_DEPTH: usize = 32;

/// A Lua value of the dialect the game writes. Strings are bytes, not UTF-8.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// `nil`.
    Nil,
    /// `true` or `false`.
    Bool(bool),
    /// A decimal number.
    Num(f64),
    /// A double-quoted string, escapes resolved, as bytes.
    Str(Vec<u8>),
    /// A table.
    Table(Table),
}

/// The value a missing key reads as.
static NIL: Value = Value::Nil;

/// A Lua table in source order. Positional items have their 1-based index, as a number, as key.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    /// Keys in source order.
    pub keys: Vec<Value>,
    /// Values, parallel to `keys`.
    pub vals: Vec<Value>,
}

impl Table {
    /// The value under the first string key `name`, or [`Value::Nil`].
    pub fn get(&self, name: &str) -> &Value {
        for (k, v) in self.keys.iter().zip(&self.vals) {
            if matches!(k, Value::Str(s) if s == name.as_bytes()) {
                return v;
            }
        }
        &NIL
    }

    /// The values under the keys 1, 2, 3 ... in order, stopping at the first gap. When a key
    /// repeats, the later entry wins.
    pub fn list(&self) -> Vec<&Value> {
        let mut by_index: HashMap<i64, &Value> = HashMap::new();
        for (k, v) in self.keys.iter().zip(&self.vals) {
            if let Value::Num(f) = k
                && f.fract() == 0.0
                && *f >= 1.0
                && *f < 9.0e18
            {
                by_index.insert(*f as i64, v);
            }
        }
        let mut out = Vec::new();
        let mut n = 1;
        while let Some(v) = by_index.get(&n) {
            out.push(*v);
            n += 1;
        }
        out
    }
}

/// Anything outside the dialect, including a file cut off in the middle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    message: String,
}

impl ParseError {
    fn new(message: impl Into<String>) -> ParseError {
        ParseError {
            message: message.into(),
        }
    }

    /// What was wrong, in words.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not a SavedVariables file: {}", self.message)
    }
}

impl std::error::Error for ParseError {}

type Res<T> = Result<T, ParseError>;

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    depth: usize,
}

/// Reads a whole file into its top-level assignments. A later assignment to the same name
/// replaces the earlier one.
///
/// The dialect: `Name = value` with an optional `;`, tables, `"..."` strings, decimal numbers,
/// `true`, `false`, `nil`, and `--` comments that run to the end of the line. Nothing is
/// executed. `[[`, single quotes and hexadecimal numbers are errors, and `--[[` is just a line
/// comment.
pub fn parse(src: &[u8]) -> Res<BTreeMap<String, Value>> {
    let mut p = Parser { s: src, i: 0, depth: 0 };
    let mut out = BTreeMap::new();
    loop {
        p.skip();
        if p.i >= p.s.len() {
            return Ok(out);
        }
        let name = p
            .ident()
            .ok_or_else(|| ParseError::new(format!("expected a name at offset {}", p.i)))?;
        p.skip();
        if !p.eat(b'=') {
            return Err(ParseError::new(format!("expected = after {name}")));
        }
        let v = p.value()?;
        out.insert(name, v);
        p.skip();
        p.eat(b';');
    }
}

fn is_ident_start(c: u8) -> bool {
    c == b'_' || ((c | 0x20) >= b'a' && (c | 0x20) <= b'z')
}

fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

impl Parser<'_> {
    fn eat(&mut self, c: u8) -> bool {
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    /// Passes whitespace (CR included) and `--` comments, which end at LF.
    fn skip(&mut self) {
        while let Some(&c) = self.s.get(self.i) {
            if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' {
                self.i += 1;
            } else if self.s[self.i..].starts_with(b"--") {
                while self.i < self.s.len() && self.s[self.i] != b'\n' {
                    self.i += 1;
                }
            } else {
                return;
            }
        }
    }

    fn ident(&mut self) -> Option<String> {
        let start = self.i;
        if !self.s.get(self.i).copied().is_some_and(is_ident_start) {
            return None;
        }
        while self
            .s
            .get(self.i)
            .copied()
            .is_some_and(|c| is_ident_start(c) || is_digit(c))
        {
            self.i += 1;
        }
        // Identifier bytes are ASCII.
        Some(String::from_utf8_lossy(&self.s[start..self.i]).into_owned())
    }

    fn value(&mut self) -> Res<Value> {
        self.skip();
        let Some(&c) = self.s.get(self.i) else {
            return Err(ParseError::new("file ends where a value was expected"));
        };
        if c == b'{' {
            self.table()
        } else if c == b'"' {
            self.quoted()
        } else if c == b'-' || c == b'.' || is_digit(c) {
            self.number()
        } else if is_ident_start(c) {
            let name = self.ident().unwrap_or_default();
            match name.as_str() {
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                "nil" => Ok(Value::Nil),
                _ => Err(ParseError::new(format!("unexpected name {name:?}"))),
            }
        } else {
            Err(ParseError::new(format!(
                "unexpected byte {c:#04x} at offset {}",
                self.i
            )))
        }
    }

    /// Scans `-?[0-9.]*([eE][+-]?[0-9]*)?` and converts it like Go's `ParseFloat`: a result out
    /// of range (`1e999`) is an error where Rust's parser would say infinity.
    fn number(&mut self) -> Res<Value> {
        let start = self.i;
        if self.s[self.i] == b'-' {
            self.i += 1;
        }
        while self.s.get(self.i).is_some_and(|&c| is_digit(c) || c == b'.') {
            self.i += 1;
        }
        if matches!(self.s.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.s.get(self.i), Some(b'+' | b'-')) {
                self.i += 1;
            }
            while self.s.get(self.i).is_some_and(|&c| is_digit(c)) {
                self.i += 1;
            }
        }
        let text = String::from_utf8_lossy(&self.s[start..self.i]);
        match text.parse::<f64>() {
            Ok(f) if f.is_finite() => Ok(Value::Num(f)),
            _ => Err(ParseError::new(format!("bad number {text:?}"))),
        }
    }

    fn quoted(&mut self) -> Res<Value> {
        let unclosed = || ParseError::new("string not closed");
        self.i += 1;
        let mut b: Vec<u8> = Vec::new();
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c == b'"' {
                self.i += 1;
                return Ok(Value::Str(b));
            }
            if c == b'\n' {
                return Err(unclosed());
            }
            if c != b'\\' {
                b.push(c);
                self.i += 1;
                continue;
            }
            self.i += 1;
            let mut e = *self.s.get(self.i).ok_or_else(unclosed)?;
            if e == b'\r' {
                // A backslash before a CRLF line break is one newline.
                e = b'\n';
                if self.s.get(self.i + 1) == Some(&b'\n') {
                    self.i += 1;
                }
            }
            if is_digit(e) {
                let mut n: u32 = 0;
                let mut j = self.i;
                while j < self.s.len() && j < self.i + 3 && is_digit(self.s[j]) {
                    n = n * 10 + u32::from(self.s[j] - b'0');
                    j += 1;
                }
                if n > 255 {
                    return Err(ParseError::new(format!("escape \\{n} out of range")));
                }
                b.push(n as u8);
                self.i = j;
                continue;
            }
            b.push(match e {
                b'n' => b'\n',
                b't' => b'\t',
                b'r' => b'\r',
                b'a' => 7,
                b'b' => 8,
                b'f' => 12,
                b'v' => 11,
                other => other,
            });
            self.i += 1;
        }
        Err(unclosed())
    }

    fn table(&mut self) -> Res<Value> {
        if self.depth >= MAX_DEPTH {
            return Err(ParseError::new(format!("tables nested deeper than {MAX_DEPTH}")));
        }
        self.depth += 1;
        let r = self.table_body();
        self.depth -= 1;
        r
    }

    fn table_body(&mut self) -> Res<Value> {
        self.i += 1; // {
        let mut t = Table::default();
        let mut pos = 0u32;
        loop {
            self.skip();
            let Some(&c) = self.s.get(self.i) else {
                return Err(ParseError::new("file ends inside a table"));
            };
            if self.eat(b'}') {
                return Ok(Value::Table(t));
            }
            let key = if c == b'[' {
                self.i += 1;
                let k = self.value()?;
                self.skip();
                if !self.eat(b']') {
                    return Err(ParseError::new(format!("expected ] at offset {}", self.i)));
                }
                self.expect_equals()?;
                k
            } else if is_ident_start(c) && self.ident_then_equals() {
                let k = self.ident().unwrap_or_default();
                self.expect_equals()?;
                Value::Str(k.into_bytes())
            } else {
                pos += 1;
                Value::Num(f64::from(pos))
            };
            let v = self.value()?;
            t.keys.push(key);
            t.vals.push(v);
            self.skip();
            if !self.eat(b',') {
                self.eat(b';');
            }
        }
    }

    /// Looks ahead: an identifier, then `=` that is not the start of `==`.
    fn ident_then_equals(&mut self) -> bool {
        let save = self.i;
        let ok = self.ident().is_some() && {
            self.skip();
            self.s.get(self.i) == Some(&b'=') && !self.s[self.i..].starts_with(b"==")
        };
        self.i = save;
        ok
    }

    fn expect_equals(&mut self) -> Res<()> {
        self.skip();
        if self.eat(b'=') {
            Ok(())
        } else {
            Err(ParseError::new(format!("expected = at offset {}", self.i)))
        }
    }
}
