//! v31 `StringUtils::hash_wy` (include/string_utils.h:316): wyhash version 5 (include/wyhash_v5.h) with the
//! default secret and seed 0, `u64::MAX` kept free as a delimiter.

const WYP: [u64; 6] = [
    0xa076_1d64_78bd_642f,
    0xe703_7ed1_a0b4_28db,
    0x8ebc_6af0_9c88_c6e3,
    0x5899_65cc_7537_4cc3,
    0x1d8e_4e27_c47d_124f,
    0x72b2_2b96_e169_b471,
];

fn wymum(a: u64, b: u64) -> u64 {
    let r = u128::from(a) * u128::from(b);
    ((r >> 64) as u64) ^ (r as u64)
}

fn wymix(a: u64, b: u64) -> u64 {
    a ^ b ^ wymum(a, b)
}

fn r8(p: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(p[at..at + 8].try_into().expect("8 bytes"))
}

fn r4(p: &[u8], at: usize) -> u64 {
    u64::from(u32::from_le_bytes(p[at..at + 4].try_into().expect("4 bytes")))
}

fn r3(p: &[u8], k: usize) -> u64 {
    (u64::from(p[0]) << 16) | (u64::from(p[k >> 1]) << 8) | u64::from(p[k - 1])
}

/// `_wyhash`.
fn wyhash_inner(key: &[u8], seed: u64, s: &[u64; 6]) -> u64 {
    let mut p = key;
    let mut seed = seed ^ s[4];
    if p.len() > 64 {
        let (mut see1, mut see2, mut see3) = (seed, seed, seed);
        while p.len() > 64 {
            seed = wymix(r8(p, 0) ^ s[0], r8(p, 8) ^ seed);
            see1 = wymix(r8(p, 16) ^ s[1], r8(p, 24) ^ see1);
            see2 = wymix(r8(p, 32) ^ s[2], r8(p, 40) ^ see2);
            see3 = wymix(r8(p, 48) ^ s[3], r8(p, 56) ^ see3);
            p = &p[64..];
        }
        seed ^= see1 ^ see2 ^ see3;
    }
    let i = p.len();
    if i >= 8 {
        if i <= 16 {
            wymix(r8(p, 0) ^ s[0], r8(p, i - 8) ^ seed)
        } else if i <= 32 {
            wymix(r8(p, 0) ^ s[0], r8(p, 8) ^ seed) ^ wymix(r8(p, i - 16) ^ s[1], r8(p, i - 8) ^ seed)
        } else {
            wymix(r8(p, 0) ^ s[0], r8(p, 8) ^ seed)
                ^ wymix(r8(p, 16) ^ s[1], r8(p, 24) ^ seed)
                ^ wymix(r8(p, i - 32) ^ s[2], r8(p, i - 24) ^ seed)
                ^ wymix(r8(p, i - 16) ^ s[3], r8(p, i - 8) ^ seed)
        }
    } else if i >= 4 {
        wymix(r4(p, 0) ^ s[0], r4(p, i - 4) ^ seed)
    } else {
        wymix((if i > 0 { r3(p, i) } else { 0 }) ^ s[0], seed)
    }
}

/// `wyhash(key, len, seed, _wyp)`.
pub fn wyhash(key: &[u8], seed: u64) -> u64 {
    wymum(wyhash_inner(key, seed, &WYP) ^ key.len() as u64, WYP[5])
}

/// `StringUtils::hash_wy`.
pub fn hash_wy(key: &[u8]) -> u64 {
    let h = wyhash(key, 0);
    if h == u64::MAX { u64::MAX - 1 } else { h }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Printed by a program built with g++ 10 against v31's include/wyhash_v5.h.
    #[test]
    fn matches_v31_wyhash() {
        let cases: [(&str, u64); 10] = [
            ("", 10425577839352312049),
            ("0", 13121853659701029269),
            ("7", 13688767252297509898),
            ("abc", 4560015861013394289),
            ("abcd", 10675032370200871125),
            ("abcdefgh", 4453508020204157416),
            ("hello world!!", 15935097962349852828),
            ("0123456789abcdef0123", 7863929306824187643),
            ("a string that is longer than thirty-two bytes ok", 11245421994825330192),
            (
                "x string that is longer than sixty-four bytes so the loop runs once and then more text here",
                15107047271291165984,
            ),
        ];
        for (k, want) in cases {
            assert_eq!(wyhash(k.as_bytes(), 0), want, "{k}");
        }
    }
}
