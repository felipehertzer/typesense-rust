//! The Snowball tokeniser (snowball compiler/tokeniser.c at v31's pin 2c40f9d8): names, numbers, symbols,
//! literal strings with `stringescapes` and `stringdef` macros (handled here, as the compiler does), comments.

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Tok {
    Name(String),
    /// A literal string, as bytes (UTF-8).
    Str(Vec<u8>),
    Num(i32),
    /// A keyword or a symbol (syswords.h).
    Kw(&'static str),
}

const WORDS: &[&str] = &[
    "as",
    "do",
    "or",
    "and",
    "for",
    "get",
    "hex",
    "hop",
    "len",
    "non",
    "not",
    "set",
    "try",
    "fail",
    "goto",
    "loop",
    "next",
    "size",
    "test",
    "true",
    "among",
    "false",
    "lenof",
    "limit",
    "unset",
    "atmark",
    "attach",
    "cursor",
    "define",
    "delete",
    "gopast",
    "insert",
    "maxint",
    "minint",
    "repeat",
    "sizeof",
    "tomark",
    "atleast",
    "atlimit",
    "decimal",
    "reverse",
    "setmark",
    "strings",
    "tolimit",
    "booleans",
    "integers",
    "routines",
    "setlimit",
    "backwards",
    "externals",
    "groupings",
    "stringdef",
    "substring",
    "backwardmode",
    "stringescapes",
];

const SYMBOLS2: &[&str] = &["!=", "*=", "+=", "-=", "->", "/=", "<+", "<-", "<=", "==", "=>", ">="];
const SYMBOLS1: &[&str] = &["$", "(", ")", "*", "+", "-", "/", "<", "=", ">", "?", "[", "]"];

struct Lexer<'a> {
    p: &'a [u8],
    c: usize,
    m_start: Option<u8>,
    m_end: u8,
    macros: HashMap<Vec<u8>, Vec<u8>>,
}

fn utf8(cp: u32, out: &mut Vec<u8>) {
    if let Some(ch) = char::from_u32(cp) {
        let mut buf = [0u8; 4];
        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
    }
}

impl Lexer<'_> {
    fn err(&self, m: &str) -> String {
        let line = self.p[..self.c.min(self.p.len())].iter().filter(|&&b| b == b'\n').count() + 1;
        format!("line {line}: {m}")
    }

    fn skip_space_and_comments(&mut self) {
        loop {
            while self.c < self.p.len() && self.p[self.c].is_ascii_whitespace() {
                self.c += 1;
            }
            if self.p[self.c..].starts_with(b"//") {
                while self.c < self.p.len() && self.p[self.c] != b'\n' {
                    self.c += 1;
                }
                continue;
            }
            if self.p[self.c..].starts_with(b"/*") {
                self.c += 2;
                while self.c < self.p.len() && !self.p[self.c..].starts_with(b"*/") {
                    self.c += 1;
                }
                self.c = (self.c + 2).min(self.p.len());
                continue;
            }
            return;
        }
    }

    /// `read_literal_string`: after the opening `'`.
    fn literal(&mut self) -> Result<Vec<u8>, String> {
        let mut b = Vec::new();
        loop {
            if self.c >= self.p.len() || self.p[self.c] == b'\n' {
                return Err(self.err("string literal not terminated"));
            }
            let ch = self.p[self.c];
            self.c += 1;
            if Some(ch) == self.m_start {
                let c0 = self.c;
                let mut newlines = false;
                let mut all_white = true;
                loop {
                    if self.c >= self.p.len() || (self.p[self.c] == b'\n' && !all_white) {
                        return Err(self.err("string literal not terminated"));
                    }
                    let ch = self.p[self.c];
                    if ch == b'\n' {
                        newlines = true;
                    }
                    self.c += 1;
                    if ch == self.m_end {
                        break;
                    }
                    if !ch.is_ascii_whitespace() {
                        all_white = false;
                    }
                }
                if newlines {
                    continue;
                }
                let name = &self.p[c0..self.c - 1];
                if let Some(v) = self.macros.get(name) {
                    b.extend_from_slice(v);
                } else if name.len() == 1 && (name[0] == b'\'' || Some(name[0]) == self.m_start) {
                    b.push(name[0]);
                } else if name.len() >= 3 && name.starts_with(b"U+") {
                    let hex = std::str::from_utf8(&name[2..]).map_err(|_| self.err("bad U+ escape"))?;
                    let cp = u32::from_str_radix(hex, 16).map_err(|_| self.err("Bad hex digit following U+"))?;
                    utf8(cp, &mut b);
                } else {
                    return Err(self.err(&format!("string macro '{}' undeclared", String::from_utf8_lossy(name))));
                }
            } else if ch == b'\'' {
                return Ok(b);
            } else {
                b.push(ch);
            }
        }
    }

    /// `read_chars`: a stringdef name, the non-space run.
    fn chars(&mut self) -> Vec<u8> {
        self.skip_space_and_comments();
        let c0 = self.c;
        while self.c < self.p.len() && !self.p[self.c].is_ascii_whitespace() {
            self.c += 1;
        }
        self.p[c0..self.c].to_vec()
    }

    fn next_raw(&mut self) -> Result<Option<Tok>, String> {
        self.skip_space_and_comments();
        if self.c >= self.p.len() {
            return Ok(None);
        }
        let ch = self.p[self.c];
        if ch.is_ascii_alphabetic() {
            let c0 = self.c;
            while self.c < self.p.len() && (self.p[self.c].is_ascii_alphanumeric() || self.p[self.c] == b'_') {
                self.c += 1;
            }
            let w = std::str::from_utf8(&self.p[c0..self.c]).unwrap_or("");
            return Ok(Some(match WORDS.iter().find(|k| **k == w) {
                Some(k) => Tok::Kw(k),
                None => Tok::Name(w.to_string()),
            }));
        }
        if ch.is_ascii_digit() {
            let mut v: i32 = 0;
            while self.c < self.p.len() && self.p[self.c].is_ascii_digit() {
                v = v.wrapping_mul(10).wrapping_add(i32::from(self.p[self.c] - b'0'));
                self.c += 1;
            }
            return Ok(Some(Tok::Num(v)));
        }
        if ch == b'\'' {
            self.c += 1;
            return Ok(Some(Tok::Str(self.literal()?)));
        }
        for s in SYMBOLS2.iter().chain(SYMBOLS1) {
            if self.p[self.c..].starts_with(s.as_bytes()) {
                self.c += s.len();
                return Ok(Some(Tok::Kw(s)));
            }
        }
        Err(self.err(&format!("'{}' unknown", ch as char)))
    }

    /// The literal of a `stringdef`, converted from numbers for `hex` / `decimal`.
    fn numeric(&self, s: &[u8], base: u32) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        for part in s.split(u8::is_ascii_whitespace).filter(|p| !p.is_empty()) {
            let t = std::str::from_utf8(part).map_err(|_| self.err("bad number"))?;
            let cp = u32::from_str_radix(t, base).map_err(|_| self.err("bad number"))?;
            utf8(cp, &mut out);
        }
        Ok(out)
    }
}

/// Every token of `src`, with `stringescapes` and `stringdef` applied and left out.
pub fn tokens(src: &str) -> Result<Vec<Tok>, String> {
    let mut lx = Lexer { p: src.as_bytes(), c: 0, m_start: None, m_end: 0, macros: HashMap::new() };
    let mut out = Vec::new();
    while let Some(t) = lx.next_raw()? {
        match t {
            Tok::Kw("stringescapes") => {
                lx.skip_space_and_comments();
                let a = lx.p.get(lx.c).copied().ok_or_else(|| lx.err("stringescapes"))?;
                lx.c += 1;
                lx.skip_space_and_comments();
                let b = lx.p.get(lx.c).copied().ok_or_else(|| lx.err("stringescapes"))?;
                lx.c += 1;
                lx.m_start = Some(a);
                lx.m_end = b;
            }
            Tok::Kw("stringdef") => {
                let name = lx.chars();
                let mut t = lx.next_raw()?;
                let mut base = 0;
                if t == Some(Tok::Kw("hex")) {
                    base = 16;
                    t = lx.next_raw()?;
                } else if t == Some(Tok::Kw("decimal")) {
                    base = 10;
                    t = lx.next_raw()?;
                }
                let Some(Tok::Str(v)) = t else { return Err(lx.err("string omitted after stringdef")) };
                let v = if base > 0 { lx.numeric(&v, base)? } else { v };
                lx.macros.insert(name, v);
            }
            t => out.push(t),
        }
    }
    Ok(out)
}
