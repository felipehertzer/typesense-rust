use crate::{Stemmer, Token, Tokenizer, TokenizerOptions, UnsupportedLocale, normalize_ascii_no_spaces, tokenize};

fn opts(normalize: bool, no_op: bool) -> TokenizerOptions<'static> {
    TokenizerOptions { normalize, no_op, ..Default::default() }
}

fn toks(text: &str, options: TokenizerOptions<'_>) -> Vec<String> {
    tokenize(text, options).unwrap()
}

fn norm(text: &str) -> Vec<String> {
    toks(text, TokenizerOptions::default())
}

fn full(text: &str, options: TokenizerOptions<'_>) -> Vec<(String, usize, usize, usize)> {
    Tokenizer::new(text, options).unwrap().map(|t| (t.text, t.index, t.start, t.end)).collect()
}

fn t(text: &str, index: usize, start: usize, end: usize) -> (String, usize, usize, usize) {
    (text.to_owned(), index, start, end)
}

// ---- test/tokenizer_test.cpp, default-locale cases

#[test]
fn should_tokenize_normalize_different_strings() {
    assert_eq!(norm("Mise T.J. à  jour  Timy depuis PC"), ["mise", "tj", "a", "jour", "timy", "depuis", "pc"]);
    assert_eq!(
        norm("Michael Jordan:\nWelcome, everybody. Welcome! "),
        ["michael", "jordan", "welcome", "everybody", "welcome"]
    );
    assert_eq!(norm(" Michael  Jordan  "), ["michael", "jordan"]);
    assert_eq!(toks("foobar", opts(false, false)), ["foobar"]);
    assert_eq!(toks("foo-bar-baz", opts(false, false)), ["foobarbaz"]);
    assert_eq!(toks("foo-bar-baz", opts(true, false)), ["foobarbaz"]);
    assert_eq!(toks("foo     bar", opts(false, false)), ["foo", "bar"]);
    assert_eq!(
        toks("https://www.amazon.com/s?k=phone&ref=nb_sb_noss_2", opts(false, false)),
        ["httpswwwamazoncomskphonerefnbsbnoss2"]
    );
    let special = "Special ½¥ and தமிழ் 你好吗 abcÅà123ß12 here.";
    assert_eq!(toks(special, opts(true, true)), [special]);
}

#[test]
fn should_tokenize_normalize_unicode_strings() {
    assert_eq!(
        norm("Special ½¥ and -thenதமிழ், 你2好吗 abcÅà123ß12 verläßlich here."),
        ["special", "12yen", "and", "thenதமிழ்", "你2好吗", "abcaa123ss12", "verlasslich", "here"]
    );
    assert_eq!(toks("Mise  à,  jour.", opts(false, false)), ["Mise", "à", "jour"]);
    assert_eq!(norm("à"), ["a"]);
}

#[test]
fn should_tokenize_iteratively() {
    let text = "Michael Jordan:\n\nWelcome, everybody. Welcome!";
    let expected = ["michael", "jordan", "welcome", "everybody", "welcome"];
    let got: Vec<Token> = Tokenizer::new(text, opts(true, false)).unwrap().collect();
    assert_eq!(got.len(), expected.len());
    for (i, (token, want)) in got.iter().zip(expected).enumerate() {
        assert_eq!(token.index, i);
        assert_eq!(token.text, want);
    }
    assert_eq!(toks(text, opts(false, true)), [text]);
}

#[test]
fn should_tokenize_text_with_custom_special_chars() {
    let options = TokenizerOptions { locale: "en", symbols_to_index: b"-", ..Default::default() };
    assert_eq!(toks("and -some -more", options), ["and", "-some", "-more"]);
}

#[test]
fn should_tokenize_locale_text_english() {
    let options = TokenizerOptions { normalize: false, locale: "en", ..Default::default() };
    assert_eq!(toks("Odd Thomas", options), ["Odd", "Thomas"]);
}

#[test]
fn should_tokenize_swedish_text_in_default_locale() {
    assert_eq!(norm("Ängelholm"), ["angelholm"]);
}

// Cases clients depend on, and edge cases (expectations from v31, data/v31_tokens.txt).

#[test]
fn abbreviations_and_hyphens() {
    assert_eq!(norm("U.S."), ["us"]);
    assert_eq!(norm("Garden-LTD"), ["gardenltd"]);
    assert_eq!(
        full("U.S. Garden-LTD stewards", TokenizerOptions::default()),
        [t("us", 0, 0, 3), t("gardenltd", 1, 5, 14), t("stewards", 2, 16, 23)]
    );
    assert_eq!(norm("U.S.A.-based Garden-LTD's"), ["usabased", "gardenltds"]);
}

#[test]
fn curly_quotes_and_typography() {
    assert_eq!(
        full("‘quoted’ “double” it’s", TokenizerOptions::default()),
        [t("quoted", 0, 3, 11), t("double", 1, 16, 24), t("its", 2, 26, 31)]
    );
    assert_eq!(norm("don't „low‟ ‹a› «b»"), ["dont", "low", "a", "b"]);
    // libiconv turns the bullet into "o".
    assert_eq!(norm("em—dash en–dash ellipsis… bullet•point"), ["emdash", "endash", "ellipsis", "bulletopoint"]);
}

/// Each token with the possessive's word (`Tokenizer::possessive_word`).
fn with_words(text: &str, options: TokenizerOptions<'_>) -> Vec<(String, Option<String>)> {
    let mut tok = Tokenizer::new(text, options).unwrap();
    let mut out = Vec::new();
    while tok.advance().is_some() {
        out.push((tok.text().to_owned(), tok.possessive_word().map(str::to_owned)));
    }
    out
}

#[test]
fn a_possessive_is_also_its_word() {
    let w = |t: &str, word: Option<&str>| (t.to_owned(), word.map(str::to_owned));
    // The tokens stay v31's; the word comes with them.
    assert_eq!(
        with_words("Deloitte’s results", TokenizerOptions::default()),
        [w("deloittes", Some("deloitte")), w("results", None)]
    );
    assert_eq!(
        with_words("Deloitte's. DELOITTE’S Deloitte＇s it's 1990’s", TokenizerOptions::default())
            .into_iter()
            .map(|(_, word)| word)
            .collect::<Vec<_>>(),
        ["deloitte", "deloitte", "deloitte", "it", "1990"].map(|x| Some(x.to_owned()))
    );
    // Not a possessive: other letters after the apostrophe, more after the `s`, no word before, no `s`.
    assert!(
        with_words("don't O'Brien Deloitte’st Deloitte’s2 ’s Directors’ rock'n'roll", TokenizerOptions::default())
            .iter()
            .all(|(_, word)| word.is_none())
    );
    let opts = |symbols: &'static [u8], separators: &'static [u8]| TokenizerOptions {
        symbols_to_index: symbols,
        separators,
        ..Default::default()
    };
    // An apostrophe the collection indexes or splits on is not dropped: no possessive.
    assert_eq!(with_words("Deloitte's", opts(b"'", b"")), [w("deloitte's", None)]);
    assert_eq!(with_words("Deloitte's", opts(b"", b"'")), [w("deloitte", None), w("s", None)]);
    assert_eq!(with_words("Deloitte's-led", opts(b"-", b"")), [w("deloittes-led", None)]);
    let raw = TokenizerOptions { normalize: false, ..Default::default() };
    assert_eq!(with_words("Deloitte’s", raw), [w("Deloitte’s", None)]);
    // Stemmed, the word is given only when its stem is another.
    struct Plural;
    impl Stemmer for Plural {
        fn stem(&self, word: &str) -> String {
            word.strip_suffix('s').unwrap_or(word).to_owned()
        }
    }
    let stemmed = TokenizerOptions { stemmer: Some(&Plural), ..Default::default() };
    assert_eq!(with_words("Deloitte’s James’s", stemmed), [w("deloitte", None), w("james", Some("jame"))]);
}

#[test]
fn accented_names() {
    assert_eq!(
        norm("José Müller Søren Straße Łukasz Ærøskøbing Þór Œuvre Dvořák Đorđe"),
        ["jose", "muller", "soren", "strasse", "lukasz", "aeroskobing", "thor", "oeuvre", "dvorak", "dorde"]
    );
    assert_eq!(
        toks("José Müller Søren Straße Łukasz", opts(false, false)),
        ["José", "Müller", "Søren", "Straße", "Łukasz"]
    );
    // Decomposed accents keep the combining mark (libiconv EILSEQ).
    assert_eq!(norm("e\u{301} o\u{308}"), ["e\u{301}", "o\u{308}"]);
}

#[test]
fn emoji_are_kept() {
    assert_eq!(
        full("I ❤️ NY 😀 👍🏽 🇦🇺 family👨‍👩‍👧", TokenizerOptions::default()),
        [
            t("i", 0, 0, 0),
            t("❤️", 1, 2, 7),
            t("ny", 2, 9, 10),
            t("😀", 3, 12, 15),
            t("👍🏽", 4, 17, 24),
            t("🇦🇺", 5, 26, 33),
            t("family👨‍👩‍👧", 6, 35, 58),
        ]
    );
}

#[test]
fn cjk_and_other_scripts_in_default_locale() {
    // No word breaking; the fullwidth comma transliterates to "," and is dropped, "。" is kept.
    assert_eq!(
        norm("東京 tower 你好，世界。 こんにちは 안녕하세요"),
        ["東京", "tower", "你好世界。", "こんにちは", "안녕하세요"]
    );
    assert_eq!(norm("Привет мир Γειά"), ["Привет", "мир", "Γειά"]);
}

#[test]
fn tabs_and_newlines() {
    // Only space and newline separate; tab, CR, VT and FF are skipped (include/tokenizer.h:58).
    assert_eq!(
        full("foo\tbar\nbaz\r\nqux\x0bquux\x0cend", TokenizerOptions::default()),
        [t("foobar", 0, 0, 6), t("baz", 1, 8, 11), t("quxquuxend", 2, 13, 24)]
    );
    let tab = TokenizerOptions { separators: b"\t", ..Default::default() };
    assert_eq!(toks("foo\tbar", tab), ["foo", "bar"]);
    assert!(norm("  \t\n  ").is_empty());
    assert!(norm("").is_empty());
    assert!(toks("", opts(true, true)).is_empty());
    assert!(norm("!!! ... ---").is_empty());
}

#[test]
fn whitespace_lookalikes_join_words() {
    // NBSP becomes " " and soft hyphen "-", both dropped; zero-width chars and BOM are kept.
    assert_eq!(
        norm("non\u{a0}breaking soft\u{ad}hyphen zero\u{200b}width bom\u{feff}"),
        ["nonbreaking", "softhyphen", "zero\u{200b}width", "bom\u{feff}"]
    );
}

#[test]
fn long_tokens() {
    let a = "a".repeat(300);
    assert_eq!(full(&a, TokenizerOptions::default()), [t(&a, 0, 0, 299)]);
    let word = "Ünïcödé".repeat(40);
    assert_eq!(full(&word, TokenizerOptions::default()), [t(&"unicode".repeat(40), 0, 0, word.len() - 1)]);
}

#[test]
fn compatibility_forms() {
    assert_eq!(
        norm("ﬃ ﬁ ＡＢＣ １２３ ǅ ™ © ® ½ ¼ ㎒ ㎯ Ⅻ ①"),
        ["ffi", "fi", "abc", "123", "dz", "tm", "c", "r", "12", "14", "mhz", "rads", "xii", "1"]
    );
    // libiconv fails with E2BIG on ㎯ ("rad/s2") but v31 keeps the partial write.
    assert_eq!(norm("a㎯b"), ["aradsb"]);
}

#[test]
fn symbols_and_separators() {
    let o = |symbols: &'static [u8], separators: &'static [u8]| TokenizerOptions {
        symbols_to_index: symbols,
        separators,
        ..Default::default()
    };
    assert_eq!(toks("C++ C# .NET", o(b"+#", b"")), ["c++", "c#", "net"]);
    assert_eq!(toks("foo-bar/baz qux", o(b"", b"-/")), ["foo", "bar", "baz", "qux"]);
    // symbols_to_index wins over separators (include/tokenizer.h:57).
    assert_eq!(toks("foo-bar", o(b"-", b"-")), ["foo-bar"]);
    // index.cpp:1226 indexes space so only newlines split.
    assert_eq!(toks("hello world\nfoo bar", o(b" ", b"")), ["hello world", "foo bar"]);
    assert_eq!(toks("say \"hello world\" now", o(b"\"", b"")), ["say", "\"hello", "world\"", "now"]);
    assert_eq!(toks("U.S. 1,000.50", o(b".", b"")), ["u.s.", "1000.50"]);
}

#[test]
fn placeholders() {
    let o = TokenizerOptions { symbols_to_index: b"{}*.", is_placeholder: true, ..Default::default() };
    assert_eq!(toks("{Brand} Phone", o), ["{Brand}", "phone"]);
    // Skipped bytes and separators still apply inside braces; non-ASCII is still normalized.
    assert_eq!(toks("buy {brand_name} now {OPEN", o), ["buy", "{brandname}", "now", "{OPEN"]);
    assert_eq!(toks("{a b} c", o), ["{a", "b}", "c"]);
    assert_eq!(toks("{Ünï} X", o), ["{uni}", "x"]);
}

#[test]
fn nul_byte_is_skipped() {
    assert_eq!(norm("nul\0byte"), ["nulbyte"]);
}

#[test]
fn unsupported_locales_are_rejected() {
    // The ICU locales need ICU, which may be missing where the tests run.
    for locale in ["th", "zh", "ko", "ru", "sv", "fa", "ja"] {
        let options = TokenizerOptions { locale, ..Default::default() };
        let r = tokenize("x", options);
        if crate::icu::icu().is_some() {
            assert_eq!(r, Ok(vec!["x".to_string()]), "{locale}");
        } else {
            assert_eq!(r.err(), Some(UnsupportedLocale(locale.to_owned())));
        }
    }
    let options = TokenizerOptions { locale: "de_en", ..Default::default() };
    assert_eq!(toks("Garden-LTD", options), ["gardenltd"]);
}

#[test]
fn decr_token_counter_and_should_skip_char() {
    let mut tokenizer = Tokenizer::new("a b c", TokenizerOptions::default()).unwrap();
    assert_eq!(tokenizer.next().unwrap().index, 0);
    tokenizer.decr_token_counter();
    assert_eq!(tokenizer.next().unwrap().index, 0);
    assert_eq!(tokenizer.next().unwrap().index, 1);
    assert!(tokenizer.next().is_none());
    assert!(tokenizer.next().is_none());

    let tokenizer = Tokenizer::new("", TokenizerOptions { symbols_to_index: b"-", ..Default::default() }).unwrap();
    assert!(!tokenizer.should_skip_char(b'a'));
    assert!(!tokenizer.should_skip_char(b'-'));
    assert!(tokenizer.should_skip_char(b'.'));
    assert!(tokenizer.should_skip_char(b' '));
    assert!(!tokenizer.should_skip_char(0xC3));
}

struct Suffix;
impl Stemmer for Suffix {
    fn stem(&self, word: &str) -> String {
        word.strip_suffix('s').unwrap_or(word).to_owned()
    }
}

#[test]
fn stemmer_hook_skips_phrases() {
    // tokenizer.cpp:255 and :353: no stemming while a `"` phrase is open.
    let o = TokenizerOptions { symbols_to_index: b"\"", stemmer: Some(&Suffix), ..Default::default() };
    assert_eq!(toks("cats \"dogs birds\" fish", o), ["cat", "\"dogs", "birds\"", "fish"]);
    assert_eq!(toks("cats \"dogs", o), ["cat", "\"dogs"]);
    let o = TokenizerOptions { stemmer: Some(&Suffix), no_op: true, ..Default::default() };
    assert_eq!(toks("cats", o), ["cats"]);
}

#[test]
fn normalize_ascii_no_spaces_quirk() {
    assert_eq!(normalize_ascii_no_spaces("  Hello World  "), "hello world");
    assert_eq!(normalize_ascii_no_spaces("\tTab "), "\ttab");
    assert_eq!(normalize_ascii_no_spaces(" éA"), "éA");
    assert_eq!(normalize_ascii_no_spaces("éA"), "éa");
}

// ---- differential check against the real v31 Tokenizer (gen/gen.sh)

fn unescape(s: &str) -> String {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() {
            i += 1;
            match b[i] {
                b't' => out.push(b'\t'),
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b'x' => {
                    out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap());
                    i += 2;
                }
                other => out.push(other),
            }
        } else {
            out.push(b[i]);
        }
        i += 1;
    }
    String::from_utf8(out).unwrap()
}

#[test]
fn matches_v31_oracle() {
    struct Case {
        line: usize,
        normalize: bool,
        no_op: bool,
        placeholder: bool,
        symbols: Vec<u8>,
        separators: Vec<u8>,
        text: String,
        tokens: Vec<(String, usize, usize, usize)>,
        normalized: Option<String>,
    }

    let mut cases: Vec<Case> = Vec::new();
    for (n, line) in include_str!("../data/v31_tokens.txt").lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split('\t').collect();
        match f[0] {
            "C" => cases.push(Case {
                line: n + 1,
                normalize: f[1] == "1",
                no_op: f[2] == "1",
                placeholder: f[3] == "1",
                symbols: unescape(f[4]).into_bytes(),
                separators: unescape(f[5]).into_bytes(),
                text: unescape(f[6]),
                tokens: Vec::new(),
                normalized: None,
            }),
            "T" => cases.last_mut().unwrap().tokens.push((
                unescape(f[4]),
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
                f[3].parse().unwrap(),
            )),
            "N" => cases.last_mut().unwrap().normalized = Some(unescape(f[1])),
            other => panic!("line {}: unknown record {other}", n + 1),
        }
    }
    assert!(cases.len() > 3000, "fixture has {} cases", cases.len());

    let mut failures = Vec::new();
    for c in &cases {
        let options = TokenizerOptions {
            normalize: c.normalize,
            no_op: c.no_op,
            symbols_to_index: &c.symbols,
            separators: &c.separators,
            is_placeholder: c.placeholder,
            ..Default::default()
        };
        let got = full(&c.text, options);
        if got != c.tokens {
            failures.push(format!("line {}: {:?}\n  v31:  {:?}\n  rust: {:?}", c.line, c.text, c.tokens, got));
        }
        let normalized = normalize_ascii_no_spaces(&c.text);
        if Some(&normalized) != c.normalized.as_ref() {
            failures.push(format!("line {}: normalize_ascii_no_spaces({:?}) = {normalized:?}", c.line, c.text));
        }
    }
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}

/// Romance locales index and search words without diacritics (#3037); German keeps its umlauts, and English
/// (the default path) transliterates as before.
#[test]
fn romance_locales_fold_diacritics() {
    let loc = |locale: &'static str| TokenizerOptions { locale, ..Default::default() };
    if crate::icu::icu().is_none() {
        eprintln!("skipped: ICU missing");
        return;
    }
    assert_eq!(toks("Dípticos, Trípticos y Plegados", loc("es")), ["dipticos", "tripticos", "y", "plegados"]);
    assert_eq!(toks("Élève Français", loc("fr")), ["eleve", "francais"]);
    assert_eq!(toks("Ação São Paulo", loc("pt")), ["acao", "sao", "paulo"]);
    assert_eq!(toks("Über Größe", loc("de")), ["über", "grösse"]);
    assert_eq!(full("Dípticos x", loc("es")), [t("dipticos", 0, 0, 8), t("x", 1, 10, 10)]);
}
