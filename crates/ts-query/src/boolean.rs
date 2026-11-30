//! `boolean_query`: a boolean keyword query in the common syntax of keyword search tools (`AND`, `OR`, `NOT`,
//! `NEAR/n`, field prefixes), so a query written for one of them works here as it is. Not in v31: an addition.
//!
//! ```text
//! or     := and ("OR" and)*
//! and    := unary (["AND"] unary)*              -- two operands side by side are ANDed
//! unary  := "NOT" unary | near                  -- `a NOT b` is `a AND NOT b`
//! near   := postfix (("NEAR/"n | "ONEAR/"n) postfix)*   -- ONEAR: the left one first
//! postfix:= prefix ["{" n "}" | "{" [n] "," [n] "}" | "ATLEAST/" n]
//! prefix := field ":" prefix | atom
//! atom   := "(" or ")" | word | "phrase"
//! ```
//!
//! - `AND`, `OR` and `NOT` are operators in capitals only (`and` is a word); `NEAR/n`, `ONEAR/n` and `ATLEAST/n` in
//!   any case (`near/10` too).
//! - A word may hold `*` (any run of characters) and `?` (one character); a phrase too (`"apple orchard*"`).
//! - Frequency: `{n}` exactly n times, `{n,}` at least n, `{,n}` from once to n times, `{n,m}` from n to m;
//!   `ATLEAST/n` is `{n,}`.
//! - Fields: `title:`, `summary:`, `text:`, `ingress:` (a text's first paragraph), the collection's other string
//!   fields by name, `caseSensitive:` (the operand's letters as written) and the metadata fields the caller knows
//!   (`author:`, …). A colon inside a keyword needs quotes (`"Euronext:ROTH"`).
//! - Straight and curly quotes both delimit a phrase.

use std::fmt;

/// A parsed `boolean_query`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoolNode {
    And(Vec<BoolNode>),
    Or(Vec<BoolNode>),
    Not(Box<BoolNode>),
    /// `left NEAR/distance right` (`ordered`: ONEAR, `left` before `right`).
    Near {
        left: Box<BoolNode>,
        right: Box<BoolNode>,
        distance: u32,
        ordered: bool,
    },
    /// The operand occurring from `min` to `max` (inclusive; `None`: no upper bound) times.
    Freq {
        node: Box<BoolNode>,
        min: u32,
        max: Option<u32>,
    },
    /// `field:operand`.
    Field {
        field: String,
        node: Box<BoolNode>,
    },
    /// `caseSensitive:operand`.
    CaseSensitive(Box<BoolNode>),
    /// A word, or a quoted phrase; wildcards kept as typed.
    Term {
        text: String,
        phrase: bool,
    },
}

impl BoolNode {
    /// The `field:` prefixes it names (each once, in order), and whether a word is reached without one (it reads the
    /// default fields): what a join policy checks the query against.
    pub fn fields(&self) -> (Vec<&str>, bool) {
        fn walk<'n>(n: &'n BoolNode, under: bool, named: &mut Vec<&'n str>, bare: &mut bool) {
            match n {
                BoolNode::And(kids) | BoolNode::Or(kids) => kids.iter().for_each(|k| walk(k, under, named, bare)),
                BoolNode::Not(k) | BoolNode::CaseSensitive(k) | BoolNode::Freq { node: k, .. } => {
                    walk(k, under, named, bare);
                }
                BoolNode::Near { left, right, .. } => {
                    walk(left, under, named, bare);
                    walk(right, under, named, bare);
                }
                BoolNode::Field { field, node } => {
                    if !named.contains(&field.as_str()) {
                        named.push(field);
                    }
                    walk(node, true, named, bare);
                }
                BoolNode::Term { .. } => *bare |= !under,
            }
        }
        let (mut named, mut bare) = (Vec::new(), false);
        walk(self, false, &mut named, &mut bare);
        (named, bare)
    }

    /// Whether the node gives word positions (a word, a phrase, an OR of those, a NEAR, a field or case wrapper of
    /// those): what NEAR and a frequency count can take.
    pub fn has_spans(&self) -> bool {
        match self {
            BoolNode::Term { .. } => true,
            BoolNode::Or(kids) => kids.iter().all(BoolNode::has_spans),
            BoolNode::Near { .. } => true,
            BoolNode::Field { node, .. } | BoolNode::CaseSensitive(node) => node.has_spans(),
            BoolNode::And(_) | BoolNode::Not(_) | BoolNode::Freq { .. } => false,
        }
    }
}

/// A syntax error, at a character position (1-based) of the query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoolError {
    pub message: String,
    pub position: usize,
}

impl fmt::Display for BoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at character {})", self.message, self.position)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Open,
    Close,
    And,
    Or,
    Not,
    Near { distance: u32, ordered: bool },
    Freq { min: u32, max: Option<u32> },
    Field(String),
    Word(String),
    Phrase(String),
}

/// The field prefixes a query may use: `known(name)` says whether `name:` is a field (case as typed; `caseSensitive`
/// is always one).
/// How deep a query may nest: parentheses, `NOT`, field and case prefixes and the links of a NEAR chain, each a level.
/// Far past what a person writes (Elasticsearch stops a bool query at 30:
/// `indices.query.bool.max_nested_depth`); a deeper query is refused where it passes the depth, as parsing and every
/// walk of the tree go one call deeper per level (10,000 nested parentheses overflowed the stack and stopped the server).
pub const MAX_DEPTH: usize = 128;

pub fn parse(query: &str, known: &dyn Fn(&str) -> bool) -> Result<BoolNode, BoolError> {
    let toks = lex(query, known)?;
    if toks.is_empty() {
        return Err(BoolError { message: "The query is empty.".into(), position: 1 });
    }
    let mut p = Parser { toks, i: 0, end: query.chars().count() + 1, depth: 0 };
    let node = p.or()?;
    if let Some((t, pos)) = p.toks.get(p.i) {
        let what = match t {
            Tok::Close => "Unbalanced `)`.".to_string(),
            other => format!("Unexpected {}.", describe(other)),
        };
        return Err(BoolError { message: what, position: *pos });
    }
    validate(&node, p.end)?;
    Ok(node)
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Open => "`(`".into(),
        Tok::Close => "`)`".into(),
        Tok::And => "`AND`".into(),
        Tok::Or => "`OR`".into(),
        Tok::Not => "`NOT`".into(),
        Tok::Near { distance, ordered } => format!("`{}/{distance}`", if *ordered { "ONEAR" } else { "NEAR" }),
        Tok::Freq { .. } => "a frequency".into(),
        Tok::Field(f) => format!("`{f}:`"),
        Tok::Word(w) => format!("`{w}`"),
        Tok::Phrase(p) => format!("\"{p}\""),
    }
}

fn is_open_quote(c: char) -> bool {
    matches!(c, '"' | '\u{201C}' | '\u{201E}')
}

fn is_close_quote(c: char) -> bool {
    matches!(c, '"' | '\u{201D}' | '\u{201C}')
}

fn lex(query: &str, known: &dyn Fn(&str) -> bool) -> Result<Vec<(Tok, usize)>, BoolError> {
    let chars: Vec<char> = query.chars().collect();
    let mut out: Vec<(Tok, usize)> = Vec::new();
    let mut i = 0;
    let err = |message: String, at: usize| BoolError { message, position: at + 1 };
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        let start = i;
        match c {
            '(' => {
                out.push((Tok::Open, start + 1));
                i += 1;
            }
            ')' => {
                out.push((Tok::Close, start + 1));
                i += 1;
            }
            c if is_open_quote(c) => {
                let mut j = i + 1;
                while j < chars.len() && !is_close_quote(chars[j]) {
                    j += 1;
                }
                if j == chars.len() {
                    return Err(err("A quote is not closed.".into(), start));
                }
                let text: String = chars[i + 1..j].iter().collect();
                if text.trim().is_empty() {
                    return Err(err("An empty phrase.".into(), start));
                }
                out.push((Tok::Phrase(text), start + 1));
                i = j + 1;
            }
            '{' => {
                let mut j = i + 1;
                while j < chars.len() && chars[j] != '}' {
                    j += 1;
                }
                if j == chars.len() {
                    return Err(err("A `{` is not closed.".into(), start));
                }
                let inner: String = chars[i + 1..j].iter().filter(|c| !c.is_whitespace()).collect();
                let num = |s: &str| -> Result<Option<u32>, BoolError> {
                    if s.is_empty() {
                        return Ok(None);
                    }
                    s.parse::<u32>().map(Some).map_err(|_| {
                        err(format!("`{{{inner}}}` is not a count (`{{3}}`, `{{3,}}`, `{{,3}}`, `{{2,5}}`)."), start)
                    })
                };
                let (min, max) = match inner.split_once(',') {
                    None => {
                        let n = num(&inner)?.ok_or_else(|| err("`{}` needs a count.".into(), start))?;
                        (n, Some(n))
                    }
                    Some((a, b)) => (num(a)?.unwrap_or(1), num(b)?),
                };
                if min == 0 || max.is_some_and(|m| m < min) {
                    return Err(err(
                        format!("`{{{inner}}}`: the count has to be at least 1, and the most at least the least."),
                        start,
                    ));
                }
                out.push((Tok::Freq { min, max }, start + 1));
                i = j + 1;
            }
            _ => {
                let mut j = i;
                while j < chars.len()
                    && !chars[j].is_whitespace()
                    && !matches!(chars[j], '(' | ')' | '{')
                    && !is_open_quote(chars[j])
                {
                    j += 1;
                }
                let word: String = chars[i..j].iter().collect();
                i = j;
                let upper = word.to_ascii_uppercase();
                let slash_num = |prefix: &str| -> Option<Result<u32, BoolError>> {
                    let rest = upper.strip_prefix(prefix)?;
                    Some(
                        rest.parse::<u32>()
                            .map_err(|_| err(format!("`{word}` needs a number of words, as `{prefix}5`."), start)),
                    )
                };
                if word == "AND" {
                    out.push((Tok::And, start + 1));
                } else if word == "OR" {
                    out.push((Tok::Or, start + 1));
                } else if word == "NOT" {
                    out.push((Tok::Not, start + 1));
                } else if let Some(n) = slash_num("ONEAR/") {
                    out.push((Tok::Near { distance: n?, ordered: true }, start + 1));
                } else if let Some(n) = slash_num("NEAR/") {
                    out.push((Tok::Near { distance: n?, ordered: false }, start + 1));
                } else if let Some(n) = slash_num("ATLEAST/") {
                    let n = n?;
                    if n == 0 {
                        return Err(err("`ATLEAST/0`: the count has to be at least 1.".into(), start));
                    }
                    out.push((Tok::Freq { min: n, max: None }, start + 1));
                } else if word.contains(':') {
                    // Prefixes in a row (`ingress:caseSensitive:(…)`), then the word, if any.
                    let (mut rest, mut at) = (word.as_str(), start);
                    while let Some((field, tail)) = rest.split_once(':') {
                        if field.is_empty() {
                            return Err(err(
                                format!("`{word}`: a colon inside a keyword needs quotes (\"{word}\")."),
                                at,
                            ));
                        }
                        let field_name =
                            if field.eq_ignore_ascii_case("casesensitive") { "caseSensitive" } else { field };
                        if field_name != "caseSensitive" && !known(field_name) {
                            return Err(err(
                                format!("Unknown field `{field}`. A colon inside a keyword needs quotes (\"{word}\")."),
                                at,
                            ));
                        }
                        out.push((Tok::Field(field_name.to_string()), at + 1));
                        at += field.chars().count() + 1;
                        rest = tail;
                    }
                    if !rest.is_empty() {
                        out.push((Tok::Word(rest.to_string()), at + 1));
                    }
                } else {
                    out.push((Tok::Word(word), start + 1));
                }
            }
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<(Tok, usize)>,
    i: usize,
    end: usize,
    /// The levels open at the current token (`MAX_DEPTH`).
    depth: usize,
}

impl Parser {
    /// One level deeper at `pos`, refused past `MAX_DEPTH`.
    fn enter(&mut self, pos: usize) -> Result<(), BoolError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(BoolError { message: format!("The query nests more than {MAX_DEPTH} levels."), position: pos });
        }
        Ok(())
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i).map(|t| &t.0)
    }

    fn pos(&self) -> usize {
        self.toks.get(self.i).map_or(self.end, |t| t.1)
    }

    fn or(&mut self) -> Result<BoolNode, BoolError> {
        let mut kids = vec![self.and()?];
        while self.peek() == Some(&Tok::Or) {
            self.i += 1;
            kids.push(self.and()?);
        }
        Ok(if kids.len() == 1 { kids.pop().expect("one") } else { BoolNode::Or(kids) })
    }

    fn starts_operand(t: Option<&Tok>) -> bool {
        matches!(t, Some(Tok::Open | Tok::Not | Tok::Field(_) | Tok::Word(_) | Tok::Phrase(_)))
    }

    fn and(&mut self) -> Result<BoolNode, BoolError> {
        let mut kids = vec![self.unary()?];
        loop {
            if self.peek() == Some(&Tok::And) {
                self.i += 1;
                kids.push(self.unary()?);
            } else if Self::starts_operand(self.peek()) {
                kids.push(self.unary()?);
            } else {
                break;
            }
        }
        Ok(if kids.len() == 1 { kids.pop().expect("one") } else { BoolNode::And(kids) })
    }

    fn unary(&mut self) -> Result<BoolNode, BoolError> {
        if self.peek() == Some(&Tok::Not) {
            self.enter(self.pos())?;
            self.i += 1;
            let node = BoolNode::Not(Box::new(self.unary()?));
            self.depth -= 1;
            return Ok(node);
        }
        self.near()
    }

    fn near(&mut self) -> Result<BoolNode, BoolError> {
        let mut left = self.postfix()?;
        let at = self.depth;
        while let Some(Tok::Near { distance, ordered }) = self.peek().cloned() {
            // A chain nests to the left: each link a level.
            self.enter(self.pos())?;
            self.i += 1;
            let right = self.postfix()?;
            left = BoolNode::Near { left: Box::new(left), right: Box::new(right), distance, ordered };
        }
        self.depth = at;
        Ok(left)
    }

    fn postfix(&mut self) -> Result<BoolNode, BoolError> {
        let node = self.prefix()?;
        if let Some(Tok::Freq { min, max }) = self.peek().cloned() {
            self.i += 1;
            return Ok(BoolNode::Freq { node: Box::new(node), min, max });
        }
        Ok(node)
    }

    fn prefix(&mut self) -> Result<BoolNode, BoolError> {
        if let Some(Tok::Field(f)) = self.peek().cloned() {
            self.enter(self.pos())?;
            self.i += 1;
            let node = self.prefix()?;
            self.depth -= 1;
            return Ok(if f == "caseSensitive" {
                BoolNode::CaseSensitive(Box::new(node))
            } else {
                BoolNode::Field { field: f, node: Box::new(node) }
            });
        }
        self.atom()
    }

    fn atom(&mut self) -> Result<BoolNode, BoolError> {
        let pos = self.pos();
        match self.peek().cloned() {
            Some(Tok::Open) => {
                self.enter(pos)?;
                self.i += 1;
                if self.peek() == Some(&Tok::Close) {
                    return Err(BoolError { message: "Empty parentheses.".into(), position: pos });
                }
                let node = self.or()?;
                if self.peek() != Some(&Tok::Close) {
                    return Err(BoolError { message: "A `(` is not closed.".into(), position: pos });
                }
                self.i += 1;
                self.depth -= 1;
                Ok(node)
            }
            Some(Tok::Word(w)) => {
                self.i += 1;
                Ok(BoolNode::Term { text: w, phrase: false })
            }
            Some(Tok::Phrase(p)) => {
                self.i += 1;
                Ok(BoolNode::Term { text: p, phrase: true })
            }
            Some(t) => Err(BoolError {
                message: format!("Expected a word, a phrase or `(` before {}.", describe(&t)),
                position: pos,
            }),
            None => Err(BoolError {
                message: "The query ends where a word, a phrase or `(` was expected.".into(),
                position: pos,
            }),
        }
    }
}

/// What NEAR and a frequency take: words, phrases, OR groups of those, another NEAR, with a field or case prefix.
fn validate(node: &BoolNode, end: usize) -> Result<(), BoolError> {
    let fail = |m: &str| Err(BoolError { message: m.into(), position: end });
    match node {
        BoolNode::And(k) | BoolNode::Or(k) => k.iter().try_for_each(|n| validate(n, end)),
        BoolNode::Not(n) | BoolNode::Field { node: n, .. } | BoolNode::CaseSensitive(n) => validate(n, end),
        BoolNode::Near { left, right, .. } => {
            if !left.has_spans() || !right.has_spans() {
                return fail(
                    "NEAR and ONEAR take words, phrases, OR groups and other NEARs, not AND, NOT or a frequency.",
                );
            }
            validate(left, end)?;
            validate(right, end)
        }
        BoolNode::Freq { node, .. } => {
            if !node.has_spans() {
                return fail(
                    "A frequency counts a word, a phrase or an OR group of them, not AND, NOT or another frequency.",
                );
            }
            validate(node, end)
        }
        BoolNode::Term { .. } => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(q: &str) -> BoolNode {
        parse(q, &|f| matches!(f, "title" | "ingress" | "text" | "author")).unwrap_or_else(|e| panic!("{q}: {e}"))
    }

    fn e(q: &str) -> BoolError {
        parse(q, &|f| matches!(f, "title" | "ingress" | "text" | "author")).expect_err(q)
    }

    fn w(s: &str) -> BoolNode {
        BoolNode::Term { text: s.into(), phrase: false }
    }

    fn ph(s: &str) -> BoolNode {
        BoolNode::Term { text: s.into(), phrase: true }
    }

    #[test]
    fn syntax_examples_parse() {
        assert_eq!(p("Subway AND sandwich"), BoolNode::And(vec![w("Subway"), w("sandwich")]));
        assert_eq!(
            p("Subway NOT (station OR train)"),
            BoolNode::And(vec![w("Subway"), BoolNode::Not(Box::new(BoolNode::Or(vec![w("station"), w("train")])))])
        );
        assert_eq!(
            p("Subway NEAR/5 (recall OR lawsuit OR outage)"),
            BoolNode::Near {
                left: Box::new(w("Subway")),
                right: Box::new(BoolNode::Or(vec![w("recall"), w("lawsuit"), w("outage")])),
                distance: 5,
                ordered: false
            }
        );
        assert_eq!(
            p("\"Warby Parker\" near/10 quality"),
            BoolNode::Near {
                left: Box::new(ph("Warby Parker")),
                right: Box::new(w("quality")),
                distance: 10,
                ordered: false
            }
        );
        assert_eq!(
            p("sailboat ONEAR/4 racing"),
            BoolNode::Near { left: Box::new(w("sailboat")), right: Box::new(w("racing")), distance: 4, ordered: true }
        );
        assert_eq!(
            p("title:\"Apple\" AND (watch OR iwatch)"),
            BoolNode::And(vec![
                BoolNode::Field { field: "title".into(), node: Box::new(ph("Apple")) },
                BoolNode::Or(vec![w("watch"), w("iwatch")]),
            ])
        );
        assert_eq!(p("ingress:Subway"), BoolNode::Field { field: "ingress".into(), node: Box::new(w("Subway")) });
        assert_eq!(p("caseSensitive:(Apple)"), BoolNode::CaseSensitive(Box::new(w("Apple"))));
        assert_eq!(
            p("ingress:caseSensitive:(Apple)"),
            BoolNode::Field { field: "ingress".into(), node: Box::new(BoolNode::CaseSensitive(Box::new(w("Apple")))) }
        );
        assert_eq!(
            p("title:caseSensitive:US"),
            BoolNode::Field { field: "title".into(), node: Box::new(BoolNode::CaseSensitive(Box::new(w("US")))) }
        );
        assert_eq!(p("Apple{3,}"), BoolNode::Freq { node: Box::new(w("Apple")), min: 3, max: None });
        assert_eq!(
            p("\"Warby Parker\"{2}"),
            BoolNode::Freq { node: Box::new(ph("Warby Parker")), min: 2, max: Some(2) }
        );
        assert_eq!(
            p("Sailboat {5} OR race {4,10} OR ocean {3, } OR cup {,2}"),
            BoolNode::Or(vec![
                BoolNode::Freq { node: Box::new(w("Sailboat")), min: 5, max: Some(5) },
                BoolNode::Freq { node: Box::new(w("race")), min: 4, max: Some(10) },
                BoolNode::Freq { node: Box::new(w("ocean")), min: 3, max: None },
                BoolNode::Freq { node: Box::new(w("cup")), min: 1, max: Some(2) },
            ])
        );
        assert_eq!(
            p("“Housing Crisis” ATLEAST/2"),
            BoolNode::Freq { node: Box::new(ph("Housing Crisis")), min: 2, max: None }
        );
        assert_eq!(p("\"Nottingham universit*\""), ph("Nottingham universit*"));
        assert_eq!(p("\"Euronext:ROTH\""), ph("Euronext:ROTH"));
        assert_eq!(p("contoso outage"), BoolNode::And(vec![w("contoso"), w("outage")]));
        assert_eq!(p("cats and dogs"), BoolNode::And(vec![w("cats"), w("and"), w("dogs")]));
        assert_eq!(
            p("(alpha NEAR/3 beta) NEAR/4 \"gamma delta\""),
            BoolNode::Near {
                left: Box::new(BoolNode::Near {
                    left: Box::new(w("alpha")),
                    right: Box::new(w("beta")),
                    distance: 3,
                    ordered: false
                }),
                right: Box::new(ph("gamma delta")),
                distance: 4,
                ordered: false
            }
        );
    }

    #[test]
    fn precedence_and_or_not() {
        assert_eq!(p("a OR b c"), BoolNode::Or(vec![w("a"), BoolNode::And(vec![w("b"), w("c")])]));
        assert_eq!(p("NOT a"), BoolNode::Not(Box::new(w("a"))));
        assert_eq!(p("a OR NOT b"), BoolNode::Or(vec![w("a"), BoolNode::Not(Box::new(w("b")))]));
    }

    #[test]
    fn nesting_is_refused_past_its_depth() {
        let p = |q: &str| parse(q, &|_| true);
        let nested = |n: usize| format!("{}contoso{}", "(".repeat(n), ")".repeat(n));
        assert!(p(&nested(MAX_DEPTH)).is_ok());
        let e = p(&nested(MAX_DEPTH + 1)).expect_err("too deep");
        assert_eq!((e.message.as_str(), e.position), ("The query nests more than 128 levels.", MAX_DEPTH + 1));
        // 100,000 levels: refused, not a stack overflow.
        assert!(p(&nested(100_000)).is_err());
        assert!(p(&format!("{}contoso", "NOT ".repeat(100_000))).is_err());
        assert!(p(&format!("contoso{}", " NEAR/1 orbix".repeat(100_000))).is_err());
        assert!(p(&format!("{}contoso", "title:".repeat(1_000))).is_err());
        // Wide is fine: 100,000 words side by side, ORed, in one group.
        assert!(p(&vec!["contoso"; 100_000].join(" OR ")).is_ok());
        assert!(p(&format!("({})", vec!["(contoso OR orbix)"; 10_000].join(" AND "))).is_ok());
    }

    /// Every refusal names what is wrong and where.
    #[test]
    fn every_error_names_what_and_where() {
        let e = |q: &str| parse(q, &|_| true).expect_err(q);
        let cases: &[(&str, &str, usize)] = &[
            ("\"\"", "An empty phrase.", 1),
            ("contoso{3", "A `{` is not closed.", 8),
            ("contoso ATLEAST/0", "`ATLEAST/0`: the count has to be at least 1.", 9),
            ("contoso NEAR/x outage", "`NEAR/x` needs a number of words, as `NEAR/5`.", 9),
            ("title::contoso", "a colon inside a keyword needs quotes", 7),
            ("(contoso AND outage){2}", "A frequency counts a word, a phrase or an OR group of them", 24),
            ("contoso ATLEAST/2 ATLEAST/3", "Unexpected a frequency.", 19),
            ("AND contoso", "Expected a word, a phrase or `(` before `AND`.", 1),
            ("contoso OR OR orbix", "Expected a word, a phrase or `(` before `OR`.", 12),
            ("contoso NEAR/2 NEAR/3 orbix", "Expected a word, a phrase or `(` before `NEAR/3`.", 16),
            ("contoso ONEAR/2 ONEAR/3 orbix", "before `ONEAR/3`.", 17),
            ("contoso ) orbix", "Unbalanced `)`.", 9),
            ("contoso (", "The query ends where a word, a phrase or `(` was expected.", 10),
            ("contoso NEAR/2", "The query ends where", 15),
            ("contoso title:", "The query ends where a word, a phrase or `(` was expected.", 15),
            ("{2}", "Expected a word, a phrase or `(` before a frequency.", 1),
            ("contoso (\"a b\"", "A `(` is not closed.", 9),
            ("contoso title:{2}", "Expected a word, a phrase or `(` before a frequency.", 15),
            ("NOT \"a b\" NEAR/2 (", "The query ends where", 19),
            ("contoso AND )", "Expected a word, a phrase or `(` before `)`.", 13),
        ];
        for (q, msg, pos) in cases {
            let got = e(q);
            assert!(got.message.contains(msg) && got.position == *pos, "{q}: {} at {}", got.message, got.position);
        }
    }

    #[test]
    fn errors_say_where() {
        assert_eq!(e("(a OR b").position, 1);
        assert_eq!(e("a OR b)").message, "Unbalanced `)`.");
        assert_eq!(e("\"open phrase").position, 1);
        assert!(e("foo:bar").message.starts_with("Unknown field `foo`"));
        assert!(e("a AND").message.contains("ends"));
        assert!(e("a NEAR/x b").message.contains("number of words"));
        assert!(e("(a AND b) NEAR/3 c").message.starts_with("NEAR and ONEAR take"));
        assert!(e("a{0}").message.contains("at least 1"));
        assert!(e("a{5,2}").message.contains("at least"));
        assert_eq!(e("").message, "The query is empty.");
        assert_eq!(e("()").message, "Empty parentheses.");
    }
}
