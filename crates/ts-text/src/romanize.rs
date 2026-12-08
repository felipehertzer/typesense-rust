//! The words of the Cyrillic and Greek locales in ASCII letters, a code of its own for each letter (typesense#3216:
//! v31's `Any-Latin;Latin-ASCII` gives ш, щ and с all `s`, so "сарики" found "шарики" with typos off).
//!
//! The codes stay ASCII because typo distance counts bytes: a Cyrillic or Greek letter is two in UTF-8, so in its
//! own script a one-letter typo would cost two. No code is the start of another, so a prefix of the letters is a
//! prefix of the codes and nothing else ("кас" does not find "каша").

use crate::icu::Icu;

/// Russian, Ukrainian, Belarusian and Bulgarian letters: GOST 7.79-2000 System B, with its marks (the h of zh, ch
/// and sh, the backtick) written as an `h` before the letter, and ь, ъ as `q`, `hq`.
fn cyrillic(c: char) -> Option<&'static str> {
    Some(match c {
        'а' => "a",
        'б' => "b",
        'в' => "v",
        'г' => "g",
        'ґ' => "hg",
        'д' => "d",
        'е' => "e",
        'ё' => "yo",
        'є' => "ye",
        'ж' => "hz",
        'з' => "z",
        'и' => "i",
        'і' => "hi",
        'ї' => "yi",
        'й' => "j",
        'к' => "k",
        'л' => "l",
        'м' => "m",
        'н' => "n",
        'о' => "o",
        'п' => "p",
        'р' => "r",
        'с' => "s",
        'т' => "t",
        'у' => "u",
        'ў' => "hu",
        'ф' => "f",
        'х' => "x",
        'ц' => "c",
        'ч' => "hc",
        'ш' => "hs",
        'щ' => "hhs",
        'ъ' => "hq",
        'ы' => "hy",
        'ь' => "q",
        'э' => "he",
        'ю' => "yu",
        'я' => "ya",
        _ => return None,
    })
}

/// Serbian, as Elasticsearch's `serbian_normalization`: Latin without diacritics, the way Serbian Latin is typed,
/// so шума, šuma and suma are one word, and ђ, љ, њ, џ are dj, lj, nj, dz.
fn serbian(c: char) -> Option<&'static str> {
    Some(match c {
        'ђ' => "dj",
        'ж' => "z",
        'ј' => "j",
        'љ' => "lj",
        'њ' => "nj",
        'ћ' | 'ч' => "c",
        'х' => "h",
        'џ' => "dz",
        'ш' => "s",
        _ => return cyrillic(c),
    })
}

/// Greek: Beta Code, one letter each (θ `q`, ξ `c`, υ `u`, χ `x`, ψ `y`, ω `w`).
fn greek(c: char) -> Option<&'static str> {
    Some(match c {
        'α' => "a",
        'β' => "b",
        'γ' => "g",
        'δ' => "d",
        'ε' => "e",
        'ζ' => "z",
        'η' => "h",
        'θ' => "q",
        'ι' => "i",
        'κ' => "k",
        'λ' => "l",
        'μ' => "m",
        'ν' => "n",
        'ξ' => "c",
        'ο' => "o",
        'π' => "p",
        'ρ' => "r",
        'σ' => "s",
        'τ' => "t",
        'υ' => "u",
        'φ' => "f",
        'χ' => "x",
        'ψ' => "y",
        'ω' => "w",
        _ => return None,
    })
}

fn is_cyrillic(c: char) -> bool {
    matches!(c, '\u{0400}'..='\u{052F}' | '\u{1C80}'..='\u{1C8F}' | '\u{2DE0}'..='\u{2DFF}' | '\u{A640}'..='\u{A69F}')
}

fn is_greek(c: char) -> bool {
    matches!(c, '\u{0370}'..='\u{03FF}' | '\u{1F00}'..='\u{1FFF}')
}

/// Accents, breathings and the diaeresis, as Elasticsearch's `greek_lowercase` drops them.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}' | '\u{0483}'..='\u{0489}')
}

/// A lowercase Greek letter without its accent, breathing or diaeresis; final and lunate sigma are σ.
fn greek_base(icu: &Icu, c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'ά' => 'α',
        'έ' | 'ϵ' => 'ε',
        'ή' => 'η',
        'ί' | 'ϊ' | 'ΐ' => 'ι',
        'ό' => 'ο',
        'ύ' | 'ϋ' | 'ΰ' => 'υ',
        'ώ' => 'ω',
        'ς' | 'ϲ' => 'σ',
        'ϐ' => 'β',
        'ϑ' => 'θ',
        'ϕ' => 'φ',
        'ϖ' => 'π',
        'ϰ' => 'κ',
        'ϱ' => 'ρ',
        '\u{1F00}'..='\u{1FFF}' => {
            let unit = [c as u16];
            let decomposed = icu.nfkd(&unit).unwrap_or_default();
            char::decode_utf16(decomposed).flatten().next().and_then(|b| b.to_lowercase().next()).unwrap_or(c)
        }
        _ => c,
    }
}

/// A Cyrillic letter typed as its base and a combining mark (и + ◌̆ for й).
fn composed(letter: char, mark: char) -> Option<char> {
    Some(match (letter, mark) {
        ('и', '\u{0306}') => 'й',
        ('у', '\u{0306}') => 'ў',
        ('е', '\u{0308}') => 'ё',
        ('і', '\u{0308}') => 'ї',
        ('и', '\u{0300}') => 'ѝ',
        ('е', '\u{0300}') => 'ѐ',
        _ => return None,
    })
}

/// One word of a Cyrillic or Greek locale in ASCII. Cyrillic and Greek letters take their code (`ё` is `е` in
/// Russian, where it is mostly written so); one without a code (ә, ђ outside Serbian) stays as it is, lowercase.
/// Everything else goes through ICU `Any-Latin;Latin-ASCII` as in v31 (`café` is `cafe`).
pub(crate) fn romanize(icu: &Icu, locale: &str, word: &[u16]) -> String {
    let text = String::from_utf16_lossy(word);
    let mut out = String::with_capacity(text.len());
    let mut other: Vec<u16> = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if !(is_cyrillic(c) || is_greek(c)) || !c.is_alphabetic() {
            if locale == "sr" && matches!(c, 'đ' | 'Đ') {
                other.extend("dj".encode_utf16());
            } else {
                let mut units = [0u16; 2];
                other.extend_from_slice(c.encode_utf16(&mut units));
            }
            continue;
        }
        flush(icu, &mut other, &mut out);
        let code = if is_greek(c) {
            let base = greek_base(icu, c);
            greek(base).ok_or(base)
        } else {
            let mut letter = c.to_lowercase().next().unwrap_or(c);
            if let Some(&mark) = chars.peek()
                && let Some(l) = composed(letter, mark)
            {
                chars.next();
                letter = l;
            }
            match (locale, letter) {
                ("ru", 'ё') => Ok("e"),
                ("sr", _) => serbian(letter).ok_or(letter),
                _ => cyrillic(letter).ok_or(letter),
            }
        };
        match code {
            Ok(code) => out.push_str(code),
            Err(letter) => out.push(letter),
        }
        while chars.next_if(|&m| is_mark(m)).is_some() {}
    }
    flush(icu, &mut other, &mut out);
    out
}

fn flush(icu: &Icu, other: &mut Vec<u16>, out: &mut String) {
    if !other.is_empty() {
        out.push_str(&String::from_utf16_lossy(&icu.transliterate("Any-Latin;Latin-ASCII", other)));
        other.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RU: &str = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя";
    const UK_BE: &str = "ґєіїў";
    const EL: &str = "αβγδεζηθικλμνξοπρστυφχψω";

    fn codes(letters: &str, code: fn(char) -> Option<&'static str>) -> Vec<(char, &'static str)> {
        letters.chars().map(|c| (c, code(c).unwrap_or_else(|| panic!("{c} has no code")))).collect()
    }

    /// No code is the start of another (so none is another's either, and a word's codes read back one way).
    fn assert_prefix_free(codes: &[(char, &str)]) {
        for (a, x) in codes {
            for (b, y) in codes {
                assert!(a == b || !y.starts_with(x), "{a} ({x}) starts {b} ({y})");
            }
        }
    }

    #[test]
    fn every_letter_has_a_code_no_code_starts_another() {
        let mut all = codes(RU, cyrillic);
        all.extend(codes(UK_BE, cyrillic));
        assert_prefix_free(&all);
        assert_prefix_free(&codes(EL, greek));
        for (_, code) in all.iter().chain(&codes(EL, greek)) {
            assert!(!code.is_empty() && code.bytes().all(|b| b.is_ascii_lowercase()), "{code}");
        }
    }

    fn t(text: &str, locale: &str) -> Vec<String> {
        crate::tokenize(text, crate::TokenizerOptions { locale, ..Default::default() }).unwrap()
    }

    #[test]
    fn words_a_letter_apart_stay_apart() {
        if crate::icu::icu().is_none() {
            return;
        }
        let pairs = [
            ("ru", "шарики", "сарики"),
            ("ru", "жара", "зара"),
            ("ru", "чай", "цай"),
            ("ru", "щит", "шит"),
            ("ru", "брать", "брат"),
            ("ru", "съесть", "сесть"),
            ("ru", "мэр", "мер"),
            ("ru", "люк", "лук"),
            ("ru", "ряд", "рад"),
            ("ru", "быть", "бить"),
            ("uk", "кіт", "кит"),
            ("uk", "їх", "іх"),
            ("uk", "ґанок", "ганок"),
            ("uk", "єнот", "енот"),
            ("be", "ўсё", "усё"),
            ("be", "лёд", "лед"),
            ("bg", "път", "пт"),
            ("bg", "щом", "шом"),
            ("el", "ήλιος", "έλιος"),
            ("el", "ώρα", "όρα"),
            ("el", "ψάρι", "πσάρι"),
            ("el", "θέμα", "τέμα"),
        ];
        for (locale, a, b) in pairs {
            assert_ne!(t(a, locale), t(b, locale), "{locale}: {a} {b}");
        }
        assert!(!t("каша", "ru")[0].starts_with(&t("кас", "ru")[0]));
    }

    #[test]
    fn folds_kept_on_purpose() {
        if crate::icu::icu().is_none() {
            return;
        }
        assert_eq!(t("всё", "ru"), t("все", "ru"));
        assert_eq!(t("моло́ко", "ru"), t("молоко", "ru"));
        assert_eq!(t("мои\u{0306}", "ru"), t("мой", "ru"));
        assert_eq!(t("Ελλάδα", "el"), t("ελλαδα", "el"));
        assert_eq!(t("παϊδάκια", "el"), t("παιδακια", "el"));
        assert_eq!(t("ΛΌΓΟΣ λόγος ὁ λόγος", "el"), ["logos", "logos", "o", "logos"]);
        assert_eq!(t("шума šuma suma", "sr"), ["suma", "suma", "suma"]);
        assert_eq!(t("ђак đak љубав џем", "sr"), ["djak", "djak", "ljubav", "dzem"]);
    }

    #[test]
    fn words_in_ascii() {
        if crate::icu::icu().is_none() {
            return;
        }
        assert_eq!(t("Тест test", "ru"), ["test", "test"]);
        assert_eq!(t("Щука жжёт Хрущёв", "ru"), ["hhsuka", "hzhzet", "xruhhsev"]);
        assert_eq!(t("Київ Львів", "uk"), ["kiyiv", "lqvhiv"]);
        assert_eq!(t("България", "bg"), ["bhqlgariya"]);
        assert_eq!(t("Θεσσαλονίκη ψυχή", "el"), ["qessalonikh", "yuxh"]);
        assert_eq!(t("Қазақ Café", "ru"), ["қazaқ", "cafe"]);
        // Bulgarian ѝ ("her") has no code and is not и ("and"); Greek punctuation is dropped as in v31.
        assert_eq!(t("ѝ и\u{0300} и", "bg"), ["ѝ", "ѝ", "i"]);
        assert_eq!(t("τι\u{037E} ναι", "el"), ["ti", "nai"]);
    }
}
