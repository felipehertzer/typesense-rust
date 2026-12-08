//! `nlohmann::json::parse` as v31 calls it on request bodies and import lines (nlohmann 3.11.2,
//! include/json.hpp: `lexer` 7366-8924, `parser::sax_parse_internal` 12280, `exception_message` 12578),
//! and the `error_handler_t::ignore` dump v31 gives every write request (`http_req::to_json`).
//!
//! serde_json reads the same grammar but differs from nlohmann in what it accepts and in what it says:
//! - nlohmann skips a leading UTF-8 BOM and stops at a NUL byte between tokens (`{"a":1}\0junk` parses);
//! - `-0` is nlohmann's integer 0, serde_json's float -0.0 (an int32 field accepts one, not the other);
//! - on a failure the client sees nlohmann's `what()`: position, context, token and `last read`.
//!
//! [`parse`] therefore tries serde_json first (the common case, unchanged speed) and falls back to this
//! port of nlohmann's lexer and parser, which builds the value or the error exactly as v31 does.

use serde_json::{Map, Number, Value};
use std::borrow::Cow;
use std::fmt::Write as _;

/// `nlohmann::json::parse(input)`: the value, or `e.what()` of the exception it throws.
pub fn parse(input: &[u8]) -> Result<Value, String> {
    match serde_json::from_slice::<Value>(input) {
        Ok(v) if !has_negative_zero(&v) => Ok(v),
        _ => Parser::new(input).parse(),
    }
}

/// `e.what()` when nlohmann rejects `input`.
pub fn error(input: &[u8]) -> Option<String> {
    Parser::new(input).parse().err()
}

/// nlohmann `dump(…, error_handler_t::ignore)` of a string: ill-formed UTF-8 is left out. nlohmann's decoder
/// drops a byte that cannot start a sequence and re-reads one that breaks a sequence, which leaves out the
/// same bytes as Rust's maximal invalid subparts (`utf8_chunks`).
pub fn drop_invalid_utf8(bytes: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(s) => Cow::Borrowed(s),
        Err(_) => Cow::Owned(bytes.utf8_chunks().map(|c| c.valid()).collect()),
    }
}

fn has_negative_zero(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_f64().is_some_and(|f| f == 0.0 && f.is_sign_negative()) && n.is_f64(),
        Value::Array(a) => a.iter().any(has_negative_zero),
        Value::Object(m) => m.values().any(has_negative_zero),
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tok {
    Uninitialized,
    LiteralTrue,
    LiteralFalse,
    LiteralNull,
    ValueString,
    ValueUnsigned,
    ValueInteger,
    ValueFloat,
    BeginArray,
    BeginObject,
    EndArray,
    EndObject,
    NameSeparator,
    ValueSeparator,
    ParseError,
    EndOfInput,
    LiteralOrValue,
}

/// `lexer::token_type_name`.
fn token_type_name(t: Tok) -> &'static str {
    match t {
        Tok::Uninitialized => "<uninitialized>",
        Tok::LiteralTrue => "true literal",
        Tok::LiteralFalse => "false literal",
        Tok::LiteralNull => "null literal",
        Tok::ValueString => "string literal",
        Tok::ValueUnsigned | Tok::ValueInteger | Tok::ValueFloat => "number literal",
        Tok::BeginArray => "'['",
        Tok::BeginObject => "'{'",
        Tok::EndArray => "']'",
        Tok::EndObject => "'}'",
        Tok::NameSeparator => "':'",
        Tok::ValueSeparator => "','",
        Tok::ParseError => "<parse error>",
        Tok::EndOfInput => "end of input",
        Tok::LiteralOrValue => "'[', '{', or a literal",
    }
}

const EOF: i32 = -1;

struct Lexer<'a> {
    input: &'a [u8],
    at: usize,
    current: i32,
    next_unget: bool,
    chars_read_total: usize,
    chars_read_current_line: usize,
    lines_read: usize,
    /// The bytes read since the last `reset` (the "last read" of an error).
    token_string: Vec<u8>,
    /// A string token's decoded bytes, or a number token's text.
    token_buffer: Vec<u8>,
    error_message: &'static str,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self {
            input,
            at: 0,
            current: EOF,
            next_unget: false,
            chars_read_total: 0,
            chars_read_current_line: 0,
            lines_read: 0,
            token_string: Vec::new(),
            token_buffer: Vec::new(),
            error_message: "",
        }
    }

    fn get(&mut self) -> i32 {
        self.chars_read_total += 1;
        self.chars_read_current_line += 1;
        if self.next_unget {
            self.next_unget = false;
        } else {
            self.current = match self.input.get(self.at) {
                Some(b) => {
                    self.at += 1;
                    i32::from(*b)
                }
                None => EOF,
            };
        }
        if self.current != EOF {
            self.token_string.push(self.current as u8);
        }
        if self.current == i32::from(b'\n') {
            self.lines_read += 1;
            self.chars_read_current_line = 0;
        }
        self.current
    }

    fn unget(&mut self) {
        self.next_unget = true;
        self.chars_read_total -= 1;
        if self.chars_read_current_line == 0 {
            if self.lines_read > 0 {
                self.lines_read -= 1;
            }
        } else {
            self.chars_read_current_line -= 1;
        }
        if self.current != EOF {
            self.token_string.pop();
        }
    }

    fn reset(&mut self) {
        self.token_buffer.clear();
        self.token_string.clear();
        if self.current != EOF {
            self.token_string.push(self.current as u8);
        }
    }

    fn add(&mut self, c: i32) {
        self.token_buffer.push(c as u8);
    }

    fn add_codepoint(&mut self, cp: u32) {
        let c = char::from_u32(cp).unwrap_or('\u{FFFD}');
        let mut buf = [0u8; 4];
        self.token_buffer.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
    }

    /// `get_token_string`: control bytes as `<U+XXXX>`. v31 dumps the message with `error_handler_t::ignore`
    /// (import lines; other bodies were already cleaned that way), so ill-formed UTF-8 is left out.
    fn token_string(&self) -> String {
        let mut out = String::new();
        let mut from = 0;
        for (i, &c) in self.token_string.iter().enumerate() {
            if c <= 0x1F {
                out.push_str(&drop_invalid_utf8(&self.token_string[from..i]));
                let _ = write!(out, "<U+{c:04X}>");
                from = i + 1;
            }
        }
        out.push_str(&drop_invalid_utf8(&self.token_string[from..]));
        out
    }

    fn skip_bom(&mut self) -> bool {
        if self.get() == 0xEF {
            return self.get() == 0xBB && self.get() == 0xBF;
        }
        self.unget();
        true
    }

    fn get_codepoint(&mut self) -> Option<u32> {
        let mut codepoint = 0u32;
        for factor in [12, 8, 4, 0] {
            let v = match u8::try_from(self.get()).ok()? {
                b @ b'0'..=b'9' => b - b'0',
                b @ b'A'..=b'F' => b - b'A' + 10,
                b @ b'a'..=b'f' => b - b'a' + 10,
                _ => return None,
            };
            codepoint += u32::from(v) << factor;
        }
        Some(codepoint)
    }

    fn next_byte_in_range(&mut self, ranges: &[(i32, i32)]) -> bool {
        self.add(self.current);
        for &(lo, hi) in ranges {
            let c = self.get();
            if lo <= c && c <= hi {
                self.add(c);
            } else {
                self.error_message = "invalid string: ill-formed UTF-8 byte";
                return false;
            }
        }
        true
    }

    fn scan_string(&mut self) -> Tok {
        self.reset();
        const HEX4: &str = "invalid string: '\\u' must be followed by 4 hex digits";
        loop {
            let c = self.get();
            let ranges: &[(i32, i32)] = match c {
                EOF => {
                    self.error_message = "invalid string: missing closing quote";
                    return Tok::ParseError;
                }
                0x22 => return Tok::ValueString,
                0x5C => {
                    match self.get() {
                        0x22 => self.add(0x22),
                        0x5C => self.add(0x5C),
                        0x2F => self.add(0x2F),
                        0x62 => self.add(0x08),
                        0x66 => self.add(0x0C),
                        0x6E => self.add(0x0A),
                        0x72 => self.add(0x0D),
                        0x74 => self.add(0x09),
                        0x75 => {
                            let Some(cp1) = self.get_codepoint() else {
                                self.error_message = HEX4;
                                return Tok::ParseError;
                            };
                            let mut cp = cp1;
                            if (0xD800..=0xDBFF).contains(&cp1) {
                                if !(self.get() == 0x5C && self.get() == 0x75) {
                                    self.error_message =
                                        "invalid string: surrogate U+D800..U+DBFF must be followed by U+DC00..U+DFFF";
                                    return Tok::ParseError;
                                }
                                let Some(cp2) = self.get_codepoint() else {
                                    self.error_message = HEX4;
                                    return Tok::ParseError;
                                };
                                if !(0xDC00..=0xDFFF).contains(&cp2) {
                                    self.error_message =
                                        "invalid string: surrogate U+D800..U+DBFF must be followed by U+DC00..U+DFFF";
                                    return Tok::ParseError;
                                }
                                cp = ((cp1 - 0xD800) << 10) + (cp2 - 0xDC00) + 0x10000;
                            } else if (0xDC00..=0xDFFF).contains(&cp1) {
                                self.error_message =
                                    "invalid string: surrogate U+DC00..U+DFFF must follow U+D800..U+DBFF";
                                return Tok::ParseError;
                            }
                            self.add_codepoint(cp);
                        }
                        _ => {
                            self.error_message = "invalid string: forbidden character after backslash";
                            return Tok::ParseError;
                        }
                    }
                    continue;
                }
                0x00..=0x1F => {
                    self.error_message = CONTROL_MESSAGES[c as usize];
                    return Tok::ParseError;
                }
                0x20..=0x7F => {
                    self.add(c);
                    continue;
                }
                0xC2..=0xDF => &[(0x80, 0xBF)],
                0xE0 => &[(0xA0, 0xBF), (0x80, 0xBF)],
                0xE1..=0xEC | 0xEE | 0xEF => &[(0x80, 0xBF), (0x80, 0xBF)],
                0xED => &[(0x80, 0x9F), (0x80, 0xBF)],
                0xF0 => &[(0x90, 0xBF), (0x80, 0xBF), (0x80, 0xBF)],
                0xF1..=0xF3 => &[(0x80, 0xBF), (0x80, 0xBF), (0x80, 0xBF)],
                0xF4 => &[(0x80, 0x8F), (0x80, 0xBF), (0x80, 0xBF)],
                _ => {
                    self.error_message = "invalid string: ill-formed UTF-8 byte";
                    return Tok::ParseError;
                }
            };
            if !self.next_byte_in_range(ranges) {
                return Tok::ParseError;
            }
        }
    }

    /// `scan_number`'s state machine. An integer that does not fit becomes a float, as nlohmann's
    /// `strtoull`/`strtoll` fallback to `strtod`.
    fn scan_number(&mut self) -> Tok {
        self.reset();
        let is_digit = |c: i32| (0x30..=0x39).contains(&c);
        #[derive(Clone, Copy)]
        enum St {
            Minus,
            Zero,
            Any1,
            Decimal1,
            Decimal2,
            Exponent,
            Sign,
            Any2,
        }
        let mut kind = Tok::ValueUnsigned;
        self.add(self.current);
        let mut st = match self.current {
            0x2D => {
                kind = Tok::ValueInteger;
                St::Minus
            }
            0x30 => St::Zero,
            _ => St::Any1,
        };
        loop {
            let c = self.get();
            st = match st {
                St::Minus if c == 0x30 => St::Zero,
                St::Minus if is_digit(c) => St::Any1,
                St::Minus => {
                    self.error_message = "invalid number; expected digit after '-'";
                    return Tok::ParseError;
                }
                St::Zero | St::Any1 if c == 0x2E => {
                    kind = Tok::ValueFloat;
                    St::Decimal1
                }
                St::Zero | St::Any1 | St::Decimal2 if c == 0x65 || c == 0x45 => {
                    kind = Tok::ValueFloat;
                    St::Exponent
                }
                St::Any1 if is_digit(c) => St::Any1,
                St::Decimal1 if is_digit(c) => St::Decimal2,
                St::Decimal1 => {
                    self.error_message = "invalid number; expected digit after '.'";
                    return Tok::ParseError;
                }
                St::Decimal2 if is_digit(c) => St::Decimal2,
                St::Exponent if c == 0x2B || c == 0x2D => St::Sign,
                St::Exponent if is_digit(c) => St::Any2,
                St::Exponent => {
                    self.error_message = "invalid number; expected '+', '-', or digit after exponent";
                    return Tok::ParseError;
                }
                St::Sign if is_digit(c) => St::Any2,
                St::Sign => {
                    self.error_message = "invalid number; expected digit after exponent sign";
                    return Tok::ParseError;
                }
                St::Any2 if is_digit(c) => St::Any2,
                St::Zero | St::Any1 | St::Decimal2 | St::Any2 => {
                    self.unget();
                    break;
                }
            };
            self.add(c);
        }
        match kind {
            Tok::ValueUnsigned if self.text().parse::<u64>().is_ok() => Tok::ValueUnsigned,
            Tok::ValueInteger if self.text().parse::<i64>().is_ok() => Tok::ValueInteger,
            _ => Tok::ValueFloat,
        }
    }

    /// The token buffer as text (a number's digits, a string's decoded UTF-8, valid by construction).
    fn text(&self) -> &str {
        std::str::from_utf8(&self.token_buffer).unwrap_or("")
    }

    fn scan_literal(&mut self, text: &[u8], kind: Tok) -> Tok {
        for &b in &text[1..] {
            if self.get() != i32::from(b) {
                self.error_message = "invalid literal";
                return Tok::ParseError;
            }
        }
        kind
    }

    fn scan(&mut self) -> Tok {
        if self.chars_read_total == 0 && !self.skip_bom() {
            self.error_message = "invalid BOM; must be 0xEF 0xBB 0xBF if given";
            return Tok::ParseError;
        }
        while matches!(self.get(), 0x20 | 0x09 | 0x0A | 0x0D) {}
        match self.current {
            0x5B => Tok::BeginArray,
            0x5D => Tok::EndArray,
            0x7B => Tok::BeginObject,
            0x7D => Tok::EndObject,
            0x3A => Tok::NameSeparator,
            0x2C => Tok::ValueSeparator,
            0x74 => self.scan_literal(b"true", Tok::LiteralTrue),
            0x66 => self.scan_literal(b"false", Tok::LiteralFalse),
            0x6E => self.scan_literal(b"null", Tok::LiteralNull),
            0x22 => self.scan_string(),
            0x2D | 0x30..=0x39 => self.scan_number(),
            // nlohmann ends the input at a NUL ("needed when parsing from string literals").
            0x00 | EOF => Tok::EndOfInput,
            _ => {
                self.error_message = "invalid literal";
                Tok::ParseError
            }
        }
    }
}

const CONTROL_MESSAGES: [&str; 32] = [
    "invalid string: control character U+0000 (NUL) must be escaped to \\u0000",
    "invalid string: control character U+0001 (SOH) must be escaped to \\u0001",
    "invalid string: control character U+0002 (STX) must be escaped to \\u0002",
    "invalid string: control character U+0003 (ETX) must be escaped to \\u0003",
    "invalid string: control character U+0004 (EOT) must be escaped to \\u0004",
    "invalid string: control character U+0005 (ENQ) must be escaped to \\u0005",
    "invalid string: control character U+0006 (ACK) must be escaped to \\u0006",
    "invalid string: control character U+0007 (BEL) must be escaped to \\u0007",
    "invalid string: control character U+0008 (BS) must be escaped to \\u0008 or \\b",
    "invalid string: control character U+0009 (HT) must be escaped to \\u0009 or \\t",
    "invalid string: control character U+000A (LF) must be escaped to \\u000A or \\n",
    "invalid string: control character U+000B (VT) must be escaped to \\u000B",
    "invalid string: control character U+000C (FF) must be escaped to \\u000C or \\f",
    "invalid string: control character U+000D (CR) must be escaped to \\u000D or \\r",
    "invalid string: control character U+000E (SO) must be escaped to \\u000E",
    "invalid string: control character U+000F (SI) must be escaped to \\u000F",
    "invalid string: control character U+0010 (DLE) must be escaped to \\u0010",
    "invalid string: control character U+0011 (DC1) must be escaped to \\u0011",
    "invalid string: control character U+0012 (DC2) must be escaped to \\u0012",
    "invalid string: control character U+0013 (DC3) must be escaped to \\u0013",
    "invalid string: control character U+0014 (DC4) must be escaped to \\u0014",
    "invalid string: control character U+0015 (NAK) must be escaped to \\u0015",
    "invalid string: control character U+0016 (SYN) must be escaped to \\u0016",
    "invalid string: control character U+0017 (ETB) must be escaped to \\u0017",
    "invalid string: control character U+0018 (CAN) must be escaped to \\u0018",
    "invalid string: control character U+0019 (EM) must be escaped to \\u0019",
    "invalid string: control character U+001A (SUB) must be escaped to \\u001A",
    "invalid string: control character U+001B (ESC) must be escaped to \\u001B",
    "invalid string: control character U+001C (FS) must be escaped to \\u001C",
    "invalid string: control character U+001D (GS) must be escaped to \\u001D",
    "invalid string: control character U+001E (RS) must be escaped to \\u001E",
    "invalid string: control character U+001F (US) must be escaped to \\u001F",
];

/// The deepest nesting the parser builds, as serde_json (tried first) allows. nlohmann builds any depth, but a Rust
/// `Value` nested deeper than a few tens of thousands is dropped recursively and overflows a worker thread's stack:
/// a ~100 KB body of `[` crashed the server before its key was checked.
pub const MAX_DEPTH: usize = 128;

/// An open container of `sax_dom_parser`: an array, or an object with the key of the value being read.
enum Frame {
    Array(Vec<Value>),
    Object(Map<String, Value>, String),
}

struct Parser<'a> {
    lexer: Lexer<'a>,
    last: Tok,
    frames: Vec<Frame>,
    root: Option<Value>,
}

impl<'a> Parser<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self { lexer: Lexer::new(input), last: Tok::Uninitialized, frames: Vec::new(), root: None }
    }

    fn get_token(&mut self) -> Tok {
        self.last = self.lexer.scan();
        self.last
    }

    /// `parser::exception_message` wrapped by `parse_error::create(101, position, …)`.
    fn error(&self, expected: Tok, context: &str) -> String {
        let mut msg = String::from("syntax error ");
        if !context.is_empty() {
            let _ = write!(msg, "while parsing {context} ");
        }
        msg.push_str("- ");
        if self.last == Tok::ParseError {
            let _ = write!(msg, "{}; last read: '{}'", self.lexer.error_message, self.lexer.token_string());
        } else {
            let _ = write!(msg, "unexpected {}", token_type_name(self.last));
        }
        if expected != Tok::Uninitialized {
            let _ = write!(msg, "; expected {}", token_type_name(expected));
        }
        self.at(&msg)
    }

    fn at(&self, msg: &str) -> String {
        let (line, col) = (self.lexer.lines_read + 1, self.lexer.chars_read_current_line);
        format!("[json.exception.parse_error.101] parse error at line {line}, column {col}: {msg}")
    }

    fn put(&mut self, v: Value) {
        match self.frames.last_mut() {
            None => self.root = Some(v),
            Some(Frame::Array(a)) => a.push(v),
            Some(Frame::Object(m, key)) => {
                m.insert(std::mem::take(key), v);
            }
        }
    }

    /// Refuses to open a container past [`MAX_DEPTH`], an empty one too.
    fn deeper(&self) -> Result<(), String> {
        if self.frames.len() < MAX_DEPTH {
            return Ok(());
        }
        Err(self.at(&format!("syntax error while parsing value - nesting is deeper than {MAX_DEPTH} levels")))
    }

    fn key(&mut self) -> String {
        String::from_utf8(std::mem::take(&mut self.lexer.token_buffer)).unwrap_or_default()
    }

    fn parse(mut self) -> Result<Value, String> {
        self.get_token();
        self.parse_internal()?;
        if self.get_token() != Tok::EndOfInput {
            return Err(self.error(Tok::EndOfInput, "value"));
        }
        Ok(self.root.take().unwrap_or(Value::Null))
    }

    /// `sax_parse_internal` with `sax_dom_parser`'s value building.
    fn parse_internal(&mut self) -> Result<(), String> {
        let mut skip_to_state_evaluation = false;
        loop {
            if !skip_to_state_evaluation {
                match self.last {
                    Tok::BeginObject => {
                        self.deeper()?;
                        if self.get_token() == Tok::EndObject {
                            self.put(Value::Object(Map::new()));
                        } else {
                            if self.last != Tok::ValueString {
                                return Err(self.error(Tok::ValueString, "object key"));
                            }
                            let key = self.key();
                            if self.get_token() != Tok::NameSeparator {
                                return Err(self.error(Tok::NameSeparator, "object separator"));
                            }
                            self.frames.push(Frame::Object(Map::new(), key));
                            self.get_token();
                            continue;
                        }
                    }
                    Tok::BeginArray => {
                        self.deeper()?;
                        if self.get_token() == Tok::EndArray {
                            self.put(Value::Array(Vec::new()));
                        } else {
                            self.frames.push(Frame::Array(Vec::new()));
                            continue;
                        }
                    }
                    Tok::ValueFloat => {
                        let f = self.lexer.text().parse::<f64>().unwrap_or(f64::INFINITY);
                        let Some(n) = Number::from_f64(f) else {
                            return Err(format!(
                                "[json.exception.out_of_range.406] number overflow parsing '{}'",
                                self.lexer.token_string()
                            ));
                        };
                        self.put(Value::Number(n));
                    }
                    Tok::ValueUnsigned => {
                        let n = self.lexer.text().parse::<u64>().unwrap_or(0);
                        self.put(Value::from(n));
                    }
                    Tok::ValueInteger => {
                        let n = self.lexer.text().parse::<i64>().unwrap_or(0);
                        self.put(Value::from(n));
                    }
                    Tok::ValueString => {
                        let s = self.key();
                        self.put(Value::String(s));
                    }
                    Tok::LiteralTrue => self.put(Value::Bool(true)),
                    Tok::LiteralFalse => self.put(Value::Bool(false)),
                    Tok::LiteralNull => self.put(Value::Null),
                    Tok::ParseError => return Err(self.error(Tok::Uninitialized, "value")),
                    Tok::EndOfInput => {
                        if self.lexer.chars_read_total == 1 {
                            return Err(self.at(
                                "attempting to parse an empty input; check that your input string or stream contains the expected JSON",
                            ));
                        }
                        return Err(self.error(Tok::LiteralOrValue, "value"));
                    }
                    _ => return Err(self.error(Tok::LiteralOrValue, "value")),
                }
            } else {
                skip_to_state_evaluation = false;
            }
            match self.frames.last() {
                None => return Ok(()),
                Some(Frame::Array(_)) => {
                    if self.get_token() == Tok::ValueSeparator {
                        self.get_token();
                        continue;
                    }
                    if self.last != Tok::EndArray {
                        return Err(self.error(Tok::EndArray, "array"));
                    }
                }
                Some(Frame::Object(..)) => {
                    if self.get_token() == Tok::ValueSeparator {
                        if self.get_token() != Tok::ValueString {
                            return Err(self.error(Tok::ValueString, "object key"));
                        }
                        let key = self.key();
                        if self.get_token() != Tok::NameSeparator {
                            return Err(self.error(Tok::NameSeparator, "object separator"));
                        }
                        if let Some(Frame::Object(_, k)) = self.frames.last_mut() {
                            *k = key;
                        }
                        self.get_token();
                        continue;
                    }
                    if self.last != Tok::EndObject {
                        return Err(self.error(Tok::EndObject, "object"));
                    }
                }
            }
            let done = match self.frames.pop() {
                Some(Frame::Array(a)) => Value::Array(a),
                Some(Frame::Object(m, _)) => Value::Object(m),
                None => Value::Null,
            };
            self.put(done);
            skip_to_state_evaluation = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nesting_past_the_limit_is_refused_and_never_overflows_the_stack() {
        let nested = |open: &str, inner: &str, close: &str, depth: usize| {
            format!("{}{inner}{}", open.repeat(depth), close.repeat(depth))
        };
        for (open, inner, close) in [("[", "", "]"), ("{\"a\":", "1", "}")] {
            let at_limit = nested(open, inner, close, MAX_DEPTH);
            assert!(parse(at_limit.as_bytes()).is_ok(), "{open} x {MAX_DEPTH}");
            assert!(Parser::new(at_limit.as_bytes()).parse().is_ok(), "{open} x {MAX_DEPTH}, this parser alone");
            let over = nested(open, inner, close, MAX_DEPTH + 1);
            let refused = parse(over.as_bytes()).unwrap_err();
            assert!(refused.contains("nesting is deeper than 128 levels"), "{refused}");
        }
        // The body that crashed 0.1.8: on a thread with a tokio worker's 2 MiB stack, parsed and dropped.
        let attack = nested("[", "", "]", 200_000);
        let refused = std::thread::Builder::new()
            .stack_size(2 * 1024 * 1024)
            .spawn(move || parse(attack.as_bytes()).map(drop))
            .unwrap()
            .join()
            .expect("no stack overflow");
        assert!(
            refused.unwrap_err().starts_with("[json.exception.parse_error.101] parse error at line 1, column 129:")
        );
    }

    #[test]
    fn errors_like_nlohmann() {
        // Expected texts are nlohmann 3.11.2's own `what()` (v31 include/json.hpp, built and run).
        let e = |s: &[u8]| error(s).unwrap_or_default();
        let at = "[json.exception.parse_error.101] parse error at line";
        assert_eq!(
            e(b"{"),
            format!(
                "{at} 1, column 2: syntax error while parsing object key - unexpected end of input; expected string literal"
            )
        );
        assert_eq!(
            e(b""),
            format!(
                "{at} 1, column 1: attempting to parse an empty input; check that your input string or stream contains the expected JSON"
            )
        );
        assert_eq!(
            e(b"{\"a\": tru}"),
            format!("{at} 1, column 10: syntax error while parsing value - invalid literal; last read: '\"a\": tru}}'")
        );
        assert_eq!(
            e(b"{\"a\": 1,}"),
            format!(
                "{at} 1, column 9: syntax error while parsing object key - unexpected '}}'; expected string literal"
            )
        );
        assert_eq!(
            e(b"[1 2]"),
            format!("{at} 1, column 4: syntax error while parsing array - unexpected number literal; expected ']'")
        );
        assert_eq!(
            e(b"{\"a\":\"b\nc\"}"),
            format!(
                "{at} 2, column 0: syntax error while parsing value - invalid string: control character U+000A (LF) must be escaped to \\u000A or \\n; last read: '\"b<U+000A>'"
            )
        );
        assert_eq!(
            e(b"{} x"),
            format!(
                "{at} 1, column 4: syntax error while parsing value - invalid literal; last read: '{{}} x'; expected end of input"
            )
        );
        assert_eq!(
            e(b"-"),
            format!(
                "{at} 1, column 2: syntax error while parsing value - invalid number; expected digit after '-'; last read: '-'"
            )
        );
        assert_eq!(e(b"1e999"), "[json.exception.out_of_range.406] number overflow parsing '1e999'");
        // Ill-formed UTF-8 is left out of the message, as v31's `error_handler_t::ignore` dump does.
        assert_eq!(
            e(b"{\"a\": 1,\x82\"b\": 2}"),
            format!(
                "{at} 1, column 9: syntax error while parsing object key - invalid literal; last read: '1,'; expected string literal"
            )
        );
    }

    #[test]
    fn accepts_and_reads_like_nlohmann() {
        let p = |s: &[u8]| parse(s).map(|v| crate::to_string(&v));
        assert_eq!(p(b"\xEF\xBB\xBF{\"a\":1}"), Ok(r#"{"a":1}"#.into()));
        assert_eq!(p(b"{\"a\":1}\x00junk"), Ok(r#"{"a":1}"#.into()));
        assert_eq!(p(b"{\"a\":-0,\"b\":-0.0,\"c\":[-0]}"), Ok(r#"{"a":0,"b":-0.0,"c":[0]}"#.into()));
        assert_eq!(
            p(b"{\"s\":\"\\u00e9\\ud83d\\ude00\\n\\/\",\"n\":18446744073709551616,\"m\":-9223372036854775809}"),
            Ok("{\"m\":-9.223372036854776e+18,\"n\":1.8446744073709552e+19,\"s\":\"\u{e9}\u{1F600}\\n/\"}".into())
        );
        assert_eq!(
            p(b"[[],{},[{}],{\"a\":{\"b\":[1,{\"c\":null}]}}]"),
            Ok(r#"[[],{},[{}],{"a":{"b":[1,{"c":null}]}}]"#.into())
        );
    }

    #[test]
    fn invalid_utf8_left_out_like_nlohmann_ignore() {
        assert_eq!(drop_invalid_utf8(b"bad\xff\xfeend"), "badend");
        assert_eq!(drop_invalid_utf8(b"trunc\xe0\x80x"), "truncx");
        assert_eq!(drop_invalid_utf8(b"\xe2\x82"), "");
        assert_eq!(drop_invalid_utf8(b"\xc3{\"id\":\"4\"}"), "{\"id\":\"4\"}");
    }
}
