//! JSON output byte-identical to v31's `nlohmann::json::dump()` (nlohmann 3.11.2, `include/json.hpp`).
//!
//! - Object keys come out sorted bytewise: v31 uses `nlohmann::json`, whose objects are `std::map`s.
//! - Floats use nlohmann's Grisu2 (`dtoa_impl`, json.hpp:16875) and its `%g`-like layout:
//!   `100.0`, `0.0001`, `1e-05`, `1e+16`. NaN and infinities print as `null`.
//! - Strings escape `"` `\` `\b` `\t` `\n` `\f` `\r` and other code points below 0x20 as `\u00xx`;
//!   everything else (U+2028 included) is written as UTF-8.
//! - Compact: no spaces after `:` or `,`.

pub mod cnum;
pub mod encode;
pub mod nl;

use serde_json::{Number, Value};

/// JSON text carried in a `Value` tree and written as it is: a string starting with a mark made per process from
/// random bytes (two Unicode noncharacters around them), which data from outside cannot hold by chance. For a big
/// part of a response made as text on every core (an exhaustive facet's 1.9M counts): only what writes the response
/// with `to_string` may get one.
pub fn raw(json: String) -> Value {
    let mut s = String::with_capacity(raw_mark().len() + json.len());
    s.push_str(raw_mark());
    s.push_str(&json);
    Value::String(s)
}

/// The JSON text of a `raw` value.
pub fn raw_text(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => s.strip_prefix(raw_mark()),
        _ => None,
    }
}

fn raw_mark() -> &'static str {
    static MARK: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    MARK.get_or_init(|| {
        use std::hash::{BuildHasher, Hasher};
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        h.write_u32(std::process::id());
        let a = h.finish();
        let b = std::collections::hash_map::RandomState::new().hash_one(a);
        format!("\u{FDD0}{a:016x}{b:016x}\u{FDD1}")
    })
}

pub fn to_string(v: &Value) -> String {
    let mut out = String::with_capacity(128);
    write(&mut out, v);
    out
}

/// nlohmann `dump(indent)`: one member or element per line, `": "` after keys; empty containers stay `{}`/`[]`.
pub fn to_string_pretty(v: &Value, indent: usize) -> String {
    let mut out = String::with_capacity(256);
    write_pretty(&mut out, v, indent, 0);
    out
}

fn write_pretty(out: &mut String, v: &Value, indent: usize, depth: usize) {
    let pad = |out: &mut String, d: usize| out.extend(std::iter::repeat_n(' ', d * indent));
    match v {
        Value::Array(a) if !a.is_empty() => {
            out.push_str("[\n");
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                pad(out, depth + 1);
                write_pretty(out, x, indent, depth + 1);
            }
            out.push('\n');
            pad(out, depth);
            out.push(']');
        }
        Value::Object(m) if !m.is_empty() => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort_unstable();
            out.push_str("{\n");
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                pad(out, depth + 1);
                write_str(out, k);
                out.push_str(": ");
                write_pretty(out, &m[k], indent, depth + 1);
            }
            out.push('\n');
            pad(out, depth);
            out.push('}');
        }
        _ => write(out, v),
    }
}

pub fn write(out: &mut String, v: &Value) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => write_number(out, n),
        Value::String(s) => match s.strip_prefix(raw_mark()) {
            Some(json) => out.push_str(json),
            None => write_str(out, s),
        },
        Value::Array(a) if a.len() >= PAR_ARRAY => {
            // A big array (an exhaustive facet's 1.9M counts, 139 MB) is written in slices on every core, then
            // joined in order: the same bytes.
            use rayon::prelude::*;
            let parts: Vec<String> = a
                .par_chunks(PAR_SLICE)
                .map(|slice| {
                    let mut s = String::with_capacity(slice.len() * 32);
                    write_elements(&mut s, slice);
                    s
                })
                .collect();
            out.reserve(parts.iter().map(String::len).sum::<usize>() + parts.len() + 2);
            out.push('[');
            for (i, p) in parts.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(p);
            }
            out.push(']');
        }
        Value::Array(a) => {
            out.push('[');
            write_elements(out, a);
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            // Keys already in order (most objects the server builds, and every map read back in order) are written
            // as they are: sorting and looking each key up again cost more than writing a facet count of millions.
            if m.keys().is_sorted() {
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_str(out, k);
                    out.push(':');
                    write(out, v);
                }
            } else {
                let mut entries: Vec<(&String, &Value)> = m.iter().collect();
                entries.sort_unstable_by(|a, b| a.0.cmp(b.0));
                for (i, (k, v)) in entries.into_iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_str(out, k);
                    out.push(':');
                    write(out, v);
                }
            }
            out.push('}');
        }
    }
}

/// Arrays of at least this many elements are written on every core, `PAR_SLICE` elements a task.
const PAR_ARRAY: usize = 32_768;
const PAR_SLICE: usize = 8_192;

fn write_elements(out: &mut String, a: &[Value]) {
    for (i, x) in a.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write(out, x);
    }
}

pub fn write_number(out: &mut String, n: &Number) {
    if let Some(i) = n.as_i64() {
        write_int(out, i as i128);
    } else if let Some(u) = n.as_u64() {
        write_int(out, u as i128);
    } else {
        write_f64(out, n.as_f64().unwrap_or(f64::NAN));
    }
}

/// An integer's decimal digits, written without a `String` of its own (`to_string` allocated one a number).
fn write_int(out: &mut String, v: i128) {
    let mut buf = [0u8; 40];
    let mut at = buf.len();
    let mut n = v.unsigned_abs();
    loop {
        at -= 1;
        buf[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if v < 0 {
        at -= 1;
        buf[at] = b'-';
    }
    out.extend(buf[at..].iter().map(|&b| b as char));
}

pub fn write_str(out: &mut String, s: &str) {
    out.reserve(s.len() + 2);
    out.push('"');
    let bytes = s.as_bytes();
    let (mut start, mut i) = (0, 0);
    while i < bytes.len() {
        // Eight bytes at a time while none of them needs escaping (most of a text: an export writes gigabytes).
        if let Some(chunk) = bytes.get(i..i + 8)
            && !needs_escape(u64::from_le_bytes(chunk.try_into().expect("8 bytes")))
        {
            i += 8;
            continue;
        }
        let b = bytes[i];
        let esc: Option<&str> = match b {
            0x08 => Some("\\b"),
            0x09 => Some("\\t"),
            0x0A => Some("\\n"),
            0x0C => Some("\\f"),
            0x0D => Some("\\r"),
            b'"' => Some("\\\""),
            b'\\' => Some("\\\\"),
            0x00..=0x1F => None,
            _ => {
                i += 1;
                continue;
            }
        };
        out.push_str(&s[start..i]);
        match esc {
            Some(e) => out.push_str(e),
            None => {
                out.push_str("\\u00");
                const HEX: &[u8; 16] = b"0123456789abcdef";
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0xF) as usize] as char);
            }
        }
        i += 1;
        start = i;
    }
    out.push_str(&s[start..]);
    out.push('"');
}

/// Whether one of the eight bytes of `v` is below 0x20, a quote or a backslash (bytes of 0x80 and up never are).
fn needs_escape(v: u64) -> bool {
    const ONES: u64 = 0x0101_0101_0101_0101;
    const HIGH: u64 = 0x8080_8080_8080_8080;
    let has_zero = |x: u64| x.wrapping_sub(ONES) & !x & HIGH != 0;
    (v.wrapping_sub(ONES * 0x20) & !v & HIGH != 0)
        || has_zero(v ^ (ONES * b'"' as u64))
        || has_zero(v ^ (ONES * b'\\' as u64))
}

/// nlohmann `to_chars` for double: Grisu2 digits, then `format_buffer(.., -4, 15)`.
pub fn write_f64(out: &mut String, value: f64) {
    if !value.is_finite() {
        out.push_str("null");
        return;
    }
    let mut v = value;
    if v.is_sign_negative() {
        v = -v;
        out.push('-');
    }
    if v == 0.0 {
        out.push_str("0.0");
        return;
    }
    let mut buf = [0u8; 32];
    let (len, dec_exp) = dtoa::grisu2(&mut buf, v);
    let s = dtoa::format_buffer(&mut buf, len, dec_exp, -4, 15);
    out.push_str(std::str::from_utf8(&buf[..s]).expect("ascii digits"));
}

pub fn f64_to_string(v: f64) -> String {
    let mut s = String::new();
    write_f64(&mut s, v);
    s
}

mod dtoa {
    //! Line-for-line port of nlohmann's `dtoa_impl` (json.hpp:16875–17881).

    #[derive(Clone, Copy)]
    struct DiyFp {
        f: u64,
        e: i32,
    }

    impl DiyFp {
        fn sub(x: DiyFp, y: DiyFp) -> DiyFp {
            debug_assert!(x.e == y.e && x.f >= y.f);
            DiyFp { f: x.f - y.f, e: x.e }
        }

        fn mul(x: DiyFp, y: DiyFp) -> DiyFp {
            let u_lo = x.f & 0xFFFF_FFFF;
            let u_hi = x.f >> 32;
            let v_lo = y.f & 0xFFFF_FFFF;
            let v_hi = y.f >> 32;
            let p0 = u_lo * v_lo;
            let p1 = u_lo * v_hi;
            let p2 = u_hi * v_lo;
            let p3 = u_hi * v_hi;
            let p0_hi = p0 >> 32;
            let p1_lo = p1 & 0xFFFF_FFFF;
            let p1_hi = p1 >> 32;
            let p2_lo = p2 & 0xFFFF_FFFF;
            let p2_hi = p2 >> 32;
            let mut q = p0_hi + p1_lo + p2_lo;
            q += 1u64 << (64 - 32 - 1);
            let h = p3 + p2_hi + p1_hi + (q >> 32);
            DiyFp { f: h, e: x.e + y.e + 64 }
        }

        fn normalize(mut x: DiyFp) -> DiyFp {
            while (x.f >> 63) == 0 {
                x.f <<= 1;
                x.e -= 1;
            }
            x
        }

        fn normalize_to(x: DiyFp, target_exponent: i32) -> DiyFp {
            let delta = x.e - target_exponent;
            DiyFp { f: x.f << delta, e: target_exponent }
        }
    }

    struct Boundaries {
        w: DiyFp,
        minus: DiyFp,
        plus: DiyFp,
    }

    fn compute_boundaries(value: f64) -> Boundaries {
        const K_PRECISION: i32 = 53;
        const K_BIAS: i32 = 1024 - 1 + (K_PRECISION - 1);
        const K_MIN_EXP: i32 = 1 - K_BIAS;
        const K_HIDDEN_BIT: u64 = 1u64 << (K_PRECISION - 1);
        let bits = value.to_bits();
        let e = bits >> (K_PRECISION - 1);
        let f = bits & (K_HIDDEN_BIT - 1);
        let is_denormal = e == 0;
        let v =
            if is_denormal { DiyFp { f, e: K_MIN_EXP } } else { DiyFp { f: f + K_HIDDEN_BIT, e: e as i32 - K_BIAS } };
        let lower_boundary_is_closer = f == 0 && e > 1;
        let m_plus = DiyFp { f: 2 * v.f + 1, e: v.e - 1 };
        let m_minus = if lower_boundary_is_closer {
            DiyFp { f: 4 * v.f - 1, e: v.e - 2 }
        } else {
            DiyFp { f: 2 * v.f - 1, e: v.e - 1 }
        };
        let w_plus = DiyFp::normalize(m_plus);
        let w_minus = DiyFp::normalize_to(m_minus, w_plus.e);
        Boundaries { w: DiyFp::normalize(v), minus: w_minus, plus: w_plus }
    }

    const K_ALPHA: i32 = -60;

    struct CachedPower {
        f: u64,
        e: i32,
        k: i32,
    }

    const CACHED_POWERS: [(u64, i32, i32); 79] = [
        (0xAB70FE17C79AC6CA, -1060, -300),
        (0xFF77B1FCBEBCDC4F, -1034, -292),
        (0xBE5691EF416BD60C, -1007, -284),
        (0x8DD01FAD907FFC3C, -980, -276),
        (0xD3515C2831559A83, -954, -268),
        (0x9D71AC8FADA6C9B5, -927, -260),
        (0xEA9C227723EE8BCB, -901, -252),
        (0xAECC49914078536D, -874, -244),
        (0x823C12795DB6CE57, -847, -236),
        (0xC21094364DFB5637, -821, -228),
        (0x9096EA6F3848984F, -794, -220),
        (0xD77485CB25823AC7, -768, -212),
        (0xA086CFCD97BF97F4, -741, -204),
        (0xEF340A98172AACE5, -715, -196),
        (0xB23867FB2A35B28E, -688, -188),
        (0x84C8D4DFD2C63F3B, -661, -180),
        (0xC5DD44271AD3CDBA, -635, -172),
        (0x936B9FCEBB25C996, -608, -164),
        (0xDBAC6C247D62A584, -582, -156),
        (0xA3AB66580D5FDAF6, -555, -148),
        (0xF3E2F893DEC3F126, -529, -140),
        (0xB5B5ADA8AAFF80B8, -502, -132),
        (0x87625F056C7C4A8B, -475, -124),
        (0xC9BCFF6034C13053, -449, -116),
        (0x964E858C91BA2655, -422, -108),
        (0xDFF9772470297EBD, -396, -100),
        (0xA6DFBD9FB8E5B88F, -369, -92),
        (0xF8A95FCF88747D94, -343, -84),
        (0xB94470938FA89BCF, -316, -76),
        (0x8A08F0F8BF0F156B, -289, -68),
        (0xCDB02555653131B6, -263, -60),
        (0x993FE2C6D07B7FAC, -236, -52),
        (0xE45C10C42A2B3B06, -210, -44),
        (0xAA242499697392D3, -183, -36),
        (0xFD87B5F28300CA0E, -157, -28),
        (0xBCE5086492111AEB, -130, -20),
        (0x8CBCCC096F5088CC, -103, -12),
        (0xD1B71758E219652C, -77, -4),
        (0x9C40000000000000, -50, 4),
        (0xE8D4A51000000000, -24, 12),
        (0xAD78EBC5AC620000, 3, 20),
        (0x813F3978F8940984, 30, 28),
        (0xC097CE7BC90715B3, 56, 36),
        (0x8F7E32CE7BEA5C70, 83, 44),
        (0xD5D238A4ABE98068, 109, 52),
        (0x9F4F2726179A2245, 136, 60),
        (0xED63A231D4C4FB27, 162, 68),
        (0xB0DE65388CC8ADA8, 189, 76),
        (0x83C7088E1AAB65DB, 216, 84),
        (0xC45D1DF942711D9A, 242, 92),
        (0x924D692CA61BE758, 269, 100),
        (0xDA01EE641A708DEA, 295, 108),
        (0xA26DA3999AEF774A, 322, 116),
        (0xF209787BB47D6B85, 348, 124),
        (0xB454E4A179DD1877, 375, 132),
        (0x865B86925B9BC5C2, 402, 140),
        (0xC83553C5C8965D3D, 428, 148),
        (0x952AB45CFA97A0B3, 455, 156),
        (0xDE469FBD99A05FE3, 481, 164),
        (0xA59BC234DB398C25, 508, 172),
        (0xF6C69A72A3989F5C, 534, 180),
        (0xB7DCBF5354E9BECE, 561, 188),
        (0x88FCF317F22241E2, 588, 196),
        (0xCC20CE9BD35C78A5, 614, 204),
        (0x98165AF37B2153DF, 641, 212),
        (0xE2A0B5DC971F303A, 667, 220),
        (0xA8D9D1535CE3B396, 694, 228),
        (0xFB9B7CD9A4A7443C, 720, 236),
        (0xBB764C4CA7A44410, 747, 244),
        (0x8BAB8EEFB6409C1A, 774, 252),
        (0xD01FEF10A657842C, 800, 260),
        (0x9B10A4E5E9913129, 827, 268),
        (0xE7109BFBA19C0C9D, 853, 276),
        (0xAC2820D9623BF429, 880, 284),
        (0x80444B5E7AA7CF85, 907, 292),
        (0xBF21E44003ACDD2D, 933, 300),
        (0x8E679C2F5E44FF8F, 960, 308),
        (0xD433179D9C8CB841, 986, 316),
        (0x9E19DB92B4E31BA9, 1013, 324),
    ];

    fn get_cached_power_for_binary_exponent(e: i32) -> CachedPower {
        const MIN_DEC_EXP: i32 = -300;
        const DEC_STEP: i32 = 8;
        let f = K_ALPHA - e - 1;
        let k = (f * 78913) / (1 << 18) + i32::from(f > 0);
        let index = (-MIN_DEC_EXP + k + (DEC_STEP - 1)) / DEC_STEP;
        let (cf, ce, ck) = CACHED_POWERS[index as usize];
        CachedPower { f: cf, e: ce, k: ck }
    }

    fn find_largest_pow10(n: u32) -> (i32, u32) {
        const P: [(u32, i32); 9] = [
            (1_000_000_000, 10),
            (100_000_000, 9),
            (10_000_000, 8),
            (1_000_000, 7),
            (100_000, 6),
            (10_000, 5),
            (1_000, 4),
            (100, 3),
            (10, 2),
        ];
        for (pow10, k) in P {
            if n >= pow10 {
                return (k, pow10);
            }
        }
        (1, 1)
    }

    fn grisu2_round(buf: &mut [u8], len: usize, dist: u64, delta: u64, mut rest: u64, ten_k: u64) {
        while rest < dist && delta - rest >= ten_k && (rest + ten_k < dist || dist - rest > rest + ten_k - dist) {
            buf[len - 1] -= 1;
            rest += ten_k;
        }
    }

    fn grisu2_digit_gen(
        buffer: &mut [u8],
        length: &mut usize,
        decimal_exponent: &mut i32,
        m_minus: DiyFp,
        w: DiyFp,
        m_plus: DiyFp,
    ) {
        let mut delta = DiyFp::sub(m_plus, m_minus).f;
        let mut dist = DiyFp::sub(m_plus, w).f;
        let one = DiyFp { f: 1u64 << (-m_plus.e), e: m_plus.e };
        let mut p1 = (m_plus.f >> (-one.e)) as u32;
        let mut p2 = m_plus.f & (one.f - 1);
        let (k, mut pow10) = find_largest_pow10(p1);
        let mut n = k;
        while n > 0 {
            let d = p1 / pow10;
            let r = p1 % pow10;
            buffer[*length] = b'0' + d as u8;
            *length += 1;
            p1 = r;
            n -= 1;
            let rest = (u64::from(p1) << (-one.e)) + p2;
            if rest <= delta {
                *decimal_exponent += n;
                let ten_n = u64::from(pow10) << (-one.e);
                grisu2_round(buffer, *length, dist, delta, rest, ten_n);
                return;
            }
            pow10 /= 10;
        }
        let mut m = 0;
        loop {
            p2 *= 10;
            let d = p2 >> (-one.e);
            let r = p2 & (one.f - 1);
            buffer[*length] = b'0' + d as u8;
            *length += 1;
            p2 = r;
            m += 1;
            delta *= 10;
            dist *= 10;
            if p2 <= delta {
                break;
            }
        }
        *decimal_exponent -= m;
        let ten_m = one.f;
        grisu2_round(buffer, *length, dist, delta, p2, ten_m);
    }

    /// Returns (number of digits, decimal exponent): value = digits * 10^exponent.
    pub(super) fn grisu2(buf: &mut [u8], value: f64) -> (usize, i32) {
        let b = compute_boundaries(value);
        let cached = get_cached_power_for_binary_exponent(b.plus.e);
        let c_minus_k = DiyFp { f: cached.f, e: cached.e };
        let w = DiyFp::mul(b.w, c_minus_k);
        let w_minus = DiyFp::mul(b.minus, c_minus_k);
        let w_plus = DiyFp::mul(b.plus, c_minus_k);
        let m_minus = DiyFp { f: w_minus.f + 1, e: w_minus.e };
        let m_plus = DiyFp { f: w_plus.f - 1, e: w_plus.e };
        let mut decimal_exponent = -cached.k;
        let mut len = 0usize;
        grisu2_digit_gen(buf, &mut len, &mut decimal_exponent, m_minus, w, m_plus);
        (len, decimal_exponent)
    }

    fn append_exponent(buf: &mut [u8], mut pos: usize, mut e: i32) -> usize {
        if e < 0 {
            e = -e;
            buf[pos] = b'-';
        } else {
            buf[pos] = b'+';
        }
        pos += 1;
        let mut k = e as u32;
        if k < 10 {
            buf[pos] = b'0';
            buf[pos + 1] = b'0' + k as u8;
            pos += 2;
        } else if k < 100 {
            buf[pos] = b'0' + (k / 10) as u8;
            k %= 10;
            buf[pos + 1] = b'0' + k as u8;
            pos += 2;
        } else {
            buf[pos] = b'0' + (k / 100) as u8;
            k %= 100;
            buf[pos + 1] = b'0' + (k / 10) as u8;
            k %= 10;
            buf[pos + 2] = b'0' + k as u8;
            pos += 3;
        }
        pos
    }

    /// Lays the digits out like printf("%g"); returns the length written to `buf`.
    pub(super) fn format_buffer(
        buf: &mut [u8],
        len: usize,
        decimal_exponent: i32,
        min_exp: i32,
        max_exp: i32,
    ) -> usize {
        let k = len as i32;
        let n = k + decimal_exponent;
        if k <= n && n <= max_exp {
            for b in &mut buf[k as usize..n as usize] {
                *b = b'0';
            }
            buf[n as usize] = b'.';
            buf[n as usize + 1] = b'0';
            return n as usize + 2;
        }
        if 0 < n && n <= max_exp {
            buf.copy_within(n as usize..k as usize, n as usize + 1);
            buf[n as usize] = b'.';
            return k as usize + 1;
        }
        if min_exp < n && n <= 0 {
            let shift = 2 + (-n) as usize;
            buf.copy_within(0..k as usize, shift);
            buf[0] = b'0';
            buf[1] = b'.';
            for b in &mut buf[2..shift] {
                *b = b'0';
            }
            return shift + k as usize;
        }
        let mut pos;
        if k == 1 {
            pos = 1;
        } else {
            buf.copy_within(1..k as usize, 2);
            buf[1] = b'.';
            pos = 1 + k as usize;
        }
        buf[pos] = b'e';
        pos += 1;
        append_exponent(buf, pos, n - 1)
    }
}

#[cfg(test)]
mod tests {

    /// Objects come out with their keys sorted bytewise whether they were built in order or not (the in-order
    /// ones written as they are), nested ones too: the same bytes as sorting every object's keys.
    #[test]
    fn objects_in_or_out_of_order_write_the_same() {
        fn reference(out: &mut String, v: &Value) {
            match v {
                Value::Object(m) => {
                    let mut keys: Vec<&String> = m.keys().collect();
                    keys.sort_unstable();
                    out.push('{');
                    for (i, k) in keys.into_iter().enumerate() {
                        if i > 0 {
                            out.push(',');
                        }
                        write_str(out, k);
                        out.push(':');
                        reference(out, &m[k]);
                    }
                    out.push('}');
                }
                Value::Array(a) => {
                    out.push('[');
                    for (i, x) in a.iter().enumerate() {
                        if i > 0 {
                            out.push(',');
                        }
                        reference(out, x);
                    }
                    out.push(']');
                }
                other => write(out, other),
            }
        }
        let keys = ["b", "a", "count", "highlighted", "value", "Z", "é", "a\u{1}", "", "parent", "aa", "ab"];
        let mut s = 0xC0FFEEu64;
        let mut rnd = move |n: u64| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s % n
        };
        for _ in 0..300 {
            let mut outer = serde_json::Map::new();
            for _ in 0..rnd(7) {
                let mut inner = serde_json::Map::new();
                for _ in 0..rnd(5) {
                    inner.insert(keys[rnd(keys.len() as u64) as usize].to_string(), Value::from(rnd(100)));
                }
                let k = keys[rnd(keys.len() as u64) as usize].to_string();
                outer.insert(k, Value::Array(vec![Value::Object(inner.clone()), Value::Object(inner)]));
            }
            let v = Value::Object(outer);
            let mut want = String::new();
            reference(&mut want, &v);
            assert_eq!(to_string(&v), want);
        }
    }
    use super::*;

    #[test]
    fn pretty_like_nlohmann_dump_2() {
        let v: Value = serde_json::from_str(r#"{"b":{"x":1.5,"a":[]},"a":[1,{}],"c":0}"#).expect("json");
        assert_eq!(
            to_string_pretty(&v, 2),
            "{\n  \"a\": [\n    1,\n    {}\n  ],\n  \"b\": {\n    \"a\": [],\n    \"x\": 1.5\n  },\n  \"c\": 0\n}"
        );
    }
    use serde_json::json;

    #[test]
    fn floats_like_nlohmann() {
        let cases: &[(f64, &str)] = &[
            (0.1, "0.1"),
            (100.0, "100.0"),
            (1.0, "1.0"),
            (-0.0, "-0.0"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1e14, "100000000000000.0"),
            (1e15, "1e+15"),
            (123456789012345.0, "123456789012345.0"),
            (1.5e300, "1.5e+300"),
            (5e-324, "5e-324"),
            (0.07879889756441116, "0.07879889756441116"),
            (-0.014820151031017303, "-0.014820151031017303"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
            (f64::NAN, "null"),
        ];
        for (v, want) in cases {
            assert_eq!(f64_to_string(*v), *want, "{v:e}");
        }
    }

    /// A big array written on every core gives the bytes of one written element by element (around the slice
    /// size, nested, of objects, numbers and strings), and integers come out as `to_string` writes them.
    #[test]
    fn big_arrays_and_integers_write_as_one_at_a_time() {
        fn reference(v: &Value) -> String {
            match v {
                Value::Array(a) => format!("[{}]", a.iter().map(reference).collect::<Vec<_>>().join(",")),
                Value::Number(n) if n.is_i64() || n.is_u64() => n.to_string(),
                _ => to_string(v),
            }
        }
        for n in [0, 1, PAR_ARRAY - 1, PAR_ARRAY, PAR_ARRAY + 1, PAR_SLICE * 5 + 3, PAR_ARRAY * 3] {
            let a: Vec<Value> = (0..n)
                .map(|i| match i % 4 {
                    0 => json!({"count": i, "value": format!("v\"{i}")}),
                    1 => json!(-(i as i64) * 7919),
                    2 => json!([i, "x"]),
                    _ => json!(u64::MAX - i as u64),
                })
                .collect();
            let v = json!({"counts": a});
            let want = format!("{{\"counts\":{}}}", reference(&v["counts"]));
            assert_eq!(to_string(&v), want, "{n}");
        }
        for i in [0i64, 7, -7, 10, -10, 99, i64::MIN, i64::MAX] {
            assert_eq!(to_string(&json!(i)), i.to_string());
        }
        assert_eq!(to_string(&json!(u64::MAX)), u64::MAX.to_string());
    }

    /// Strings escape as one byte at a time escaped them: every byte below 0x80 at every place of an eight-byte
    /// step, with multi-byte characters around, and random mixes.
    #[test]
    fn strings_escape_as_byte_by_byte() {
        fn reference(s: &str) -> String {
            use std::fmt::Write as _;
            let mut out = String::from("\"");
            for c in s.chars() {
                match c {
                    '\u{8}' => out.push_str("\\b"),
                    '\t' => out.push_str("\\t"),
                    '\n' => out.push_str("\\n"),
                    '\u{c}' => out.push_str("\\f"),
                    '\r' => out.push_str("\\r"),
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    c if (c as u32) < 0x20 => {
                        let _ = write!(out, "\\u{:04x}", c as u32);
                    }
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        for b in 0u8..0x80 {
            for at in 0..20 {
                let s = format!("{}{}{}é{}", "a".repeat(at), b as char, "b".repeat(9), "ü".repeat(at % 3));
                let mut out = String::new();
                write_str(&mut out, &s);
                assert_eq!(out, reference(&s), "byte {b:#x} at {at}");
            }
        }
        let alphabet: Vec<char> = "ab\"\\\n\t\u{1}\u{1f} é€😀xyz".chars().collect();
        let mut x = 0x5EED_u64;
        for _ in 0..2000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let s: String =
                (0..(x % 40)).map(|i| alphabet[((x >> (i % 50)) as usize + i as usize) % alphabet.len()]).collect();
            let mut out = String::new();
            write_str(&mut out, &s);
            assert_eq!(out, reference(&s), "{s:?}");
        }
    }

    /// A `raw` value is written as its text, inside arrays and objects and pretty output too; strings that only
    /// look like it (the mark's characters without its random part) are escaped as strings.
    #[test]
    fn raw_text_goes_out_as_it_is() {
        let v = json!({"b": raw(r#"[{"count":1,"value":"x"}]"#.to_string()), "a": "\u{FDD0}x\u{FDD1}[1]"});
        assert_eq!(to_string(&v), "{\"a\":\"\u{FDD0}x\u{FDD1}[1]\",\"b\":[{\"count\":1,\"value\":\"x\"}]}");
        assert_eq!(raw_text(&v["b"]), Some(r#"[{"count":1,"value":"x"}]"#));
        assert_eq!(raw_text(&v["a"]), None);
        assert!(to_string_pretty(&v, 2).contains("\"b\": [{\"count\":1,\"value\":\"x\"}]"));
    }

    #[test]
    fn sorted_keys_and_escapes() {
        let v = json!({"b": 1, "a": [true, null, "x\"\\\n\u{1}\u{2028}é"], "A": {"z": 1.5, "y": -2}});
        let want = r#"{"A":{"y":-2,"z":1.5},"a":[true,null,"x\"\\\n\u0001LSé"],"b":1}"#.replace("LS", "\u{2028}");
        assert_eq!(to_string(&v), want);
    }
}
