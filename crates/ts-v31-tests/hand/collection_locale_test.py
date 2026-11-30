"""Hand edits of the collection_locale_test draft: (test, old, new), or (test, None, port) for a whole test."""

CPP_RULES = []
RS_RULES = [
    (r"strs\(&\[word_9bytes,", "strs(&[word_9bytes.as_str(),"),
    (r"\\\\u([0-9A-Fa-f]{4})", r"\\\\u{\\1}"),
]
EDITS = []

# The Japanese tests of v31's collection_locale_test.cpp, by hand (C++ loops over brace lists, lambdas).
EDITS += [
    ("JapaneseQueryPreservesIndexedTokens", None, r"""
/// v31 `Tokenizer(text, true, false, "ja", symbols, separators).tokenize(tokens)`.
fn ja_tokens(text: &str, symbols: &[char], separators: &[char]) -> Vec<String> {
    let symbols: Vec<u8> = symbols.iter().map(|c| *c as u8).collect();
    let separators: Vec<u8> = separators.iter().map(|c| *c as u8).collect();
    let opts = ts_text::TokenizerOptions { normalize: true, no_op: false, locale: "ja", symbols_to_index: &symbols, separators: &separators, ..Default::default() };
    ts_text::Tokenizer::new(text, opts).map(|t| t.map(|t| t.text).collect()).unwrap_or_default()
}

#[test]
fn JapaneseQueryPreservesIndexedTokens() {
    let env = Env::new();
    let coll = env.create_collection("japanese", 1, &[field!("title", field_types::STRING, false, false, true, "ja")], "").get();
    let expected: Vec<String> = strs(&["う゛ぃ", "ー", "がん"]);
    let actual = ja_tokens("ヴィーガン", &[], &[]);
    assert_eq!(expected, actual);
    for query in ["ヴィーガン", "ヴァイオリン", "ヴィーガン cafe", "ビーガン", "和食"] {
        let indexed = ja_tokens(query, &[], &[]);
        let (mut included, mut unstemmed, mut excluded, mut phrases): (Vec<String>, Vec<String>, Vec<Vec<String>>, Vec<Vec<String>>) = (vec![], vec![], vec![], vec![]);
        coll.parse_search_query(query, &mut included, &mut unstemmed, &mut excluded, &mut phrases, "ja", false, "", None, &[], &[]);
        assert_eq!(indexed, included, "{query}");
    }
}
"""),
    ("JapaneseSearchPreservesNormalizedTerms", None, r"""
#[test]
fn JapaneseSearchPreservesNormalizedTerms() {
    let env = Env::new();
    let coll = env.create_collection("japanese", 1, &[field!("title", field_types::STRING, false, false, true, "ja")], "").get();
    let titles = ["ヴィーガン", "ビーガン", "ベジタリアン", "和食", "チキンウィング", "中華"];
    for (i, title) in titles.iter().enumerate() {
        assert!(coll.add(json!({"id": (i + 1).to_string(), "title": title}).dump()).ok());
    }
    for i in 0..4 {
        for prefix in [true, false] {
            let result = search!(coll, titles[i], ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [prefix], 0).get();
            assert_eq!(1, result["found"].i(), "{}", titles[i]);
            assert_eq!((i + 1).to_string(), result["hits"][0]["document"]["id"].s());
        }
    }
    let result = search!(coll, "存在しない", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(0, result["found"].i());
}
"""),
    ("JapaneseQueryOperatorsAndConfiguration", None, r"""
#[test]
fn JapaneseQueryOperatorsAndConfiguration() {
    let env = Env::new();
    let coll = env.create_collection("japanese", 1, &[field!("title", field_types::STRING, false, false, true, "ja")], "").get();
    let vegan: Vec<String> = strs(&["う゛ぃ", "ー", "がん"]);
    let parse = |query: &str, segmented: bool, symbols: &[char], separators: &[char], expected_include: Vec<String>,
                 expected_exclude: Vec<Vec<String>>, expected_phrases: Vec<Vec<String>>| {
        let (mut included, mut unstemmed, mut excluded, mut phrases): (Vec<String>, Vec<String>, Vec<Vec<String>>, Vec<Vec<String>>) = (vec![], vec![], vec![], vec![]);
        coll.parse_search_query(query, &mut included, &mut unstemmed, &mut excluded, &mut phrases, "ja", segmented, "", None, symbols, separators);
        assert_eq!(expected_include, included, "{query}");
        assert_eq!(expected_exclude, excluded, "{query}");
        assert_eq!(expected_phrases, phrases, "{query}");
    };
    parse("\"ヴィーガン\"", false, &[], &[], strs(&["*"]), vec![], vec![vegan.clone()]);
    parse("-\"ヴィーガン\" cafe", false, &[], &[], strs(&["cafe"]), vec![vegan.clone()], vec![]);
    parse("ヴィーガン -cafe", false, &[], &[], vegan.clone(), vec![strs(&["cafe"])], vec![]);
    parse("\"", false, &[], &[], strs(&["##hrhdh##"]), vec![], vec![]);
    parse("-", false, &[], &[], strs(&["##hrhdh##"]), vec![], vec![]);
    parse("ヴィーガン cafe", true, &[], &[], strs(&["ヴィーガン", "cafe"]), vec![], vec![]);
    for symbols in [vec![], vec!['-'], vec!['"'], vec!['#']] {
        for query in ["cafe-shop", "cafe\"shop", "cafe#shop", "ヴィーガン"] {
            let indexed = ja_tokens(query, &symbols, &['_']);
            parse(query, false, &symbols, &['_'], indexed, vec![], vec![]);
        }
    }
    let indexed = ja_tokens("ヴィーガン_cafe", &[], &['_']);
    parse("ヴィーガン_cafe", false, &[], &['_'], indexed, vec![], vec![]);
}
"""),
]
