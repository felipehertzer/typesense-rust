//! Runs a Snowball program as the C code the compiler generates for it does (compiler/generator_c.c and
//! runtime/utilities.c at v31's pin): byte positions over the UTF-8 string, `get_utf8` decoding cut at the
//! limit, `find_among`'s longest-match-first order with its gating routines, `replace_s` cursor and limit
//! adjustments, `insert_s` / `slice_from` / `slice_del` bra and ket updates.

use crate::parser::{Ae, C, Program, S, cmp};

pub struct Env<'p> {
    pub p: Vec<u8>,
    c: i32,
    l: i32,
    lb: i32,
    bra: i32,
    ket: i32,
    ints: Vec<i32>,
    bools: Vec<bool>,
    strs: Vec<Vec<u8>>,
    among_var: Vec<i32>,
    prog: &'p Program,
    /// A slice operation found an invalid slice (the C runtime's error): the stem fails.
    pub error: bool,
}

/// `get_utf8`: the code point at `c` and its width, the decoding cut at `l`; 0 at the limit.
fn get_utf8(p: &[u8], c: i32, l: i32) -> (i32, u32) {
    if c >= l {
        return (0, 0);
    }
    let mut c = c as usize;
    let l = l as usize;
    let b0 = u32::from(p[c]);
    c += 1;
    if b0 < 0xC0 || c == l {
        return (1, b0);
    }
    let b1 = u32::from(p[c]) & 0x3F;
    c += 1;
    if b0 < 0xE0 || c == l {
        return (2, (b0 & 0x1F) << 6 | b1);
    }
    let b2 = u32::from(p[c]) & 0x3F;
    c += 1;
    if b0 < 0xF0 || c == l {
        return (3, (b0 & 0xF) << 12 | b1 << 6 | b2);
    }
    (4, (b0 & 0x7) << 18 | b1 << 12 | b2 << 6 | (u32::from(p[c]) & 0x3F))
}

/// `get_b_utf8`: the code point before `c` and its width, the decoding cut at `lb`.
fn get_b_utf8(p: &[u8], c: i32, lb: i32) -> (i32, u32) {
    if c <= lb {
        return (0, 0);
    }
    let mut c = c;
    c -= 1;
    let mut b = u32::from(p[c as usize]);
    if b < 0x80 || c == lb {
        return (1, b);
    }
    let mut a = b & 0x3F;
    c -= 1;
    b = u32::from(p[c as usize]);
    if b >= 0xC0 || c == lb {
        return (2, (b & 0x1F) << 6 | a);
    }
    a |= (b & 0x3F) << 6;
    c -= 1;
    b = u32::from(p[c as usize]);
    if b >= 0xE0 || c == lb {
        return (3, (b & 0xF) << 12 | a);
    }
    c -= 1;
    (4, (u32::from(p[c as usize]) & 0x7) << 18 | (b & 0x3F) << 12 | a)
}

/// `skip_utf8`: `n` characters forward from `c` within `l`, or -1.
fn skip_utf8(p: &[u8], mut c: i32, l: i32, n: i32) -> i32 {
    if n < 0 {
        return -1;
    }
    for _ in 0..n {
        if c >= l {
            return -1;
        }
        let b = p[c as usize];
        c += 1;
        if b >= 0xC0 {
            while c < l {
                let b = p[c as usize];
                if !(0x80..0xC0).contains(&b) {
                    break;
                }
                c += 1;
            }
        }
    }
    c
}

/// `skip_b_utf8`: `n` characters back from `c` within `lb`, or -1.
fn skip_b_utf8(p: &[u8], mut c: i32, lb: i32, n: i32) -> i32 {
    if n < 0 {
        return -1;
    }
    for _ in 0..n {
        if c <= lb {
            return -1;
        }
        c -= 1;
        let b = p[c as usize];
        if b >= 0x80 {
            while c > lb {
                let b = p[c as usize];
                if b >= 0xC0 {
                    break;
                }
                c -= 1;
            }
        }
    }
    c
}

fn len_utf8(p: &[u8]) -> i32 {
    p.iter().filter(|&&b| !(0x80..0xC0).contains(&b)).count() as i32
}

impl<'p> Env<'p> {
    pub fn new(prog: &'p Program, word: &[u8]) -> Self {
        let n = word.len() as i32;
        Env {
            p: word.to_vec(),
            c: 0,
            l: n,
            lb: 0,
            bra: 0,
            ket: n,
            ints: vec![0; prog.n_ints],
            bools: vec![false; prog.n_bools],
            strs: vec![Vec::new(); prog.n_strs],
            among_var: vec![0; prog.amongs.len()],
            prog,
            error: false,
        }
    }

    pub fn call(&mut self, r: usize) -> bool {
        let prog = self.prog;
        match &prog.routines[r] {
            Some(body) => self.run(body),
            None => false,
        }
    }

    fn ae(&self, a: &Ae) -> i32 {
        match a {
            Ae::Num(n) => *n,
            Ae::Int(i) => self.ints[*i],
            Ae::Neg(x) => self.ae(x).wrapping_neg(),
            Ae::Bin(op, x, y) => {
                let (x, y) = (self.ae(x), self.ae(y));
                match op {
                    '+' => x.wrapping_add(y),
                    '-' => x.wrapping_sub(y),
                    '*' => x.wrapping_mul(y),
                    _ => {
                        if y == 0 {
                            0
                        } else {
                            x.wrapping_div(y)
                        }
                    }
                }
            }
            Ae::Cursor => self.c,
            Ae::Limit(back) => {
                if *back {
                    self.lb
                } else {
                    self.l
                }
            }
            Ae::Len => len_utf8(&self.p),
            Ae::Size => self.p.len() as i32,
            Ae::LenOf(s) => len_utf8(&self.strs[*s]),
            Ae::SizeOf(s) => self.strs[*s].len() as i32,
            Ae::MaxInt => i32::MAX,
            Ae::MinInt => i32::MIN,
        }
    }

    fn string(&self, s: &S) -> Vec<u8> {
        match s {
            S::Lit(b) => b.clone(),
            S::Var(v) => self.strs[*v].clone(),
        }
    }

    fn in_set(&self, g: usize, ch: u32) -> bool {
        self.prog.groupings[g].contains(&ch)
    }

    /// The grouping command (`in_grouping_U` / `in_grouping_b_U` with repeat 0).
    fn grouping(&mut self, g: usize, back: bool, inside: bool) -> bool {
        let (w, ch) = if back { get_b_utf8(&self.p, self.c, self.lb) } else { get_utf8(&self.p, self.c, self.l) };
        if w == 0 || self.in_set(g, ch) != inside {
            return false;
        }
        if back {
            self.c -= w;
        } else {
            self.c += w;
        }
        true
    }

    fn eq_s(&mut self, s: &[u8], back: bool) -> bool {
        let n = s.len() as i32;
        if back {
            if self.c - self.lb < n || &self.p[(self.c - n) as usize..self.c as usize] != s {
                return false;
            }
            self.c -= n;
        } else {
            if self.l - self.c < n || &self.p[self.c as usize..(self.c + n) as usize] != s {
                return false;
            }
            self.c += n;
        }
        true
    }

    /// `replace_s`.
    fn replace_s(&mut self, bra: i32, ket: i32, s: &[u8]) -> i32 {
        let adjustment = s.len() as i32 - (ket - bra);
        self.p.splice(bra as usize..ket as usize, s.iter().copied());
        if adjustment != 0 {
            self.l += adjustment;
            if self.c >= ket {
                self.c += adjustment;
            } else if self.c > bra {
                self.c = bra;
            }
        }
        adjustment
    }

    fn slice_ok(&mut self) -> bool {
        let ok = self.bra >= 0 && self.bra <= self.ket && self.ket <= self.l && self.l as usize <= self.p.len();
        if !ok {
            self.error = true;
        }
        ok
    }

    fn slice_from(&mut self, s: &[u8]) -> bool {
        if !self.slice_ok() {
            return false;
        }
        self.replace_s(self.bra, self.ket, s);
        self.ket = self.bra + s.len() as i32;
        true
    }

    fn slice_del(&mut self) -> bool {
        if !self.slice_ok() {
            return false;
        }
        let size = self.ket - self.bra;
        if size != 0 {
            self.p.drain(self.bra as usize..self.ket as usize);
            self.l -= size;
            if self.c >= self.ket {
                self.c -= size;
            } else if self.c > self.bra {
                self.c = self.bra;
            }
            self.ket = self.bra;
        }
        true
    }

    fn insert_s(&mut self, bra: i32, ket: i32, s: &[u8]) {
        self.replace_s(bra, ket, s);
        if bra <= self.ket {
            let adjustment = s.len() as i32 - (ket - bra);
            self.ket += adjustment;
            if bra <= self.bra {
                self.bra += adjustment;
            }
        }
    }

    /// `find_among` / `find_among_b`: the longest string matching at the cursor whose gating routine (if
    /// any) succeeds, then shorter ones; its result, or 0.
    fn find_among(&mut self, slot: usize) -> i32 {
        let prog = self.prog;
        let a = &prog.amongs[slot];
        let c = self.c;
        for &n in &a.lengths {
            let n = n as i32;
            let piece = if a.backward {
                if c - self.lb < n {
                    continue;
                }
                &self.p[(c - n) as usize..c as usize]
            } else {
                if self.l - c < n {
                    continue;
                }
                &self.p[c as usize..(c + n) as usize]
            };
            let Some(&i) = a.by_string.get(piece) else { continue };
            let e = &a.entries[i];
            let after = if a.backward { c - n } else { c + n };
            self.c = after;
            match e.function {
                None => return e.result,
                Some(f) => {
                    if self.call(f) {
                        self.c = after;
                        return e.result;
                    }
                }
            }
        }
        0
    }

    /// `write_savecursor`: in backward mode the distance from the limit, which a change behind the cursor
    /// leaves right.
    fn save(&self, back: bool) -> i32 {
        if back { self.l - self.c } else { self.c }
    }

    fn restore(&mut self, back: bool, saved: i32) {
        self.c = if back { self.l - saved } else { saved };
    }

    pub fn run(&mut self, cmd: &C) -> bool {
        match cmd {
            C::Seq(v) => v.iter().all(|c| self.run(c)),
            C::Or(v, back) => {
                let c0 = self.save(*back);
                for alt in v {
                    if self.run(alt) {
                        return true;
                    }
                    self.restore(*back, c0);
                }
                false
            }
            C::And(v, back) => {
                let c0 = self.save(*back);
                let (last, rest) = v.split_last().expect("and");
                for x in rest {
                    if !self.run(x) {
                        return false;
                    }
                    self.restore(*back, c0);
                }
                self.run(last)
            }
            C::Not(x, back) => {
                let c0 = self.save(*back);
                if self.run(x) {
                    return false;
                }
                self.restore(*back, c0);
                true
            }
            C::Test(x, back) => {
                let c0 = self.save(*back);
                if !self.run(x) {
                    return false;
                }
                self.restore(*back, c0);
                true
            }
            C::Try(x, back) => {
                let c0 = self.save(*back);
                if !self.run(x) {
                    self.restore(*back, c0);
                }
                true
            }
            C::Do(x, back) => {
                let c0 = self.save(*back);
                self.run(x);
                self.restore(*back, c0);
                true
            }
            C::Fail(x) => {
                self.run(x);
                false
            }
            C::Repeat(x, back) => {
                loop {
                    let c0 = self.save(*back);
                    if !self.run(x) {
                        self.restore(*back, c0);
                        break;
                    }
                }
                true
            }
            C::Loop(ae, x) => {
                let n = self.ae(ae);
                for _ in 0..n.max(0) {
                    if !self.run(x) {
                        return false;
                    }
                }
                true
            }
            C::Atleast(ae, x, back) => {
                let mut n = self.ae(ae);
                loop {
                    let c0 = self.save(*back);
                    if !self.run(x) {
                        self.restore(*back, c0);
                        break;
                    }
                    n -= 1;
                }
                n <= 0
            }
            C::Goto(x, back) | C::Gopast(x, back) => {
                let goto = matches!(cmd, C::Goto(..));
                loop {
                    let c0 = self.save(*back);
                    if self.run(x) {
                        if goto {
                            self.restore(*back, c0);
                        }
                        return true;
                    }
                    self.restore(*back, c0);
                    let ret = if *back {
                        skip_b_utf8(&self.p, self.c, self.lb, 1)
                    } else {
                        skip_utf8(&self.p, self.c, self.l, 1)
                    };
                    if ret < 0 {
                        return false;
                    }
                    self.c = ret;
                }
            }
            C::Backwards(x) => {
                self.lb = self.c;
                self.c = self.l;
                if !self.run(x) {
                    return false;
                }
                self.c = self.lb;
                true
            }
            C::Reverse(_) => {
                self.error = true;
                false
            }
            C::Setlimit(c1, c2, back) => {
                let c0 = self.save(*back);
                if !self.run(c1) {
                    return false;
                }
                if *back {
                    let mlimit = self.lb;
                    self.lb = self.c;
                    self.restore(true, c0);
                    let r = self.run(c2);
                    self.lb = mlimit;
                    r
                } else {
                    let mlimit = self.l - self.c;
                    self.l = self.c;
                    self.c = c0;
                    let r = self.run(c2);
                    self.l += mlimit;
                    r
                }
            }
            C::Hop(ae, back) => {
                let n = self.ae(ae);
                let ret = if *back {
                    skip_b_utf8(&self.p, self.c, self.lb, n)
                } else {
                    skip_utf8(&self.p, self.c, self.l, n)
                };
                if ret < 0 {
                    return false;
                }
                self.c = ret;
                true
            }
            C::Next(back) => {
                let ret = if *back {
                    skip_b_utf8(&self.p, self.c, self.lb, 1)
                } else {
                    skip_utf8(&self.p, self.c, self.l, 1)
                };
                if ret < 0 {
                    return false;
                }
                self.c = ret;
                true
            }
            C::Tomark(ae, back) => {
                let v = self.ae(ae);
                if (!*back && self.c > v) || (*back && self.c < v) {
                    return false;
                }
                self.c = v;
                true
            }
            C::Atmark(ae) => self.c == self.ae(ae),
            C::Setmark(i) => {
                self.ints[*i] = self.c;
                true
            }
            C::Atlimit(back) => {
                if *back {
                    self.c <= self.lb
                } else {
                    self.c >= self.l
                }
            }
            C::Tolimit(back) => {
                self.c = if *back { self.lb } else { self.l };
                true
            }
            C::LeftSlice(back) => {
                if *back {
                    self.ket = self.c;
                } else {
                    self.bra = self.c;
                }
                true
            }
            C::RightSlice(back) => {
                if *back {
                    self.bra = self.c;
                } else {
                    self.ket = self.c;
                }
                true
            }
            C::SliceFrom(s) => {
                let s = self.string(s);
                self.slice_from(&s)
            }
            C::Delete => self.slice_del(),
            C::Insert(s, back) | C::Attach(s, back) => {
                let s = self.string(s);
                let keep_c = matches!(cmd, C::Attach(..)) != *back;
                let c0 = self.c;
                self.insert_s(self.c, self.c, &s);
                if keep_c {
                    self.c = c0;
                }
                true
            }
            C::Assign(s) => {
                // Forward: like `attach` over cursor..limit; there is no backward use in the stemmers.
                let s = self.string(s);
                let c0 = self.c;
                self.insert_s(self.c, self.l, &s);
                self.c = c0;
                true
            }
            C::SliceTo(v) => {
                if !self.slice_ok() {
                    return false;
                }
                self.strs[*v] = self.p[self.bra as usize..self.ket as usize].to_vec();
                true
            }
            C::AssignTo(v) => {
                self.strs[*v] = self.p[..self.l as usize].to_vec();
                true
            }
            C::Set(b) => {
                self.bools[*b] = true;
                true
            }
            C::Unset(b) => {
                self.bools[*b] = false;
                true
            }
            C::BoolTest(b) => self.bools[*b],
            C::NotBoolTest(b) => !self.bools[*b],
            C::IntAssign(x, op, ae) => {
                let v = self.ae(ae);
                let cur = self.ints[*x];
                self.ints[*x] = match *op {
                    "=" => v,
                    "+=" => cur.wrapping_add(v),
                    "-=" => cur.wrapping_sub(v),
                    "*=" => cur.wrapping_mul(v),
                    _ => {
                        if v == 0 {
                            i32::MAX
                        } else {
                            cur.wrapping_div(v)
                        }
                    }
                };
                true
            }
            C::IntTest(a, rel, b) => cmp(self.ae(a), rel, self.ae(b)),
            C::StrCmd(s, x) => {
                let saved = (std::mem::take(&mut self.p), self.c, self.l, self.lb, self.bra, self.ket);
                // The C code sets only p, c, lb and l (bra and ket stay the outer string's).
                self.p = std::mem::take(&mut self.strs[*s]);
                self.c = 0;
                self.lb = 0;
                self.l = self.p.len() as i32;
                let r = self.run(x);
                self.strs[*s] = std::mem::take(&mut self.p);
                (self.p, self.c, self.l, self.lb, self.bra, self.ket) = saved;
                r
            }
            C::Call(r) => self.call(*r),
            C::Grouping(g, back) => self.grouping(*g, *back, true),
            C::Non(g, back) => self.grouping(*g, *back, false),
            C::Lit(s, back) => self.eq_s(s, *back),
            C::StrVar(v, back) => {
                let s = self.strs[*v].clone();
                self.eq_s(&s, *back)
            }
            C::Substring(slot) => {
                let r = self.find_among(*slot);
                self.among_var[*slot] = r;
                r != 0
            }
            C::Among(slot, find) => {
                let r = if *find {
                    let r = self.find_among(*slot);
                    self.among_var[*slot] = r;
                    r
                } else {
                    self.among_var[*slot]
                };
                if r == 0 {
                    return false;
                }
                if r < 0 {
                    return true;
                }
                let prog = self.prog;
                self.run(&prog.amongs[*slot].commands[(r - 1) as usize])
            }
            C::True => true,
            C::False => false,
        }
    }
}
