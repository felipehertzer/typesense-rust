//! v31's `JapaneseLocalizer` (src/japanese_localizer.cpp): libkakasi (typesense/kakasi 77f2d1ce) run as
//! `kakasi -JH -KH -s -iutf8 -outf8` with v31's dictionaries (`JA_DATA::kanwa_dict`, `itaji_dict`, here in
//! `data/kakasi/`): kanji and katakana become hiragana, with a space where a reading starts, the rest passes as it
//! is. The text goes through EUC-JP as in kakasi (`iconv` both ways).
//!
//! Deviations:
//! - a character EUC-JP does not have (an emoji, an accented letter, a kanji outside JIS X 0208) passes through
//!   unchanged; v31's kakasi drops it (`iconv` fails and the character is skipped), so "café" became "caf" and a
//!   lone "魈" nothing;
//! - a JIS X 0212 kanji is one of those (v31 read its 3-byte EUC-JP as a JIS X 0208 code: another kanji's reading);
//! - the conversion state is per text (v31's static state was shared by every text, under a lock).

use std::sync::OnceLock;

const ASCII: u8 = 0;
const JISROMAN: u8 = 1;
const GRAPHIC: u8 = 2;
const KATAKANA: u8 = 3;
const JIS78: u8 = 4;
const JIS83: u8 = 5;
/// A character EUC-JP does not have, passed through (see the deviations).
const UNICODE: u8 = 126;
const OTHER: u8 = 127;

const SETG0: usize = 0;
const SETG1: usize = 1;
const SETG2: usize = 2;
const SETG3: usize = 3;

const KAKASIBUF: usize = 256;
const EOF_BYTE: i32 = -1;

/// kakasi's `Character` (`u` carries a passed-through character).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Ch {
    ty: u8,
    c1: u8,
    c2: u8,
    u: char,
}

impl Ch {
    const END: Ch = Ch { ty: OTHER, c1: 0, c2: 0, u: '\0' };

    fn new(ty: u8, c1: u8, c2: u8) -> Ch {
        Ch { ty, c1, c2, u: '\0' }
    }
}

// ---------------------------------------------------------------------------------------------------
// Dictionaries.

struct Entry {
    /// The kanji after the first one (EUC-JP bytes).
    kanji: Vec<u8>,
    yomi: Vec<u8>,
    tail: u8,
    /// `kanji_yomi.length`: the bytes of the whole kanji (with the first), plus 1 with an okurigana letter.
    length: usize,
}

struct Kanwa {
    data: &'static [u8],
    /// `kanwa[0x60][0x60]`: (offset, entries) of each first kanji.
    table: Vec<(usize, usize)>,
    /// The entries of each first kanji, read when first needed (`add_kanwa`).
    entries: Vec<OnceLock<Vec<Entry>>>,
    /// `ittbl1`, `ittbl2`: a variant kanji's standard form.
    itaiji: Vec<(u8, u8)>,
}

fn kanwa() -> &'static Kanwa {
    static K: OnceLock<Kanwa> = OnceLock::new();
    K.get_or_init(|| {
        let data: &'static [u8] = include_bytes!("../data/kakasi/kanwa.dict");
        let le = |o: usize| u32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]) as usize;
        // "KAKASI", the endian mark, the table's offset.
        let base = if &data[..6] == b"KAKASI" { le(8) } else { 6 };
        let table = (0..0x60 * 0x60).map(|i| (le(base + i * 8), le(base + i * 8 + 4))).collect();
        let mut itaiji: Vec<(u8, u8)> =
            (0..0x80 * 0x80).map(|i| (((i >> 7) as u8) | 0x80, ((i & 0x7f) as u8) | 0x80)).collect();
        // `mkitaijitbl`: lines of `n1 n2 o1 o2`.
        for line in include_bytes!("../data/kakasi/itaiji.dict").split(|&b| b == b'\n') {
            if line.len() >= 4 {
                itaiji[((line[0] & 0x7f) as usize) << 7 | (line[1] & 0x7f) as usize] = (line[2], line[3]);
            }
        }
        Kanwa { data, table, entries: (0..0x80 * 0x80).map(|_| OnceLock::new()).collect(), itaiji }
    })
}

impl Kanwa {
    /// `itaijiknj`.
    fn itaiji(&self, c1: u8, c2: u8) -> (u8, u8) {
        self.itaiji[((c1 & 0x7f) as usize) << 7 | (c2 & 0x7f) as usize]
    }

    /// `add_kanwa` + `jisyo_table[c1][c2]`.
    fn entries(&self, c1: u8, c2: u8) -> &[Entry] {
        let (c1, c2) = ((c1 & 0x7f) as usize, (c2 & 0x7f) as usize);
        self.entries[c1 << 7 | c2].get_or_init(|| {
            if c1 < 0x20 || c2 < 0x20 {
                return Vec::new();
            }
            let (mut p, n) = self.table[(c1 - 0x20) * 0x60 + (c2 - 0x20)];
            let d = self.data;
            let mut out = Vec::with_capacity(n);
            for _ in 0..n {
                if p + 2 > d.len() {
                    break;
                }
                let tail = d[p];
                let len = d[p + 1] as usize;
                let kanji = d.get(p + 2..p + 2 + len).unwrap_or_default().to_vec();
                p += 2 + len;
                let ylen = d.get(p).copied().unwrap_or(0) as usize;
                let yomi = d.get(p + 1..p + 1 + ylen).unwrap_or_default().to_vec();
                p += 1 + ylen;
                out.push(Entry { length: len + if tail == 0 { 2 } else { 3 }, kanji, yomi, tail });
            }
            out
        })
    }
}

// ---------------------------------------------------------------------------------------------------
// EUC-JP (`iconv` "EUC-JP" ⇄ "UTF-8", GNU libiconv's JIS X 0208).

/// The five cells where libiconv's JIS X 0208 differs from the WHATWG table `encoding_rs` has.
const LIBICONV_CELLS: [((u8, u8), char, char); 5] = [
    ((0xA1, 0xC2), '\u{2016}', '\u{2225}'),
    ((0xA1, 0xDD), '\u{2212}', '\u{FF0D}'),
    ((0xA1, 0xF1), '\u{00A2}', '\u{FFE0}'),
    ((0xA1, 0xF2), '\u{00A3}', '\u{FFE1}'),
    ((0xA2, 0xCC), '\u{00AC}', '\u{FFE2}'),
];

/// A character's EUC-JP bytes (ASCII, JIS X 0201 kana, JIS X 0208), or None.
fn to_euc(ch: char) -> Option<Vec<u8>> {
    for ((a, b), iconv, whatwg) in LIBICONV_CELLS {
        if ch == iconv {
            return Some(vec![a, b]);
        }
        if ch == whatwg {
            return None;
        }
    }
    let mut buf = [0u8; 4];
    let (bytes, _, unmappable) = encoding_rs::EUC_JP.encode(ch.encode_utf8(&mut buf));
    if unmappable {
        return None;
    }
    let b = bytes.into_owned();
    // JIS X 0208 rows only (WHATWG also has NEC's row 13 and IBM's rows 89-92).
    if b.len() == 2 && b[0] != 0x8E && ((0xA9..=0xAF).contains(&b[0]) || b[0] >= 0xF5) {
        return None;
    }
    Some(b)
}

/// `pututf8`: two EUC-JP bytes as UTF-8; nothing for a code without a character.
fn from_euc(b1: u8, b2: u8, out: &mut Vec<u8>) {
    for ((a, b), iconv, _) in LIBICONV_CELLS {
        if (b1, b2) == (a, b) {
            let mut buf = [0u8; 4];
            out.extend_from_slice(iconv.encode_utf8(&mut buf).as_bytes());
            return;
        }
    }
    if b1 != 0x8E && ((0xA9..=0xAF).contains(&b1) || b1 >= 0xF5) {
        return;
    }
    if let Some(s) = encoding_rs::EUC_JP.decode_without_bom_handling_and_without_replacement(&[b1, b2]) {
        out.extend_from_slice(s.as_bytes());
    }
}

/// `exc78_83`: JIS C 6226-1978 ⇄ JIS X 0208-1983 for the 22 swapped kanji.
fn exc78_83(c: &mut Ch) {
    const T: [[[u8; 2]; 2]; 22] = [
        [[0xb0, 0xb3], [0xf2, 0xcd]],
        [[0xb2, 0xa9], [0xf2, 0xf4]],
        [[0xb3, 0xc2], [0xe9, 0xda]],
        [[0xb3, 0xc9], [0xd9, 0xf8]],
        [[0xb3, 0xf6], [0xe3, 0xde]],
        [[0xb4, 0xc3], [0xde, 0xf5]],
        [[0xb4, 0xd2], [0xeb, 0xdd]],
        [[0xb7, 0xdb], [0xf0, 0xf4]],
        [[0xb9, 0xdc], [0xe2, 0xe8]],
        [[0xbc, 0xc9], [0xe9, 0xa2]],
        [[0xbf, 0xd9], [0xf0, 0xd7]],
        [[0xc1, 0xa8], [0xec, 0xcd]],
        [[0xc4, 0xdb], [0xd4, 0xe4]],
        [[0xc5, 0xd7], [0xe2, 0xea]],
        [[0xc5, 0xee], [0xdb, 0xed]],
        [[0xc5, 0xf3], [0xde, 0xb9]],
        [[0xc6, 0xf6], [0xed, 0xee]],
        [[0xc7, 0xe8], [0xea, 0xa4]],
        [[0xc9, 0xb0], [0xdb, 0xd8]],
        [[0xcb, 0xf9], [0xd0, 0xd6]],
        [[0xcc, 0xf9], [0xe9, 0xae]],
        [[0xcf, 0xb6], [0xe4, 0xc6]],
    ];
    c.ty = match c.ty {
        JIS78 => JIS83,
        JIS83 => JIS78,
        _ => return,
    };
    for [a, b] in T {
        if [c.c1, c.c2] == a {
            [c.c1, c.c2] = b;
            return;
        }
        if [c.c1, c.c2] == b {
            [c.c1, c.c2] = a;
            return;
        }
    }
}

// ---------------------------------------------------------------------------------------------------
// The converter (libkakasi.c, libkanjiio.c).

struct Kakasi<'a> {
    input: &'a [u8],
    pos: usize,
    input_stack: Vec<u8>,
    kanji_buf: Option<Ch>,
    utf8converted: bool,
    input_gl: usize,
    input_gr: usize,
    input_g: [u8; 5],
    output_gl: usize,
    output_gr: usize,
    output_g: [u8; 5],
    separator_out: u8,
    terminate_done: bool,
    kanji_digest: bool,
    /// The last conversion's result (`n`).
    n: [Ch; KAKASIBUF],
    out: Vec<u8>,
}

/// `cl_table` of `J2_cletter`: the romaji initials of each hiragana (an okurigana letter's kana).
const CL_TABLE: [&str; 96] = [
    "",
    "aiueow",
    "aiueow",
    "aiueow",
    "aiueow",
    "aiueow",
    "aiueow",
    "aiueow",
    "aiueow",
    "aiueow",
    "aiueow",
    "k",
    "g",
    "k",
    "g",
    "k",
    "g",
    "k",
    "g",
    "k",
    "g",
    "s",
    "zj",
    "s",
    "zj",
    "s",
    "zj",
    "s",
    "zj",
    "s",
    "zj",
    "t",
    "d",
    "tc",
    "d",
    "aiueokstchgzjfdbpw",
    "t",
    "d",
    "t",
    "d",
    "t",
    "d",
    "n",
    "n",
    "n",
    "n",
    "n",
    "h",
    "b",
    "p",
    "h",
    "b",
    "p",
    "hf",
    "b",
    "p",
    "h",
    "b",
    "p",
    "h",
    "b",
    "p",
    "m",
    "m",
    "m",
    "m",
    "m",
    "y",
    "y",
    "y",
    "y",
    "y",
    "y",
    "rl",
    "rl",
    "rl",
    "rl",
    "rl",
    "wiueo",
    "wiueo",
    "wiueo",
    "wiueo",
    "w",
    "n",
    "v",
    "k",
    "k",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
    "",
];

/// `J2_cletter`: 0 when the kana (c1, c2) can follow okurigana letter `l`.
fn j2_cletter(l: u8, c1: u8, c2: u8) -> bool {
    !(c1 == 0xa4 && (0xa0..0xff).contains(&c2) && CL_TABLE[(c2 - 0xa0) as usize].bytes().any(|p| p == l))
}

/// C `strncmp(a, b, n) == 0` over NUL-terminated byte strings (`b` ends at its length).
fn strneq(a: &[u8], b: &[u8], n: usize) -> bool {
    for i in 0..n {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
    }
    true
}

/// A C string's bytes (to the first NUL).
fn cstr(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())]
}

/// `J2append`: EUC-JP bytes as characters.
fn j2append(n: &mut [Ch], s: &[u8]) {
    let (mut i, mut j) = (0, 0);
    while i < s.len() && j + 1 < n.len() {
        if s[i] > 0xa0 {
            n[j] = Ch::new(JIS83, s[i], s.get(i + 1).copied().unwrap_or(0));
            i += 1;
        } else {
            n[j] = Ch::new(ASCII, s[i], 0);
        }
        i += 1;
        j += 1;
    }
    n[j] = Ch::END;
}

/// `J2H`: the reading of the longest dictionary word the kanji at `c` start; negative when a longer one could
/// still match the characters that follow.
fn j2h(c: &[Ch], n: &mut [Ch]) -> i32 {
    let k = kanwa();
    let mut jstr = [0u8; KAKASIBUF];
    let mut i = 0;
    while i * 2 < KAKASIBUF - 2 && i < c.len() && c[i].c1 != 0 {
        if c[i].ty == JIS83 || c[i].ty == JIS78 {
            let (a, b) = k.itaiji(c[i].c1, c[i].c2);
            jstr[i * 2] = a;
            jstr[i * 2 + 1] = b;
        }
        i += 1;
    }
    jstr[i * 2] = 0;
    let clen = i * 2;
    let (mut max_len, mut match_more) = (0usize, false);
    let mut hstr: Vec<u8> = Vec::new();
    for e in k.entries(jstr[0], jstr[1]) {
        let length = e.length;
        if clen >= length {
            let cmp = if length & 1 == 1 { length - 3 } else { length - 2 };
            if !strneq(&jstr[2..], &e.kanji, cmp) {
                continue;
            }
            if length & 1 == 1 && j2_cletter(e.tail, jstr[length - 1], jstr[length]) {
                continue;
            }
            if max_len < length {
                hstr.clone_from(&e.yomi);
                if length & 1 == 1 {
                    // `sprintf("%s%c%c")`: a NUL ends the string.
                    hstr.extend([jstr[length - 1], jstr[length]]);
                }
                hstr = cstr(&hstr).to_vec();
                max_len = length;
            }
        } else if clen == 2 || strneq(&jstr[2..], &e.kanji, clen - 2) {
            match_more = true;
        }
    }
    if max_len == 0 {
        n[0] = Ch::END;
        return 1;
    }
    // A small "tsu" ending the word takes the kana after it.
    let h = (max_len - 1) & !1;
    if jstr[h] == 0xa4 && jstr[h + 1] == 0xc3 {
        if clen <= max_len + 1 {
            match_more = true;
        } else {
            max_len += 2;
            hstr.extend([jstr[h + 2], jstr[h + 3]]);
            hstr = cstr(&hstr).to_vec();
        }
    }
    j2append(n, &hstr);
    let r = max_len.div_ceil(2) as i32;
    if match_more { -r } else { r }
}

/// `K2H`: a katakana as hiragana.
fn k2h(c: &[Ch], n: &mut [Ch]) -> i32 {
    let c0 = c[0];
    let set = |n: &mut [Ch], v: &[(u8, u8)]| {
        for (i, &(a, b)) in v.iter().enumerate() {
            n[i] = Ch::new(JIS83, a, b);
        }
        n[v.len()] = Ch::END;
    };
    if c0.c1 == 0xa5 {
        match c0.c2 {
            x if x < 0xf4 => set(n, &[(0xa4, x)]),
            0xf4 => set(n, &[(0xa4, 0xa6), (0xa1, 0xab)]),
            0xf5 => set(n, &[(0xa4, 0xab)]),
            0xf6 => set(n, &[(0xa4, 0xb1)]),
            _ => n[0] = Ch::END,
        }
        return 1;
    }
    if c0.c1 == 0xa1 {
        if matches!(c0.c2, 0xbc | 0xab | 0xac) {
            set(n, &[(c0.c1, c0.c2)]);
            return 1;
        }
        if matches!(c0.c2, 0xb3 | 0xb4) {
            set(n, &[(c0.c1, c0.c2 + 2)]);
            return 1;
        }
    }
    n[0] = Ch::END;
    1
}

#[derive(Clone, Copy)]
enum Proc {
    J2H,
    K2H,
}

impl Kakasi<'_> {
    fn new(input: &[u8]) -> Kakasi<'_> {
        Kakasi {
            input,
            pos: 0,
            input_stack: Vec::new(),
            kanji_buf: None,
            utf8converted: false,
            input_gl: SETG0,
            input_gr: SETG3,
            input_g: [ASCII, KATAKANA, KATAKANA, JIS83, 4],
            output_gl: SETG0,
            output_gr: SETG3,
            output_g: [ASCII, KATAKANA, KATAKANA, JIS83, 4],
            separator_out: 0,
            terminate_done: false,
            kanji_digest: false,
            n: [Ch::END; KAKASIBUF],
            out: Vec::new(),
        }
    }

    fn get1byte(&mut self) -> i32 {
        if let Some(b) = self.input_stack.pop() {
            return b as i32;
        }
        match self.input.get(self.pos) {
            Some(&b) if b != 0 => {
                self.pos += 1;
                b as i32
            }
            _ => EOF_BYTE,
        }
    }

    fn unget1byte(&mut self, b: i32) {
        self.input_stack.push(b as u8);
    }

    fn getc0set1(&mut self, gn: usize) -> bool {
        let c3 = self.get1byte();
        let set = match c3 {
            0x42 => ASCII,
            0x4a => JISROMAN,
            0x4f => GRAPHIC,
            0x49 => KATAKANA,
            _ => {
                self.unget1byte(c3);
                return false;
            }
        };
        self.input_g[gn] = set;
        true
    }

    fn getc0set2(&mut self, gn: usize) -> bool {
        let c4 = self.get1byte();
        let set = match c4 {
            0x40 => JIS78,
            0x42 => JIS83,
            _ => {
                self.unget1byte(c4);
                return false;
            }
        };
        self.input_g[gn] = set;
        true
    }

    /// `getc0`: a C0 control (escape sequences switch the character sets).
    fn getc0(&mut self, c1: i32) -> Ch {
        let other = |c1: i32| Ch::new(OTHER, c1 as u8, 0);
        match c1 {
            0x1b => {
                let c2 = self.get1byte();
                match c2 {
                    0x28..=0x2b => {
                        if !self.getc0set1((c2 - 0x28) as usize) {
                            self.unget1byte(c2);
                            return other(c1);
                        }
                    }
                    0x24 => {
                        let c3 = self.get1byte();
                        match c3 {
                            0x40 => self.input_g[SETG0] = JIS78,
                            0x42 => self.input_g[SETG0] = JIS83,
                            0x28..=0x2b => {
                                if !self.getc0set2((c3 - 0x28) as usize) {
                                    self.unget1byte(c3);
                                    self.unget1byte(c2);
                                    return other(c1);
                                }
                            }
                            _ => {
                                self.unget1byte(c3);
                                self.unget1byte(c2);
                                return other(c1);
                            }
                        }
                    }
                    0x6e => self.input_gl = SETG2,
                    0x6f => self.input_gl = SETG3,
                    0x7e => self.input_gr = SETG1,
                    0x7d => self.input_gr = SETG2,
                    0x7c => self.input_gr = SETG3,
                    0x4e | 0x4f => return self.single_shift(if c2 == 0x4e { SETG2 } else { SETG3 }),
                    _ => {
                        self.unget1byte(c2);
                        return other(c1);
                    }
                }
            }
            0x0e => self.input_gl = SETG1,
            0x0f => self.input_gl = SETG0,
            EOF_BYTE => return Ch::new(OTHER, 0xff, 0),
            _ => return other(c1),
        }
        self.getkanji()
    }

    /// A single shift (`SS2`/`SS3`, ESC N/O or 0x8E/0x8F): the next character read in set `g`, the sets as before
    /// after it.
    fn single_shift(&mut self, g: usize) -> Ch {
        let (gl, gr) = (self.input_gl, self.input_gr);
        self.input_gl = g;
        self.input_gr = g;
        let c = self.getkanji();
        self.input_gl = gl;
        self.input_gr = gr;
        c
    }

    /// `getkanji`: the next character of the input.
    fn getkanji(&mut self) -> Ch {
        if let Some(c) = self.kanji_buf.take() {
            return c;
        }
        let c1 = self.get1byte();
        if !self.utf8converted {
            self.utf8converted = true;
            let len = match c1 {
                x if x < 128 => 1,
                x if x & 0xe0 == 0xc0 => 2,
                x if x & 0xf0 == 0xe0 => 3,
                x if x & 0xf8 == 0xf0 => 4,
                x if x & 0xfc == 0xf8 => 5,
                x if x & 0xfe == 0xfc => 6,
                _ => -1,
            };
            if len <= 1 {
                self.unget1byte(c1);
                return self.getkanji();
            }
            let mut utf8 = vec![c1 as u8];
            for _ in 1..len {
                utf8.push(self.get1byte() as u8);
            }
            let Some(ch) = std::str::from_utf8(&utf8).ok().and_then(|s| s.chars().next()) else {
                // An invalid sequence: iconv's EILSEQ, skipped.
                return self.getkanji();
            };
            match to_euc(ch) {
                Some(euc) => {
                    for &b in euc.iter().rev() {
                        self.unget1byte(b as i32);
                    }
                    return self.getkanji();
                }
                None => {
                    self.utf8converted = false;
                    return Ch { ty: UNICODE, c1: 0x80, c2: 0, u: ch };
                }
            }
        }
        self.utf8converted = false;
        if c1 < 0x20 {
            return self.getc0(c1);
        }
        if c1 < 0x7f {
            let ty = self.input_g[self.input_gl];
            return match ty {
                JIS78 => {
                    let mut c = Ch::new(JIS78, (c1 as u8) | 0x80, (self.get1byte() as u8) | 0x80);
                    exc78_83(&mut c);
                    c
                }
                JIS83 => Ch::new(JIS83, (c1 as u8) | 0x80, (self.get1byte() as u8) | 0x80),
                _ => Ch::new(ty, c1 as u8, 0),
            };
        }
        if c1 == 0x7f {
            return Ch::new(OTHER, 0x7f, 0);
        }
        if c1 < 0xa0 {
            // `getc1`: single shifts.
            return match c1 {
                0x8e | 0x8f => self.single_shift(if c1 == 0x8e { SETG2 } else { SETG3 }),
                _ => Ch::new(OTHER, c1 as u8, 0),
            };
        }
        if c1 < 0xff {
            let ty = self.input_g[self.input_gr];
            let mut c = match ty {
                JIS78 => {
                    let mut c = Ch::new(JIS78, c1 as u8, (self.get1byte() as u8) | 0x80);
                    exc78_83(&mut c);
                    // v31's kakasi falls through to JIS83 and reads another byte.
                    Ch::new(c.ty, c1 as u8, (self.get1byte() as u8) | 0x80)
                }
                JIS83 => Ch::new(JIS83, c1 as u8, (self.get1byte() as u8) | 0x80),
                _ => Ch::new(ty, (c1 as u8) & 0x7f, 0),
            };
            if c.c2 == 0xff {
                c.ty = OTHER;
            }
            return c;
        }
        Ch::new(OTHER, 0xff, 0)
    }

    fn ungetkanji(&mut self, c: Ch) {
        self.kanji_buf = Some(c);
    }

    fn put_separator(&mut self) {
        if !self.terminate_done && self.separator_out == 1 {
            self.separator_out = 2;
        }
    }

    /// `separator_proc`: a space before the character when a reading started.
    fn separator_proc(&mut self, c: Ch) {
        if matches!(c.ty, OTHER | ASCII | JISROMAN)
            && (matches!(c.c1, b' ' | b'\t' | b'\r') || (c.c1 == b' ' && c.c2 == 0))
        {
            self.separator_out = 0;
            return;
        }
        if self.separator_out != 2 {
            self.separator_out = 1;
            return;
        }
        self.putkanji(Ch::new(OTHER, b' ', 0));
        self.separator_out = 1;
    }

    fn putchar(&mut self, b: u8) {
        self.out.push(b);
    }

    /// `putkanji` with UTF-8 output.
    fn putkanji(&mut self, mut c: Ch) {
        self.separator_proc(c);
        match c.ty {
            OTHER => {
                if self.output_g[0] != ASCII && self.output_g[0] != JISROMAN {
                    self.out.extend_from_slice(b"\x1b(B");
                    self.output_g[0] = ASCII;
                }
                if self.output_gl != SETG0 {
                    self.putchar(0x0f);
                    self.output_gl = SETG0;
                }
                self.putchar(c.c1);
            }
            ASCII | JISROMAN => {
                if self.output_g[0] != c.ty {
                    self.out.extend_from_slice(if c.ty == ASCII { b"\x1b(B" } else { b"\x1b(J" });
                    self.output_g[0] = c.ty;
                }
                if self.output_gl != SETG0 {
                    self.putchar(0x0f);
                    self.output_gl = SETG0;
                }
                self.putchar(c.c1 & 0x7f);
            }
            KATAKANA => {
                if self.output_g[2] != KATAKANA {
                    self.out.extend_from_slice(b"\x1b*I");
                    self.output_g[2] = KATAKANA;
                }
                from_euc(0x8e, c.c1 | 0x80, &mut self.out);
            }
            JIS78 | JIS83 => {
                if c.ty == JIS78 {
                    exc78_83(&mut c);
                }
                if self.output_g[3] != JIS83 {
                    self.out.extend_from_slice(b"\x1b$+B");
                    self.output_g[3] = JIS83;
                }
                if self.output_gr != SETG3 {
                    self.out.extend_from_slice(b"\x1b|");
                    self.output_gr = SETG3;
                }
                from_euc(c.c1 | 0x80, c.c2 | 0x80, &mut self.out);
            }
            UNICODE => {
                let mut buf = [0u8; 4];
                self.out.extend_from_slice(c.u.encode_utf8(&mut buf).as_bytes());
            }
            _ => {}
        }
    }

    fn run_proc(&mut self, p: Proc, c: &[Ch]) -> i32 {
        let mut n = [Ch::END; KAKASIBUF];
        let r = match p {
            Proc::J2H => j2h(c, &mut n),
            Proc::K2H => k2h(c, &mut n),
        };
        self.n = n;
        r
    }

    /// `digest_out` (`-s` only: a kanji's reading starts a word).
    fn digest_out(&mut self) {
        if self.kanji_digest {
            self.put_separator();
        }
        let n = self.n;
        for ch in n.iter().take_while(|ch| ch.c1 != 0) {
            self.putkanji(*ch);
        }
    }

    /// `digest`: converts the characters at `c` (reading more of the same type while the dictionary asks), puts the
    /// result and leaves the characters it did not use in `c`. Returns how many are left.
    fn digest(
        &mut self,
        c: &mut [Ch; KAKASIBUF + 1],
        clen: usize,
        r: &mut [Ch; KAKASIBUF + 1],
        rlen: usize,
        ty: u8,
        p: Proc,
    ) -> usize {
        let mut ret = self.run_proc(p, &c[..]);
        if ret == 0 {
            ret = 1;
        }
        if ret < 0 && rlen < KAKASIBUF {
            let new = self.getkanji();
            if new.ty == ty {
                c[clen] = new;
                r[rlen] = new;
                c[clen + 1] = Ch::END;
                r[rlen + 1] = Ch::END;
                return self.digest(c, clen + 1, r, rlen + 1, ty, p);
            }
            self.ungetkanji(new);
            ret = -ret;
        }
        self.digest_out();
        let mut k = ret;
        let mut j = 0;
        let mut i = 0;
        loop {
            if r[i].ty == ty && k > 0 {
                k -= 1;
            } else {
                c[j] = r[i];
                if c[j].c1 == 0 {
                    break;
                }
                j += 1;
            }
            i += 1;
        }
        rlen.saturating_sub(ret as usize)
    }

    fn digest_shift(c: &mut [Ch; KAKASIBUF + 1], s: usize) {
        let mut i = 0;
        loop {
            c[i] = c[i + s];
            if c[i + s].c1 == 0 {
                break;
            }
            i += 1;
        }
    }

    /// `kakasi_do`.
    fn run(mut self) -> Vec<u8> {
        let mut c = [Ch::END; KAKASIBUF + 1];
        let mut pctype = OTHER;
        self.separator_out = 0;
        loop {
            c[0] = self.getkanji();
            if c[0].ty == OTHER && c[0].c1 == 0xff {
                break;
            }
            c[1] = Ch::END;
            let mut clen = 1;
            while clen > 0 {
                self.kanji_digest = false;
                match c[0].ty {
                    ASCII | JISROMAN | GRAPHIC | KATAKANA => {
                        if c[0].ty != pctype {
                            self.put_separator();
                            pctype = c[0].ty;
                        }
                        // No conversion of these with `-JH -KH`.
                        self.putkanji(c[0]);
                        Self::digest_shift(&mut c, 1);
                        clen -= 1;
                        self.terminate_done = false;
                    }
                    JIS83 => {
                        let (c1, c2) = (c[0].c1, c[0].c2);
                        let ptype = if c1 >= 0xb0
                            || (c1 == 0xa1 && (0xb8..=0xba).contains(&c2))
                            || (c1 == 0xa5 && (0xf5..=0xf6).contains(&c2))
                        {
                            self.kanji_digest = true;
                            7
                        } else if c1 == 0xa4 {
                            6
                        } else if c1 == 0xa1 && (0xb3..=0xb6).contains(&c2) {
                            if c2 == 0xb3 || c2 == 0xb4 { 5 } else { 6 }
                        } else if c1 == 0xa5 {
                            5
                        } else if c1 == 0xa1 && c2 == 0xbc {
                            if pctype == 6 { 6 } else { 5 }
                        } else {
                            4
                        };
                        if ptype != pctype {
                            self.put_separator();
                            pctype = ptype;
                        }
                        let p = match ptype {
                            7 => Some(Proc::J2H),
                            5 => Some(Proc::K2H),
                            _ => None,
                        };
                        match p {
                            None => {
                                self.putkanji(c[0]);
                                Self::digest_shift(&mut c, 1);
                                clen -= 1;
                            }
                            Some(p) => {
                                let mut r = c;
                                clen = self.digest(&mut c, clen, &mut r, clen, JIS83, p);
                            }
                        }
                        self.terminate_done = false;
                    }
                    _ => {
                        self.terminate_done = true;
                        self.putkanji(c[0]);
                        Self::digest_shift(&mut c, 1);
                        clen -= 1;
                    }
                }
            }
        }
        self.out
    }
}

/// v31 `JapaneseLocalizer::normalize`: the text through kakasi.
pub fn normalize(text: &str) -> String {
    let out = Kakasi::new(text.as_bytes()).run();
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn kanji_and_katakana_become_hiragana() {
        assert_eq!(normalize("ヴィーガン"), "う゛ぃーがん");
        assert_eq!(normalize("退屈"), "たいくつ");
        assert_eq!(normalize("犬"), "いぬ");
        assert_eq!(normalize("cafe"), "cafe");
    }
}
