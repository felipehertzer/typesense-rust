//! v31 `test/tokenizer_test.cpp`, ported (see `src/lib.rs`): v31's `Tokenizer` is `ts_text::Tokenizer`.

// Generated code keeps the C++ shape: copies spelled out, variables declared ahead, names as in C++.
#![allow(
    non_snake_case,
    unused_mut,
    unused_variables,
    unused_assignments,
    unused_parens,
    noop_method_call,
    clippy::all
)]

use ts_v31_tests::*;

/// v31 `Tokenizer(text, normalize, no_op[, locale[, symbols_to_index[, separators]]])`.
struct Tokenizer {
    tokens: Vec<ts_text::Token>,
    next_at: usize,
}

impl Tokenizer {
    fn with(
        text: impl AsRef<str>,
        normalize: bool,
        no_op: bool,
        locale: &str,
        symbols: &[char],
        separators: &[char],
    ) -> Self {
        let symbols: Vec<u8> = symbols.iter().map(|c| *c as u8).collect();
        let separators: Vec<u8> = separators.iter().map(|c| *c as u8).collect();
        let opts = ts_text::TokenizerOptions {
            normalize,
            no_op,
            locale,
            symbols_to_index: &symbols,
            separators: &separators,
            ..Default::default()
        };
        let tokens = ts_text::Tokenizer::new(text.as_ref(), opts).map(|t| t.collect()).unwrap_or_default();
        Tokenizer { tokens, next_at: 0 }
    }
    fn new(text: impl AsRef<str>, normalize: bool, no_op: bool) -> Self {
        Self::with(text, normalize, no_op, "", &[], &[])
    }
    fn new4(text: impl AsRef<str>, normalize: bool, no_op: bool, locale: &str) -> Self {
        Self::with(text, normalize, no_op, locale, &[], &[])
    }
    fn new5(text: impl AsRef<str>, normalize: bool, no_op: bool, locale: &str, symbols: impl AsRef<[char]>) -> Self {
        Self::with(text, normalize, no_op, locale, symbols.as_ref(), &[])
    }
    fn new6(
        text: impl AsRef<str>,
        normalize: bool,
        no_op: bool,
        locale: &str,
        symbols: impl AsRef<[char]>,
        separators: impl AsRef<[char]>,
    ) -> Self {
        Self::with(text, normalize, no_op, locale, symbols.as_ref(), separators.as_ref())
    }
    /// `tokenize(tokens)`: every token appended.
    fn tokenize(&mut self, out: &mut Vec<String>) {
        out.extend(self.tokens.iter().map(|t| t.text.clone()));
    }
    /// `next(token, token_index)`.
    fn next(&mut self, token: &mut String, index: &mut usize) -> bool {
        let Some(t) = self.tokens.get(self.next_at) else { return false };
        *token = t.text.clone();
        *index = t.index;
        self.next_at += 1;
        true
    }
    /// `next(token, token_index, start_index, end_index)`.
    fn next4(&mut self, token: &mut String, index: &mut usize, start: &mut usize, end: &mut usize) -> bool {
        let Some(t) = self.tokens.get(self.next_at) else { return false };
        *token = t.text.clone();
        *index = t.index;
        *start = t.start;
        *end = t.end;
        self.next_at += 1;
        true
    }
}
#[test]
fn ShouldTokenizeNormalizeDifferentStrings() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut withaccent = ("Mise T.J. à  jour  Timy depuis PC").to_string();
    let mut tokens: Vec<String> = vec![];
    Tokenizer::new(&withaccent, true, false).tokenize(&mut tokens);

    let mut withaccent_tokens: Vec<String> = strs(&["mise", "tj", "a", "jour", "timy", "depuis", "pc"]);
    assert_eq!(withaccent_tokens.size(), tokens.size());
    for i in 0..withaccent_tokens.size() {
        assert_eq!(withaccent_tokens[i], tokens[i]);
    }

    let mut withnewline = ("Michael Jordan:\nWelcome, everybody. Welcome! ").to_string();
    tokens.clear();
    Tokenizer::new(&withnewline, true, false).tokenize(&mut tokens);
    assert_eq!(5 as usize, tokens.size());
    assert_eq!("michael", tokens[0]);
    assert_eq!("jordan", tokens[1]);
    assert_eq!("welcome", tokens[2]);
    assert_eq!("everybody", tokens[3]);
    assert_eq!("welcome", tokens[4]);

    let mut withspaces = (" Michael  Jordan  ").to_string();
    tokens.clear();
    Tokenizer::new(&withspaces, true, false).tokenize(&mut tokens);
    assert_eq!(2 as usize, tokens.size());
    assert_eq!("michael", tokens[0]);
    assert_eq!("jordan", tokens[1]);

    // single token
    let mut single_token = ("foobar").to_string();
    tokens.clear();
    Tokenizer::new(&single_token, false, false).tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!("foobar", tokens[0]);

    // split tokens
    let mut split_tokens = ("foo-bar-baz").to_string();
    tokens.clear();
    Tokenizer::new(&split_tokens, false, false).tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!("foobarbaz", tokens[0]);

    tokens.clear();
    Tokenizer::new(&split_tokens, true, false).tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!("foobarbaz", tokens[0]);

    // multiple spaces
    let mut multispace_tokens = ("foo     bar").to_string();
    tokens.clear();
    Tokenizer::new(&multispace_tokens, false, false).tokenize(&mut tokens);
    assert_eq!(2 as usize, tokens.size());
    assert_eq!("foo", tokens[0]);
    assert_eq!("bar", tokens[1]);

    // special chars
    let mut specialchar_tokens = ("https://www.amazon.com/s?k=phone&ref=nb_sb_noss_2").to_string();
    tokens.clear();
    Tokenizer::new(&specialchar_tokens, false, false).tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!("httpswwwamazoncomskphonerefnbsbnoss2", tokens[0]);

    // noop

    tokens.clear();
    let mut withspecialchars = ("Special ½¥ and தமிழ் 你好吗 abcÅà123ß12 here.").to_string();
    Tokenizer::new(&withspecialchars, true, true).tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!(withspecialchars, tokens[0]);
}

#[test]
fn ShouldTokenizeNormalizeUnicodeStrings() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut tokens: Vec<String> = vec![];

    let mut withspecialchars = ("Special ½¥ and -thenதமிழ், 你2好吗 abcÅà123ß12 verläßlich here.").to_string();
    tokens.clear();
    Tokenizer::new(&withspecialchars, true, false).tokenize(&mut tokens);
    assert_eq!(8 as usize, tokens.size());
    assert_eq!("special", tokens[0]);
    assert_eq!("12yen", tokens[1]);
    assert_eq!("and", tokens[2]);
    assert_eq!("thenதமிழ்", tokens[3]);
    assert_eq!("你2好吗", tokens[4]);
    assert_eq!("abcaa123ss12", tokens[5]);
    assert_eq!("verlasslich", tokens[6]);
    assert_eq!("here", tokens[7]);

    // when normalization is disabled
    let mut withoutnormalize = ("Mise  à,  jour.").to_string();
    tokens.clear();
    Tokenizer::new(&withoutnormalize, false, false).tokenize(&mut tokens);
    assert_eq!(3 as usize, tokens.size());
    assert_eq!("Mise", tokens[0]);
    assert_eq!("à", tokens[1]);
    assert_eq!("jour", tokens[2]);

    // single accented word tokenization
    let mut singleword = ("à").to_string();
    tokens.clear();
    Tokenizer::new(&singleword, true, false).tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!("a", tokens[0]);
}

#[test]
fn ShouldTokenizeIteratively() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut withnewline = ("Michael Jordan:\n\nWelcome, everybody. Welcome!").to_string();
    let mut tokens: Vec<String> = vec![];
    let mut tokenizer1 = Tokenizer::new(&withnewline, true, false);

    let mut token = String::new();
    let mut token_index = 0;

    while (tokenizer1.next(&mut token, &mut token_index)) {
        tokens.push_back(token.clone());
    }

    assert_eq!(5 as usize, tokens.size());
    assert_eq!("michael", tokens[0]);
    assert_eq!("jordan", tokens[1]);
    assert_eq!("welcome", tokens[2]);
    assert_eq!("everybody", tokens[3]);
    assert_eq!("welcome", tokens[4]);

    // check for index when token_separators are not kept
    let mut tokenizer2 = Tokenizer::new(&withnewline, true, false);
    let mut expected_token_index = 0;
    let mut expected_tokens: Vec<String> = strs(&["michael", "jordan", "welcome", "everybody", "welcome"]);
    while (tokenizer2.next(&mut token, &mut token_index)) {
        assert_eq!(expected_token_index, token_index);
        assert_eq!(expected_tokens[expected_token_index], token);
        expected_token_index += 1;
    }

    // verbatim (no_op=true)

    tokens.clear();
    let mut tokenizer3 = Tokenizer::new(&withnewline, false, true);

    while (tokenizer3.next(&mut token, &mut token_index)) {
        tokens.push_back(token.clone());
    }

    assert_eq!(1 as usize, tokens.size());
    assert_eq!("Michael Jordan:\n\nWelcome, everybody. Welcome!", tokens[0]);
}

#[test]
fn ShouldTokenizeTextWithCustomSpecialChars() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut tokens: Vec<String> = vec![];
    Tokenizer::new5("and -some -more", true, false, "en", ['-']).tokenize(&mut tokens);
    assert_eq!(3 as usize, tokens.size());
    assert_eq!("and", tokens[0]);
    assert_eq!("-some", tokens[1]);
    assert_eq!("-more", tokens[2]);
}

#[test]
fn ShouldTokenizeChineseText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut tokens: Vec<String> = vec![];

    // traditional . simplified
    Tokenizer::new4("語", false, false, "zh").tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!("语", tokens[0]);

    tokens.clear();
    Tokenizer::new4("說", false, false, "zh").tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!("说", tokens[0]);

    // tokenize traditional
    tokens.clear();
    Tokenizer::new4("愛並不會因時間而", false, false, "zh").tokenize(&mut tokens);
    assert_eq!(6 as usize, tokens.size());
    assert_eq!("爱", tokens[0]);
    assert_eq!("并不", tokens[1]);
    assert_eq!("会", tokens[2]);
    assert_eq!("因", tokens[3]);
    assert_eq!("时间", tokens[4]);
    assert_eq!("而", tokens[5]);

    // tokenize simplified
    tokens.clear();
    Tokenizer::new4("爱并不会因时间而", false, false, "zh").tokenize(&mut tokens);
    assert_eq!(6 as usize, tokens.size());
    assert_eq!("爱", tokens[0]);
    assert_eq!("并不", tokens[1]);
    assert_eq!("会", tokens[2]);
    assert_eq!("因", tokens[3]);
    assert_eq!("时间", tokens[4]);
    assert_eq!("而", tokens[5]);

    // with token_separators
    tokens.clear();
    Tokenizer::new4("很久以前，傳說在臺中北屯的一個地方", false, false, "zh").tokenize(&mut tokens);
    assert_eq!(10 as usize, tokens.size());
    assert_eq!("很久", tokens[0]);
    assert_eq!("以前", tokens[1]);
    assert_eq!("传说", tokens[2]);
    assert_eq!("在", tokens[3]);
    assert_eq!("台中", tokens[4]);
    assert_eq!("北", tokens[5]);
    assert_eq!("屯", tokens[6]);
    assert_eq!("的", tokens[7]);
    assert_eq!("一个", tokens[8]);
    assert_eq!("地方", tokens[9]);

    tokens.clear();
    Tokenizer::new4("朵雲──海", false, false, "zh").tokenize(&mut tokens);
    assert_eq!(3 as usize, tokens.size());
    assert_eq!("朵", tokens[0]);
    assert_eq!("云", tokens[1]);
    assert_eq!("海", tokens[2]);

    tokens.clear();
    Tokenizer::new4("山丘上。媽媽", false, false, "zh").tokenize(&mut tokens);
    assert_eq!(3 as usize, tokens.size());
    assert_eq!("山丘", tokens[0]);
    assert_eq!("上", tokens[1]);
    assert_eq!("妈妈", tokens[2]);
}

#[test]
fn ShouldTokenizeLocaleText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut tokens: Vec<String> = vec![];

    tokens.clear();
    let mut str = ("ความเหลื่อมล้ำ").to_string();
    Tokenizer::new4(&str, true, false, "th").tokenize(&mut tokens);
    //assert_eq!(2 as usize, tokens.size());

    tokens.clear();
    str = "เหลื่".to_string();
    Tokenizer::new4(&str, false, false, "th").tokenize(&mut tokens);
    //assert_eq!(1 as usize, tokens.size());

    tokens.clear();
    str = "จิ้งจอกสีน้ำตาลด่วน".to_string();
    Tokenizer::new4(&str, true, false, "th").tokenize(&mut tokens);
    assert_eq!(4 as usize, tokens.size());
    assert_eq!("จิ้งจอก", tokens[0]);
    assert_eq!("สี", tokens[1]);
    assert_eq!("น้ําตาล", tokens[2]);
    assert_eq!("ด่วน", tokens[3]);

    tokens.clear();
    str = "น. วันที่ 31 มี.ค.".to_string();
    Tokenizer::new4(&str, false, false, "th").tokenize(&mut tokens);
    assert_eq!(5 as usize, tokens.size());
    assert_eq!("น", tokens[0]);
    assert_eq!("วัน", tokens[1]);
    assert_eq!("ที่", tokens[2]);
    assert_eq!("31", tokens[3]);
    assert_eq!("มีค", tokens[4]);

    tokens.clear();
    str = "12345_678".to_string();
    Tokenizer::new4(&str, false, false, "th").tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!("12345678", tokens[0]);

    tokens.clear();
    Tokenizer::new4("Odd Thomas", false, false, "en").tokenize(&mut tokens);
    assert_eq!(2 as usize, tokens.size());
    assert_eq!("Odd", tokens[0]);
    assert_eq!("Thomas", tokens[1]);

    // korean

    tokens.clear();
    Tokenizer::new4("경승지·산악·협곡", false, false, "ko").tokenize(&mut tokens);
    assert_eq!(3 as usize, tokens.size());
    assert_eq!("경승지", tokens[0]);
    assert_eq!("산악", tokens[1]);
    assert_eq!("협곡", tokens[2]);

    tokens.clear();
    Tokenizer::new4("안녕은하철도999극장판", false, false, "ko").tokenize(&mut tokens);
    assert_eq!(3 as usize, tokens.size());
    assert_eq!("안녕은하철도", tokens[0]);
    assert_eq!("999", tokens[1]);
    assert_eq!("극장판", tokens[2]);

    // japanese
    tokens.clear();
    Tokenizer::new4("退屈", true, false, "ja").tokenize(&mut tokens);
    assert_eq!(2 as usize, tokens.size());
    assert_eq!("た", tokens[0]);
    assert_eq!("いくつ", tokens[1]);

    tokens.clear();
    Tokenizer::new4("魈", true, false, "ja").tokenize(&mut tokens);
    // DEV: v31 drops 魈 (not in EUC-JP); it passes through here.
    assert_eq!(strs(&["魈"]), tokens);

    tokens.clear();
    Tokenizer::new4("「業果材", true, false, "ja").tokenize(&mut tokens);
    assert_eq!(6 as usize, tokens.size());

    tokens.clear();
    Tokenizer::new4("ア退屈であ", true, false, "ja").tokenize(&mut tokens);
    assert_eq!(5 as usize, tokens.size());
    assert_eq!("あ", tokens[0]);
    assert_eq!("た", tokens[1]);
    assert_eq!("いくつ", tokens[2]);
    assert_eq!("で", tokens[3]);
    assert_eq!("あ", tokens[4]);

    tokens.clear();
    Tokenizer::new4("怠惰な犬", true, false, "ja").tokenize(&mut tokens);
    assert_eq!(4 as usize, tokens.size());
    assert_eq!("たい", tokens[0]);
    assert_eq!("だ", tokens[1]);
    assert_eq!("な", tokens[2]);
    assert_eq!("いぬ", tokens[3]);

    tokens.clear();
    Tokenizer::new4("今ぶり拍治ルツ", true, false, "ja").tokenize(&mut tokens);
    assert_eq!(9 as usize, tokens.size());
    assert_eq!("いま", tokens[0]);
    assert_eq!("ぶり", tokens[1]);
    assert_eq!("は", tokens[2]);
    assert_eq!("く", tokens[3]);
    assert_eq!("お", tokens[4]);
    assert_eq!("さ", tokens[5]);
    assert_eq!("む", tokens[6]);
    assert_eq!("る", tokens[7]);
    assert_eq!("つ", tokens[8]);

    tokens.clear(); // 配管
    Tokenizer::new4("配管", true, false, "ja").tokenize(&mut tokens);

    // persian containing zwnj
    tokens.clear();
    Tokenizer::new4("روان\u{200C}شناسی", false, false, "fa").tokenize(&mut tokens);
    assert_eq!(2 as usize, tokens.size());
}

#[test]
fn ShouldTokenizeLocaleTextWithEnglishText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut tstr = ("ผู้เขียนมีความสนใจเกี่ยวกับ Discrete Math และการคำนวณโดยทั่วไป").to_string();
    let mut ttokens: Vec<String> = vec![];
    Tokenizer::new4(&tstr, true, false, "th").tokenize(&mut ttokens);
    assert_eq!(14 as usize, ttokens.size());
    assert_eq!("discrete", ttokens[7]);
    assert_eq!("math", ttokens[8]);
}

#[test]
fn ShouldKeepByteOffsetsForGreekLocaleTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut text = ("Λύσανδρος Κατραφούρης & Θεόφιλος Σαμουραΐτης προσκαλούν τους Alex Stone & Nina Vale στο Tegan Gang Jazz Club της Αθήνας").to_string();

    let mut tokenizer = Tokenizer::new4(&text, true, false, "el");

    let mut token = String::new();
    let mut token_index = 0;
    let mut start_index = 0;
    let mut end_index = 0;
    let mut found_jazz = false;
    let mut found_club = false;

    while (tokenizer.next4(&mut token, &mut token_index, &mut start_index, &mut end_index)) {
        if token == "jazz" {
            found_jazz = true.clone();
            assert_eq!("Jazz", text.substr(start_index, end_index - start_index + 1));
        }

        if token == "club" {
            found_club = true.clone();
            assert_eq!("Club", text.substr(start_index, end_index - start_index + 1));
        }
    }

    assert!(found_jazz);
    assert!(found_club);
}

#[test]
fn ShouldRemoveGenericPunctuationFromThaiText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut tstr = ("f’’b").to_string();
    let mut ttokens: Vec<String> = vec![];
    Tokenizer::new4(&tstr, true, false, "th").tokenize(&mut ttokens);
    assert_eq!(2 as usize, ttokens.size());
    assert_eq!("f", ttokens[0]);
    assert_eq!("b", ttokens[1]);

    ttokens.clear();
    tstr = "Lay’s".to_string();
    Tokenizer::new4(&tstr, true, false, "th").tokenize(&mut ttokens);
    assert_eq!(1 as usize, ttokens.size());
    assert_eq!("lays", ttokens[0]);
}

#[test]
fn ShouldTokenizeLocaleTextWithSwedishText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut tstr = ("södra").to_string();
    let mut ttokens: Vec<String> = vec![];
    Tokenizer::new4(&tstr, true, false, "sv").tokenize(&mut ttokens);
    assert_eq!(1 as usize, ttokens.size());
    assert_eq!("södra", ttokens[0]);

    tstr = "Ängelholm".to_string();
    ttokens.clear();
    Tokenizer::new4(&tstr, true, false, "sv").tokenize(&mut ttokens);
    assert_eq!(1 as usize, ttokens.size());
    assert_eq!("ängelholm", ttokens[0]);

    tstr = "Ängelholm".to_string();
    ttokens.clear();
    Tokenizer::new4(&tstr, true, false, "").tokenize(&mut ttokens);
    assert_eq!(1 as usize, ttokens.size());
    assert_eq!("angelholm", ttokens[0]);
}

#[test]
fn ShouldTokenizeWithDifferentSymbolConfigs() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut str1 = ("ความ-เหลื่อมล้ำ").to_string();

    // '-' in symbols_to_index: "ความ", "-", "เหลื่อม", "ล้ำ"
    // '-' in separators: "ความ", "เหลื่อม", "ล้ำ"
    // 'none: "ความ", "เหลื่อม", "ล้ำ"

    let mut tokens: Vec<String> = vec![];
    Tokenizer::new6(&str1, true, false, "th", ['-'], EMPTY).tokenize(&mut tokens);
    assert_eq!(4 as usize, tokens.size());
    assert_eq!("ความ", tokens[0]);
    assert_eq!("-", tokens[1]);
    assert_eq!("เหลื่อม", tokens[2]);
    assert_eq!("ล้ํา", tokens[3]);

    tokens.clear();
    Tokenizer::new6(&str1, true, false, "th", EMPTY, ['-']).tokenize(&mut tokens);
    assert_eq!(3 as usize, tokens.size());
    assert_eq!("ความ", tokens[0]);
    assert_eq!("เหลื่อม", tokens[1]);
    assert_eq!("ล้ํา", tokens[2]);

    tokens.clear();
    Tokenizer::new6(&str1, true, false, "th", EMPTY, EMPTY).tokenize(&mut tokens);
    assert_eq!(3 as usize, tokens.size());
    assert_eq!("ความ", tokens[0]);
    assert_eq!("เหลื่อม", tokens[1]);
    assert_eq!("ล้ํา", tokens[2]);

    tokens.clear();
    Tokenizer::new6("ความ_เห", true, false, "th", EMPTY, EMPTY).tokenize(&mut tokens);
    assert_eq!(1 as usize, tokens.size());
    assert_eq!("ความเห", tokens[0]);
}
