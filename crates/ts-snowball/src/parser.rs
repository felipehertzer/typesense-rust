//! The Snowball analyser (compiler/analyser.c at v31's pin): the program's names, routines, groupings and
//! amongs, with the rewrites the compiler makes that change what runs (a single-string `among`, an `among`'s
//! starter command, constant `loop` / `atleast` / `hop`, `setlimit tomark limit`).

use crate::lexer::{Tok, tokens};
use std::collections::{BTreeSet, HashMap};

pub type Mode = bool; // true = backward

#[derive(Debug, Clone)]
pub enum Ae {
    Num(i32),
    Int(usize),
    Neg(Box<Ae>),
    Bin(char, Box<Ae>, Box<Ae>),
    Cursor,
    Limit(Mode),
    Len,
    Size,
    LenOf(usize),
    SizeOf(usize),
    MaxInt,
    MinInt,
}

#[derive(Debug, Clone)]
pub enum S {
    Lit(Vec<u8>),
    Var(usize),
}

#[derive(Debug, Clone)]
pub enum C {
    Seq(Vec<C>),
    Or(Vec<C>, Mode),
    And(Vec<C>, Mode),
    Not(Box<C>, Mode),
    Test(Box<C>, Mode),
    Try(Box<C>, Mode),
    Do(Box<C>, Mode),
    Fail(Box<C>),
    Repeat(Box<C>, Mode),
    Loop(Ae, Box<C>),
    Atleast(Ae, Box<C>, Mode),
    Goto(Box<C>, Mode),
    Gopast(Box<C>, Mode),
    Backwards(Box<C>),
    Reverse(Box<C>),
    Setlimit(Box<C>, Box<C>, Mode),
    Hop(Ae, Mode),
    Next(Mode),
    Tomark(Ae, Mode),
    Atmark(Ae),
    Setmark(usize),
    Atlimit(Mode),
    Tolimit(Mode),
    LeftSlice(Mode),
    RightSlice(Mode),
    SliceFrom(S),
    Delete,
    Insert(S, Mode),
    Attach(S, Mode),
    Assign(S),
    SliceTo(usize),
    AssignTo(usize),
    Set(usize),
    Unset(usize),
    BoolTest(usize),
    NotBoolTest(usize),
    /// `$x op AE`: `=`, `+=`, `-=`, `*=`, `/=`.
    IntAssign(usize, &'static str, Ae),
    /// `$x rel AE` or `$(AE rel AE)`.
    IntTest(Ae, &'static str, Ae),
    /// `$s C`: C on the string variable s.
    StrCmd(usize, Box<C>),
    Call(usize),
    Grouping(usize, Mode),
    Non(usize, Mode),
    Lit(Vec<u8>, Mode),
    StrVar(usize, Mode),
    /// `substring`: the among's strings matched, the result kept for its among.
    Substring(usize),
    /// An among: `find` when no `substring` matched its strings already, then the result's command.
    Among(usize, bool),
    True,
    False,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub s: Vec<u8>,
    pub function: Option<usize>,
    /// The command run for it (`commands[result - 1]`), or none.
    pub result: i32,
}

#[derive(Debug, Clone, Default)]
pub struct Among {
    pub entries: Vec<Entry>,
    pub commands: Vec<C>,
    pub backward: bool,
    /// The entries' lengths, longest first, and each string's entry.
    pub lengths: Vec<usize>,
    pub by_string: HashMap<Vec<u8>, usize>,
}

#[derive(Debug, Default)]
pub struct Program {
    pub routines: Vec<Option<C>>,
    pub routine_names: Vec<String>,
    pub groupings: Vec<BTreeSet<u32>>,
    pub amongs: Vec<Among>,
    pub n_ints: usize,
    pub n_bools: usize,
    pub n_strs: usize,
    pub stem: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Routine(usize),
    Grouping(usize),
    Int(usize),
    Bool(usize),
    Str(usize),
}

struct Parser {
    t: Vec<Tok>,
    i: usize,
    names: HashMap<String, Kind>,
    prog: Program,
    backward: bool,
    pending_substring: Option<(usize, Mode)>,
    grouping_defs: Vec<Option<Vec<(char, GroupItem)>>>,
    /// `substring`s whose among had a single string: the literal they become.
    substring_literals: Vec<(usize, C)>,
}

#[derive(Debug, Clone)]
enum GroupItem {
    Lit(Vec<u8>),
    Name(usize),
}

fn is_just_true(c: &C) -> bool {
    match c {
        C::True => true,
        C::Seq(v) => v.iter().all(is_just_true),
        _ => false,
    }
}

impl Parser {
    fn err<T>(&self, m: &str) -> Result<T, String> {
        Err(format!("token {}: {m} (at {:?})", self.i, self.t.get(self.i)))
    }
    fn peek(&self) -> Option<&Tok> {
        self.t.get(self.i)
    }
    fn next(&mut self) -> Option<Tok> {
        let t = self.t.get(self.i).cloned();
        self.i += 1;
        t
    }
    fn expect(&mut self, k: &str) -> Result<(), String> {
        match self.next() {
            Some(Tok::Kw(x)) if x == k => Ok(()),
            _ => {
                self.i -= 1;
                self.err(&format!("expected {k}"))
            }
        }
    }
    fn is_kw(&self, k: &str) -> bool {
        matches!(self.peek(), Some(Tok::Kw(x)) if *x == k)
    }
    fn name(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Tok::Name(n)) => Ok(n),
            _ => self.err("name expected"),
        }
    }
    fn kind(&mut self) -> Result<Kind, String> {
        let n = self.name()?;
        match self.names.get(&n) {
            Some(k) => Ok(*k),
            None => self.err(&format!("undeclared name {n}")),
        }
    }

    fn declare(&mut self, what: &str) -> Result<(), String> {
        self.expect("(")?;
        while !self.is_kw(")") {
            let n = self.name()?;
            let k = match what {
                "externals" | "routines" => {
                    self.prog.routines.push(None);
                    self.prog.routine_names.push(n.clone());
                    if n == "stem" && what == "externals" {
                        self.prog.stem = Some(self.prog.routines.len() - 1);
                    }
                    Kind::Routine(self.prog.routines.len() - 1)
                }
                "groupings" => {
                    self.prog.groupings.push(BTreeSet::new());
                    self.grouping_defs.push(None);
                    Kind::Grouping(self.prog.groupings.len() - 1)
                }
                "integers" => {
                    self.prog.n_ints += 1;
                    Kind::Int(self.prog.n_ints - 1)
                }
                "booleans" => {
                    self.prog.n_bools += 1;
                    Kind::Bool(self.prog.n_bools - 1)
                }
                _ => {
                    self.prog.n_strs += 1;
                    Kind::Str(self.prog.n_strs - 1)
                }
            };
            self.names.insert(n, k);
        }
        self.expect(")")
    }

    fn program(&mut self) -> Result<(), String> {
        while let Some(t) = self.peek().cloned() {
            match t {
                Tok::Kw(k @ ("externals" | "routines" | "groupings" | "integers" | "booleans" | "strings")) => {
                    self.i += 1;
                    self.declare(k)?;
                }
                Tok::Kw("define") => {
                    self.i += 1;
                    self.define()?;
                }
                Tok::Kw("backwardmode") => {
                    self.i += 1;
                    self.expect("(")?;
                    let was = self.backward;
                    self.backward = true;
                    while !self.is_kw(")") {
                        if self.is_kw("define") {
                            self.i += 1;
                            self.define()?;
                        } else {
                            return self.err("define expected in backwardmode");
                        }
                    }
                    self.backward = was;
                    self.expect(")")?;
                }
                _ => return self.err("unexpected token at top level"),
            }
        }
        Ok(())
    }

    fn define(&mut self) -> Result<(), String> {
        match self.kind()? {
            Kind::Routine(r) => {
                self.expect("as")?;
                self.pending_substring = None;
                let c = self.command()?;
                self.prog.routines[r] = Some(c);
                Ok(())
            }
            Kind::Grouping(g) => {
                let mut items = Vec::new();
                let mut op = '+';
                loop {
                    match self.next() {
                        Some(Tok::Str(s)) => items.push((op, GroupItem::Lit(s))),
                        Some(Tok::Name(n)) => match self.names.get(&n) {
                            Some(Kind::Grouping(h)) => items.push((op, GroupItem::Name(*h))),
                            _ => return self.err("grouping expected"),
                        },
                        _ => return self.err("grouping definition"),
                    }
                    if self.is_kw("+") {
                        op = '+';
                        self.i += 1;
                    } else if self.is_kw("-") {
                        op = '-';
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                self.grouping_defs[g] = Some(items);
                Ok(())
            }
            _ => self.err("define of a variable"),
        }
    }

    fn grouping(&mut self, g: usize, seen: &mut Vec<usize>) -> Result<BTreeSet<u32>, String> {
        if seen.contains(&g) {
            return self.err("recursive grouping");
        }
        seen.push(g);
        let items = self.grouping_defs[g].clone().ok_or_else(|| "grouping not defined".to_string())?;
        let mut set = BTreeSet::new();
        for (op, item) in items {
            let chars: BTreeSet<u32> = match item {
                GroupItem::Lit(s) => String::from_utf8_lossy(&s).chars().map(u32::from).collect(),
                GroupItem::Name(h) => self.grouping(h, seen)?,
            };
            if op == '+' {
                set.extend(chars);
            } else {
                set.retain(|c| !chars.contains(c));
            }
        }
        seen.pop();
        Ok(set)
    }

    /// `read_C_list` after `(`.
    fn list(&mut self) -> Result<C, String> {
        let mut items = Vec::new();
        loop {
            if self.is_kw(")") {
                self.i += 1;
                break;
            }
            if self.peek().is_none() {
                return self.err("missing )");
            }
            let mut q = self.command()?;
            loop {
                if self.is_kw("or") {
                    let mut alts = vec![q];
                    while self.is_kw("or") {
                        self.i += 1;
                        alts.push(self.command()?);
                    }
                    q = C::Or(alts, self.backward);
                } else if self.is_kw("and") {
                    let mut alts = vec![q];
                    while self.is_kw("and") {
                        self.i += 1;
                        alts.push(self.command()?);
                    }
                    q = C::And(alts, self.backward);
                } else {
                    break;
                }
            }
            items.push(q);
        }
        Ok(C::Seq(items))
    }

    fn string_arg(&mut self) -> Result<S, String> {
        match self.next() {
            Some(Tok::Str(s)) => Ok(S::Lit(s)),
            Some(Tok::Name(n)) => match self.names.get(&n) {
                Some(Kind::Str(i)) => Ok(S::Var(*i)),
                _ => self.err("string variable expected"),
            },
            _ => self.err("string omitted"),
        }
    }

    fn ae(&mut self, bind: i32) -> Result<Ae, String> {
        let mut p = match self.next() {
            Some(Tok::Kw("-")) => match self.ae(100)? {
                Ae::Neg(q) => *q,
                Ae::Num(n) => Ae::Num(-n),
                q => Ae::Neg(Box::new(q)),
            },
            Some(Tok::Kw("(")) => {
                let p = self.ae(0)?;
                self.expect(")")?;
                p
            }
            Some(Tok::Name(n)) => match self.names.get(&n) {
                Some(Kind::Int(i)) => Ae::Int(*i),
                _ => return self.err("integer expected"),
            },
            Some(Tok::Kw("maxint")) => Ae::MaxInt,
            Some(Tok::Kw("minint")) => Ae::MinInt,
            Some(Tok::Kw("cursor")) => Ae::Cursor,
            Some(Tok::Kw("limit")) => Ae::Limit(self.backward),
            Some(Tok::Kw("len")) => Ae::Len,
            Some(Tok::Kw("size")) => Ae::Size,
            Some(Tok::Num(n)) => Ae::Num(n),
            Some(Tok::Kw(k @ ("lenof" | "sizeof"))) => match self.string_arg()? {
                S::Lit(s) => Ae::Num(if k == "lenof" {
                    String::from_utf8_lossy(&s).chars().count() as i32
                } else {
                    s.len() as i32
                }),
                S::Var(v) => {
                    if k == "lenof" {
                        Ae::LenOf(v)
                    } else {
                        Ae::SizeOf(v)
                    }
                }
            },
            _ => return self.err("integer expression"),
        };
        loop {
            let op = match self.peek() {
                Some(Tok::Kw(o @ ("+" | "-" | "*" | "/"))) => *o,
                _ => return Ok(p),
            };
            let b = if op == "+" || op == "-" { 1 } else { 2 };
            if b <= bind {
                return Ok(p);
            }
            self.i += 1;
            let r = self.ae(b)?;
            let ch = op.chars().next().unwrap_or('+');
            p = match (&p, &r) {
                (Ae::Num(x), Ae::Num(y)) if !(ch == '/' && *y == 0) => Ae::Num(match ch {
                    '+' => x.wrapping_add(*y),
                    '-' => x.wrapping_sub(*y),
                    '*' => x.wrapping_mul(*y),
                    _ => x.wrapping_div(*y),
                }),
                _ => Ae::Bin(ch, Box::new(p), Box::new(r)),
            };
        }
    }

    fn rel(&mut self) -> Result<&'static str, String> {
        match self.next() {
            Some(Tok::Kw(k @ ("==" | "!=" | ">" | ">=" | "<" | "<="))) => Ok(k),
            Some(Tok::Kw("=")) => Ok("=="),
            _ => self.err("relational operator expected"),
        }
    }

    fn command(&mut self) -> Result<C, String> {
        let m = self.backward;
        let t = self.next().ok_or_else(|| "unexpected end".to_string())?;
        Ok(match t {
            Tok::Kw("(") => {
                let l = self.list()?;
                match l {
                    C::Seq(mut v) if v.len() == 1 => v.pop().unwrap_or(C::True),
                    l => l,
                }
            }
            Tok::Kw("backwards") => {
                self.backward = true;
                let c = self.command();
                self.backward = m;
                C::Backwards(Box::new(c?))
            }
            Tok::Kw("reverse") => {
                self.backward = !m;
                let c = self.command();
                self.backward = m;
                C::Reverse(Box::new(c?))
            }
            Tok::Kw("not") => match self.command()? {
                C::BoolTest(b) => C::NotBoolTest(b),
                c => C::Not(Box::new(c), m),
            },
            Tok::Kw("try") => C::Try(Box::new(self.command()?), m),
            Tok::Kw("test") => C::Test(Box::new(self.command()?), m),
            Tok::Kw("do") => C::Do(Box::new(self.command()?), m),
            Tok::Kw("repeat") => C::Repeat(Box::new(self.command()?), m),
            Tok::Kw("fail") => {
                let c = self.command()?;
                if is_just_true(&c) { C::False } else { C::Fail(Box::new(c)) }
            }
            Tok::Kw("goto") => C::Goto(Box::new(self.command()?), m),
            Tok::Kw("gopast") => C::Gopast(Box::new(self.command()?), m),
            Tok::Kw(k @ ("loop" | "atleast")) => {
                let ae = self.ae(0)?;
                let c = self.command()?;
                match (k, &ae) {
                    ("loop", Ae::Num(n)) if *n <= 0 => C::True,
                    ("loop", Ae::Num(1)) => c,
                    ("atleast", Ae::Num(n)) if *n <= 0 => C::Repeat(Box::new(c), m),
                    ("loop", _) => C::Loop(ae, Box::new(c)),
                    _ => C::Atleast(ae, Box::new(c), m),
                }
            }
            Tok::Kw("setmark") => match self.kind()? {
                Kind::Int(i) => C::Setmark(i),
                _ => return self.err("integer expected"),
            },
            Tok::Kw("atmark") => match self.ae(0)? {
                Ae::Cursor => C::True,
                ae => C::Atmark(ae),
            },
            Tok::Kw("tomark") => match self.ae(0)? {
                Ae::Cursor => C::True,
                ae => C::Tomark(ae, m),
            },
            Tok::Kw("hop") => match self.ae(0)? {
                Ae::Num(1) => C::Next(m),
                Ae::Num(0) => C::True,
                Ae::Num(n) if n < 0 => C::False,
                ae => C::Hop(ae, m),
            },
            Tok::Kw("delete") => C::Delete,
            Tok::Kw("next") => C::Next(m),
            Tok::Kw("tolimit") => C::Tolimit(m),
            Tok::Kw("atlimit") => C::Atlimit(m),
            Tok::Kw("[") => C::LeftSlice(m),
            Tok::Kw("]") => C::RightSlice(m),
            Tok::Kw("true" | "?") => C::True,
            Tok::Kw("false") => C::False,
            Tok::Kw(k @ ("=>" | "->")) => match self.kind()? {
                Kind::Str(s) => {
                    if k == "->" {
                        C::SliceTo(s)
                    } else {
                        C::AssignTo(s)
                    }
                }
                _ => return self.err("string variable expected"),
            },
            Tok::Kw("=") => C::Assign(self.string_arg()?),
            Tok::Kw("insert" | "<+") => C::Insert(self.string_arg()?, m),
            Tok::Kw("attach") => C::Attach(self.string_arg()?, m),
            Tok::Kw("<-") => C::SliceFrom(self.string_arg()?),
            Tok::Kw("setlimit") => {
                let c1 = self.command()?;
                self.expect("for")?;
                let c2 = self.command()?;
                if let C::Tomark(Ae::Limit(_), _) = c1 { c2 } else { C::Setlimit(Box::new(c1), Box::new(c2), m) }
            }
            Tok::Kw(k @ ("set" | "unset")) => match self.kind()? {
                Kind::Bool(b) => {
                    if k == "set" {
                        C::Set(b)
                    } else {
                        C::Unset(b)
                    }
                }
                _ => return self.err("boolean expected"),
            },
            Tok::Kw("$") => {
                if self.is_kw("(") {
                    self.i += 1;
                    let lhs = self.ae(0)?;
                    let rel = self.rel()?;
                    let rhs = self.ae(0)?;
                    self.expect(")")?;
                    match (&lhs, &rhs) {
                        (Ae::Num(a), Ae::Num(b)) => {
                            if cmp(*a, rel, *b) {
                                C::True
                            } else {
                                C::False
                            }
                        }
                        _ => C::IntTest(lhs, rel, rhs),
                    }
                } else {
                    match self.kind()? {
                        Kind::Str(s) => {
                            self.backward = false;
                            let c = self.command();
                            self.backward = m;
                            C::StrCmd(s, Box::new(c?))
                        }
                        Kind::Int(x) => match self.next() {
                            Some(Tok::Kw(op @ ("=" | "+=" | "-=" | "*=" | "/="))) => {
                                let ae = self.ae(0)?;
                                C::IntAssign(x, op, ae)
                            }
                            Some(Tok::Kw(rel @ ("==" | "!=" | ">" | ">=" | "<" | "<="))) => {
                                C::IntTest(Ae::Int(x), rel, self.ae(0)?)
                            }
                            _ => return self.err("integer operator expected"),
                        },
                        _ => return self.err("integer or string expected after $"),
                    }
                }
            }
            Tok::Kw("non") => {
                if self.is_kw("-") {
                    self.i += 1;
                }
                match self.kind()? {
                    Kind::Grouping(g) => C::Non(g, m),
                    _ => return self.err("grouping expected"),
                }
            }
            Tok::Name(n) => match self.names.get(&n).copied() {
                Some(Kind::Bool(b)) => C::BoolTest(b),
                Some(Kind::Str(s)) => C::StrVar(s, m),
                Some(Kind::Routine(r)) => C::Call(r),
                Some(Kind::Grouping(g)) => C::Grouping(g, m),
                _ => return self.err(&format!("name {n} misplaced")),
            },
            Tok::Str(s) => {
                if s.is_empty() {
                    C::True
                } else {
                    C::Lit(s, m)
                }
            }
            Tok::Kw("among") => self.among()?,
            Tok::Kw("substring") => {
                let slot = self.prog.amongs.len();
                self.prog.amongs.push(Among::default());
                self.pending_substring = Some((slot, m));
                C::Substring(slot)
            }
            _ => {
                self.i -= 1;
                return self.err("unexpected token");
            }
        })
    }

    /// `read_among` + `make_among`.
    fn among(&mut self) -> Result<C, String> {
        let m = self.backward;
        let substring = self.pending_substring.take();
        self.expect("(")?;
        enum Item {
            Str(Vec<u8>, Option<usize>),
            Cmd(Option<C>),
        }
        let mut items = Vec::new();
        loop {
            match self.next() {
                Some(Tok::Str(s)) => {
                    let f = match self.peek() {
                        Some(Tok::Name(n)) => match self.names.get(n) {
                            Some(Kind::Routine(r)) => {
                                let r = *r;
                                self.i += 1;
                                Some(r)
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    items.push(Item::Str(s, f));
                }
                Some(Tok::Kw("(")) => {
                    let c = self.list()?;
                    let c = match c {
                        C::Seq(v) if v.iter().all(is_just_true) => None,
                        C::Seq(mut v) if v.len() == 1 => v.pop(),
                        c => Some(c),
                    };
                    items.push(Item::Cmd(c));
                }
                Some(Tok::Kw(")")) => break,
                _ => return self.err("among item"),
            }
        }
        let mut starter = None;
        if let Some(Item::Cmd(_)) = items.first()
            && let Item::Cmd(c) = items.remove(0)
        {
            starter = Some(c.unwrap_or(C::True));
        }
        let mut entries: Vec<Entry> = Vec::new();
        let mut commands: Vec<C> = Vec::new();
        let mut pending: Vec<usize> = Vec::new();
        for item in items {
            match item {
                Item::Str(s, f) => {
                    entries.push(Entry { s, function: f, result: -1 });
                    pending.push(entries.len() - 1);
                }
                Item::Cmd(None) => pending.clear(),
                Item::Cmd(Some(c)) => {
                    commands.push(c);
                    let r = commands.len() as i32;
                    for i in pending.drain(..) {
                        entries[i].result = r;
                    }
                }
            }
        }
        let mode = substring.map_or(m, |(_, sm)| sm);
        if entries.len() == 1 {
            if starter.is_some() {
                return self.err("single-string among with a starter command");
            }
            let e = entries.remove(0);
            let action = (e.result > 0).then(|| commands[(e.result - 1) as usize].clone());
            let p = if let Some((slot, sm)) = substring {
                // `substring ... among ( S (C) )` → `S ... (C)`.
                self.prog.amongs[slot] = Among::default();
                self.substitute_substring(slot, C::Lit(e.s.clone(), sm));
                action.unwrap_or(C::True)
            } else {
                match action {
                    Some(C::Seq(mut v)) => {
                        v.insert(0, C::Lit(e.s.clone(), mode));
                        C::Seq(v)
                    }
                    Some(a) => C::Seq(vec![C::Lit(e.s.clone(), mode), a]),
                    None => C::Lit(e.s.clone(), mode),
                }
            };
            return Ok(match e.function {
                Some(f) => C::And(vec![C::Call(f), p], m),
                None => p,
            });
        }
        let mut lengths: Vec<usize> = entries.iter().map(|e| e.s.len()).collect();
        lengths.sort_unstable_by(|a, b| b.cmp(a));
        lengths.dedup();
        let by_string = entries.iter().enumerate().map(|(i, e)| (e.s.clone(), i)).collect();
        let among = Among { entries, commands, backward: mode, lengths, by_string };
        let (slot, find) = match substring {
            Some((slot, _)) => (slot, false),
            None => {
                self.prog.amongs.push(Among::default());
                (self.prog.amongs.len() - 1, true)
            }
        };
        self.prog.amongs[slot] = among;
        Ok(match starter {
            None => C::Among(slot, find),
            Some(st) => {
                if find {
                    C::Seq(vec![C::Substring(slot), st, C::Among(slot, false)])
                } else {
                    C::Seq(vec![st, C::Among(slot, false)])
                }
            }
        })
    }

    /// The single-string rewrite of a `substring` already parsed: its node becomes the literal. The routine's
    /// body is still being built, so the substitution happens when the routine is stored (`fix_substrings`).
    fn substitute_substring(&mut self, slot: usize, lit: C) {
        self.substring_literals.push((slot, lit));
    }
}

pub fn cmp(a: i32, rel: &str, b: i32) -> bool {
    match rel {
        "==" => a == b,
        "!=" => a != b,
        ">" => a > b,
        ">=" => a >= b,
        "<" => a < b,
        _ => a <= b,
    }
}

/// Replaces `Substring(slot)` nodes by their single-string literal.
fn fix_substrings(c: &mut C, subs: &[(usize, C)]) {
    match c {
        C::Substring(slot) => {
            if let Some((_, lit)) = subs.iter().find(|(s, _)| s == slot) {
                *c = lit.clone();
            }
        }
        C::Seq(v) | C::Or(v, _) | C::And(v, _) => v.iter_mut().for_each(|x| fix_substrings(x, subs)),
        C::Not(x, _)
        | C::Test(x, _)
        | C::Try(x, _)
        | C::Do(x, _)
        | C::Fail(x)
        | C::Repeat(x, _)
        | C::Backwards(x)
        | C::Reverse(x)
        | C::StrCmd(_, x) => {
            fix_substrings(x, subs);
        }
        C::Loop(_, x) | C::Atleast(_, x, _) | C::Goto(x, _) | C::Gopast(x, _) => fix_substrings(x, subs),
        C::Setlimit(a, b, _) => {
            fix_substrings(a, subs);
            fix_substrings(b, subs);
        }
        _ => {}
    }
}

pub fn parse(src: &str) -> Result<Program, String> {
    let mut p = Parser {
        t: tokens(src)?,
        i: 0,
        names: HashMap::new(),
        prog: Program::default(),
        backward: false,
        pending_substring: None,
        grouping_defs: Vec::new(),
        substring_literals: Vec::new(),
    };
    p.program()?;
    for g in 0..p.prog.groupings.len() {
        let set = p.grouping(g, &mut Vec::new())?;
        p.prog.groupings[g] = set;
    }
    let subs = std::mem::take(&mut p.substring_literals);
    if !subs.is_empty() {
        for r in p.prog.routines.iter_mut().flatten() {
            fix_substrings(r, &subs);
        }
        for a in &mut p.prog.amongs {
            for c in &mut a.commands {
                fix_substrings(c, &subs);
            }
        }
    }
    if p.prog.stem.is_none() {
        return Err("no external stem".into());
    }
    Ok(p.prog)
}
