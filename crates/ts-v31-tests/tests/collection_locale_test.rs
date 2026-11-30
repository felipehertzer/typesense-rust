//! v31 `test/collection_locale_test.cpp`, ported (see `src/lib.rs`).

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
/// v31 `Tokenizer(text, true, false, "ja", symbols, separators).tokenize(tokens)`.
fn ja_tokens(text: &str, symbols: &[char], separators: &[char]) -> Vec<String> {
    let symbols: Vec<u8> = symbols.iter().map(|c| *c as u8).collect();
    let separators: Vec<u8> = separators.iter().map(|c| *c as u8).collect();
    let opts = ts_text::TokenizerOptions {
        normalize: true,
        no_op: false,
        locale: "ja",
        symbols_to_index: &symbols,
        separators: &separators,
        ..Default::default()
    };
    ts_text::Tokenizer::new(text, opts).map(|t| t.map(|t| t.text).collect()).unwrap_or_default()
}

#[test]
fn JapaneseQueryPreservesIndexedTokens() {
    let env = Env::new();
    let coll = env
        .create_collection("japanese", 1, &[field!("title", field_types::STRING, false, false, true, "ja")], "")
        .get();
    let expected: Vec<String> = strs(&["う゛ぃ", "ー", "がん"]);
    let actual = ja_tokens("ヴィーガン", &[], &[]);
    assert_eq!(expected, actual);
    for query in ["ヴィーガン", "ヴァイオリン", "ヴィーガン cafe", "ビーガン", "和食"] {
        let indexed = ja_tokens(query, &[], &[]);
        let (mut included, mut unstemmed, mut excluded, mut phrases): (
            Vec<String>,
            Vec<String>,
            Vec<Vec<String>>,
            Vec<Vec<String>>,
        ) = (vec![], vec![], vec![], vec![]);
        coll.parse_search_query(
            query,
            &mut included,
            &mut unstemmed,
            &mut excluded,
            &mut phrases,
            "ja",
            false,
            "",
            None,
            &[],
            &[],
        );
        assert_eq!(indexed, included, "{query}");
    }
}

#[test]
fn JapaneseSearchPreservesNormalizedTerms() {
    let env = Env::new();
    let coll = env
        .create_collection("japanese", 1, &[field!("title", field_types::STRING, false, false, true, "ja")], "")
        .get();
    let titles = ["ヴィーガン", "ビーガン", "ベジタリアン", "和食", "チキンウィング", "中華"];
    for (i, title) in titles.iter().enumerate() {
        assert!(coll.add(json!({"id": (i + 1).to_string(), "title": title}).dump()).ok());
    }
    for i in 0..4 {
        for prefix in [true, false] {
            let result =
                search!(coll, titles[i], ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [prefix], 0).get();
            assert_eq!(1, result["found"].i(), "{}", titles[i]);
            assert_eq!((i + 1).to_string(), result["hits"][0]["document"]["id"].s());
        }
    }
    let result = search!(coll, "存在しない", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false], 0).get();
    assert_eq!(0, result["found"].i());
}

#[test]
fn JapaneseQueryOperatorsAndConfiguration() {
    let env = Env::new();
    let coll = env
        .create_collection("japanese", 1, &[field!("title", field_types::STRING, false, false, true, "ja")], "")
        .get();
    let vegan: Vec<String> = strs(&["う゛ぃ", "ー", "がん"]);
    let parse = |query: &str,
                 segmented: bool,
                 symbols: &[char],
                 separators: &[char],
                 expected_include: Vec<String>,
                 expected_exclude: Vec<Vec<String>>,
                 expected_phrases: Vec<Vec<String>>| {
        let (mut included, mut unstemmed, mut excluded, mut phrases): (
            Vec<String>,
            Vec<String>,
            Vec<Vec<String>>,
            Vec<Vec<String>>,
        ) = (vec![], vec![], vec![], vec![]);
        coll.parse_search_query(
            query,
            &mut included,
            &mut unstemmed,
            &mut excluded,
            &mut phrases,
            "ja",
            segmented,
            "",
            None,
            symbols,
            separators,
        );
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

#[test]
fn SearchAgainstJapaneseText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "ja"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![strs(&["今ぶり拍治ルツ", "Dustin Kensrue"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "拍治", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    //LOG(INFO) << results;
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    //assert_eq!("今ぶり<mark>拍</mark><mark>治</mark>ルツ", results["hits"][0]["highlights"][0]["snippet"].s());
}

#[test]
fn SearchAgainstChineseText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "zh"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["爱并不会因时间而", "Dustin Kensrue"]),
        strs(&["很久以前，傳說在臺中北屯的一個地方", "Gord Downie"]),
        strs(&["獻給我思念的每一朵雲──海", "Dustin Kensrue"]),
        strs(&["看誰先跑到小山丘上。媽媽總是第", "Jamie Phua"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "并", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("爱<mark>并</mark>不会因时间而", results["hits"][0]["highlights"][0]["snippet"].s());

    // partial token should not match as prefix when prefix is set to false

    results = search!(coll1, "并", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(0, results["found"].i());

    results = search!(coll1, "上媽", ["title", "artist"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!(
        "看誰先跑到小山丘<mark>上</mark>。<mark>媽</mark>媽總是第",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    // search using simplified chinese

    results = search!(coll1, "妈", ["title", "artist"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());
    assert_eq!("看誰先跑到小山丘上。<mark>媽</mark>媽總是第", results["hits"][0]["highlights"][0]["snippet"].s());
}

#[test]
fn SearchAgainstThaiText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "th"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["ลงที่นั่นโดยรถไฟ", "Dustin Kensrue"]),
        strs(&["พกติดตัวเสมอ", "Gord Downie"]),
        strs(&["พกไฟ\nเสมอ", "Dustin Kensrue"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "ลงรถไฟ", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>ลง</mark>ที่นั่นโดย<mark>รถไฟ</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    results =
        search!(coll1, "ลงรถไฟ downie", ["title", "artist"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true], 10).get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>ลง</mark>ที่นั่นโดย<mark>รถไฟ</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    assert_eq!("1", results["hits"][1]["document"]["id"].s());
    assert_eq!("Gord <mark>Downie</mark>", results["hits"][1]["highlights"][0]["snippet"].s());

    results = search!(coll1, "พกไฟ", ["title", "artist"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
    assert_eq!("<mark>พกไฟ</mark>\nเสมอ", results["hits"][0]["highlights"][0]["snippet"].s());
}

#[test]
fn ThaiTextShouldBeNormalizedToNFKC() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "th"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![strs(&["น้ำมัน", "Dustin Kensrue"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "น้ํามัน", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
}

#[test]
fn ThaiTextShouldRespectSeparators() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_json = parse(
        r#"{
        "name": "coll1",
        "fields": [
            {"name": "title", "type": "string", "locale": "th"}
        ]
    }"#,
    );

    let mut coll1 = env.create_collection_json(coll_json.clone()).get();

    let mut doc = json!({});
    doc["title"] = json!("alpha-beta-gamma");
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "*", EMPTY, "title:=alpha-beta-gamma", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());

    // now with `symbols_to_index`
    coll_json = parse(
        r#"{
        "name": "coll2",
        "symbols_to_index": ["-"],
        "fields": [
            {"name": "title", "type": "string", "locale": "th"}
        ]
    }"#,
    );

    let mut coll2 = env.create_collection_json(coll_json.clone()).get();
    assert!(coll2.add(doc.dump()).ok());

    results = search!(coll2, "*", EMPTY, "title:=alpha-beta-gamma", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());

    results = search!(coll2, "*", EMPTY, "title:=alphabetagamma", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(0, results["found"].i());
}

#[test]
fn SearchThaiTextPreSegmentedQuery() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "th"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["ความเหลื่อมล้ำ", "Compound Word"]), // ความ, เหลื่อม, ล้ำ
        strs(&["การกระจายรายได้", "Doc A"]),
        strs(&["จารีย์", "Doc B"]),
        strs(&["Meiji", "Doc C"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(
        coll1,
        "เหลื่",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        1000,
        true,
        true
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "meji",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        1000,
        true,
        true
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!("3", results["hits"][0]["document"]["id"].s());

    results = search!(
        coll1,
        "ควม",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>",
        [1],
        1000,
        true,
        true
    )
    .get();

    assert_eq!(1, results["found"].i());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
}

#[test]
fn SearchAgainstThaiTextExactMatch() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "th"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut word_9bytes = ("น้ำ").to_string();
    let mut word_12bytes = ("น้ํา").to_string();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["ติดกับดักรายได้ปานกลาง", "Expected Result"]),
        strs(&["ข้อมูลรายคนหรือรายบริษัทในการเชื่อมโยงส่วนได้ส่วนเสีย", "Another Result"]),
        strs(&[word_9bytes.as_str(), "Another Result"]), // NKC normalization
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by(sort_field_const::text_match, "DESC"), sort_by("points", "DESC")];
    let mut results = search!(coll1, "รายได้", ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY).get();

    assert_eq!(2, results["found"].i());
    assert_eq!(2 as usize, results["hits"].size());

    assert_eq!("ติดกับดัก<mark>ราย</mark><mark>ได้</mark>ปานกลาง", results["hits"][0]["highlights"][0]["snippet"].s());

    assert_eq!(
        "ข้อมูล<mark>ราย</mark>คนหรือ<mark>ราย</mark>บริษัทในการเชื่อมโยงส่วน<mark>ได้</mark>ส่วนเสีย",
        results["hits"][1]["highlights"][0]["snippet"].s()
    );

    // check text index overflow regression with NFC normalization + highlighting

    results = search!(coll1, word_12bytes, ["title"], "", EMPTY, sort_fields, [2], 10, 1, FREQUENCY).get();
    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("<mark>น้ำ</mark>", results["hits"][0]["highlights"][0]["snippet"].s());
}

#[test]
fn SearchAgainstKoreanText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "ko"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> =
        vec![strs(&["경승지·산악·협곡", "Dustin Kensrue"]), strs(&["안녕은하철도999극장판", "Gord Downie"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "극장판", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("안녕은하철도999<mark>극장판</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    results = search!(coll1, "산악", ["title", "artist"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("경승지·<mark>산악</mark>·협곡", results["hits"][0]["highlights"][0]["snippet"].s());
}

#[test]
fn KoreanTextPrefixConsonant() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "ko"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["서울특별시 성북구", "Wrong Result"]),
        strs(&["서울특별시 중구 초동", "Wrong Result"]),
        strs(&["서울특별시 관악구", "Expected Result"]),
        strs(&["서울특별시 용산구 용산동", "Wrong Result"]),
        strs(&["서울특별시 동대문구 이문동", "Wrong Result"]),
        strs(&["서울특별시 서대문구 현저동", "Wrong Result"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by(sort_field_const::text_match, "DESC"), sort_by("points", "DESC")];

    // To ensure that NFKD works, we will test for both &#4352; (Hangul Choseong Kiyeok)
    let mut results = search!(
        coll1,
        "서울특별시 ᄀ",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10
    )
    .get();

    assert_eq!(6, results["found"].i());
    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // and &#12593; (Hangul Letter Kiyeok)
    results = search!(
        coll1,
        "서울특별시 ㄱ",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10
    )
    .get();

    assert_eq!(6, results["found"].i());
    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());

    // search for full word
    results = search!(
        coll1,
        "서울특별시 관",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10
    )
    .get();

    assert_eq!(6, results["found"].i());
    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
}

#[test]
fn KoreanTextPrefixVowel() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "ko"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![
        strs(&["서울특별시 강서구 공항동", "Wrong Result"]),
        strs(&["서울특별시 관악구", "Wrong Result"]),
        strs(&["서울특별시 강동구 고덕동", "Expected Result"]),
        strs(&["서울특별시 관악구 관악산나들길", "Wrong Result"]),
        strs(&["서울특별시 관악구 관악로", "Wrong Result"]),
        strs(&["서울특별시 관악구 과천대로", "Wrong Result"]),
    ];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut sort_fields: Vec<SortBy> = vec![sort_by(sort_field_const::text_match, "DESC"), sort_by("points", "DESC")];

    let mut results = search!(
        coll1,
        "서울특별시 고",
        ["title"],
        "",
        EMPTY,
        sort_fields,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        5,
        "",
        10
    )
    .get();

    assert_eq!(6, results["found"].i());
    assert_eq!(6 as usize, results["hits"].size());
    assert_eq!("2", results["hits"][0]["document"]["id"].s());
}

#[test]
fn SearchAgainstKoreanTextContainingEnglishChars() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![
        field!("title", field_types::STRING, false, false, true, "th"),
        field!("artist", field_types::STRING, false),
        field!("points", field_types::INT32, false),
    ];

    let coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut records: Vec<Vec<String>> = vec![strs(&["개혁 등의 영향으로 11%나 위축됐다", "Dustin Kensrue"])];

    for i in 0..records.size() {
        let mut doc = json!({});

        doc["id"] = json!((i).to_string());
        doc["title"] = json!(records[i][0]);
        doc["artist"] = json!(records[i][1]);
        doc["points"] = json!(i);

        assert!(coll1.add(doc.dump()).ok());
    }

    let mut results = search!(coll1, "위축됐다", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("개혁 등의 영향으로 11%나 <mark>위축됐다</mark>", results["hits"][0]["highlights"][0]["snippet"].s());

    results = search!(coll1, "11%", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY).get();

    assert_eq!(1, results["found"].i());
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
    assert_eq!("개혁 등의 영향으로 <mark>11</mark>%나 위축됐다", results["hits"][0]["highlights"][0]["snippet"].s());
}

#[test]
fn SearchCyrillicText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false, false, true, "sr")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!("Test Тест");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("TEST ТЕСТ");
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "тест", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    assert_eq!("<mark>TEST</mark> <mark>ТЕСТ</mark>", results["hits"][0]["highlights"][0]["snippet"].s());
    assert_eq!("<mark>Test</mark> <mark>Тест</mark>", results["hits"][1]["highlights"][0]["snippet"].s());

    // with typo

    results = search!(coll1, "тетст", ["title"], "", EMPTY, EMPTY, [1], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());

    assert_eq!("<mark>TEST</mark> <mark>ТЕСТ</mark>", results["hits"][0]["highlights"][0]["snippet"].s());
    assert_eq!("<mark>Test</mark> <mark>Тест</mark>", results["hits"][1]["highlights"][0]["snippet"].s());

    env.drop_collection("coll1");
}

#[test]
fn SearchCyrillicTextWithDefaultLocale() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, false, false, true, "")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!("Test Тест");
    assert!(coll1.add(doc.dump()).ok());

    doc["title"] = json!("TEST ТЕСТ");
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "тетст", ["title"], "", EMPTY, EMPTY, [1], 10, 1, FREQUENCY, [false]).get();

    assert_eq!(0 as usize, results["hits"].size());
    env.drop_collection("coll1");
}

#[test]
fn SearchCyrillicTextWithDropTokens() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // this test ensures that even when tokens are dropped, the eventual text is highlighted on all query tokens
    let mut fields: Vec<F> = vec![
        field!("description", field_types::STRING, false, false, true, "sr"),
        field!("points", field_types::INT32, false, false, true, "sr"),
    ];

    let mut coll1 = env.create_collection("coll1", 1, &fields, "points").get();

    let mut doc1 = json!({});
    doc1["id"] = json!("0");
    doc1["description"] = json!(
        "HPE Aruba AP575 802.11ax Wireless Access Point - TAA Compliant - 2.40 GHz, 5 GHz - MIMO Technology - 1 x Network (RJ-45) - Gigabit Ethernet - Bluetooth 5"
    );
    doc1["points"] = json!(100);

    assert!(coll1.add(doc1.dump()).ok());

    let mut results = search!(
        coll1,
        "HPE Aruba AP575 Technology Gigabit Bluetooth 5",
        ["description"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "description",
        40,
        EMPTY,
        EMPTY,
        EMPTY,
        0,
        "<mark>",
        "</mark>"
    )
    .get();

    assert_eq!(1 as usize, results["hits"][0]["highlights"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());

    assert_eq!(
        "<mark>HPE</mark> <mark>Aruba</mark> <mark>AP575</mark> 802.11ax Wireless Access Point - TAA Compliant - 2.40 GHz, <mark>5</mark> GHz - MIMO <mark>Technology</mark> - 1 x Network (RJ-45) - <mark>Gigabit</mark> Ethernet - <mark>Bluetooth</mark> <mark>5</mark>",
        results["hits"][0]["highlights"][0]["value"].s()
    );

    env.drop_collection("coll1");
}

#[test]
fn SearchAndFacetSearchForGreekText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, true, false, true, "el")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!("Εμφάνιση κάθε μέρα.");
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "Εμφάν",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        30,
        4,
        "title"
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("<mark>Εμφάν</mark>ιση κάθε μέρα.", results["hits"][0]["highlights"][0]["snippet"].s());
    assert_eq!("<mark>Εμφάν</mark>ιση κάθε μέρα.", results["hits"][0]["highlights"][0]["value"].s());

    // with typo
    results = search!(coll1, "Εμφάιση", ["title"], "", EMPTY, EMPTY, [1], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("<mark>Εμφάνιση</mark> κάθε μέρα.", results["hits"][0]["highlights"][0]["snippet"].s());

    // facet search with prefix

    results = search!(
        coll1,
        "*",
        ["title"],
        "",
        ["title"],
        EMPTY,
        [1],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "title: Εμφάν"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("<mark>Εμφάν</mark>ιση κάθε μέρα.", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    // facet search with prefix typo

    results = search!(
        coll1,
        "*",
        ["title"],
        "",
        ["title"],
        EMPTY,
        [1],
        10,
        1,
        FREQUENCY,
        [false],
        Index::DROP_TOKENS_THRESHOLD,
        EMPTY,
        EMPTY,
        10,
        "title: Εμφάνση"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(1 as usize, results["facet_counts"].size());
    assert_eq!(1 as usize, results["facet_counts"][0]["counts"].size());
    assert_eq!("<mark>Εμφάνισ</mark>η κάθε μέρα.", results["facet_counts"][0]["counts"][0]["highlighted"].s());

    env.drop_collection("coll1");
}

#[test]
fn SearchOnCyrillicTextWithSpecialCharacters() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, true, false, true, "ru")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!(
        "«Сирый», «несчастный», «никчёмный» — принятое особ, сейчас, впрочем, оттенок скромности. Посыл, среди которых отсутствие мобильного страшн"
    );

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "отсутствие",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [0],
        10,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "",
        10,
        4,
        "title"
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(
        "скромности. Посыл, среди которых <mark>отсутствие</mark> мобильного страшн",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );
    assert_eq!(
        "«Сирый», «несчастный», «никчёмный» — принятое особ, сейчас, впрочем, оттенок скромности. Посыл, среди которых <mark>отсутствие</mark> мобильного страшн",
        results["hits"][0]["highlights"][0]["value"].s()
    );

    results = search!(coll1, "принятое", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(
        "«Сирый», «несчастный», «никчёмный» — <mark>принятое</mark> особ, сейчас, впрочем, оттенок скромности. Посыл, среди которых отсутствие мобильного страшн",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["title"],
        EMPTY,
        [0],
        0,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "title: отсутствие"
    )
    .get();

    assert_eq!(
        "«Сирый», «несчастный», «никчёмный» — принятое особ, сейчас, впрочем, оттенок скромности. Посыл, среди которых <mark>отсутствие</mark> мобильного страшн",
        results["facet_counts"][0]["counts"][0]["highlighted"].s()
    );

    results = search!(
        coll1,
        "*",
        EMPTY,
        "",
        ["title"],
        EMPTY,
        [0],
        0,
        1,
        FREQUENCY,
        [true],
        10,
        EMPTY,
        EMPTY,
        10,
        "title: отсутст"
    )
    .get();

    assert_eq!(
        "«Сирый», «несчастный», «никчёмный» — принятое особ, сейчас, впрочем, оттенок скромности. Посыл, среди которых <mark>отсутст</mark>вие мобильного страшн",
        results["facet_counts"][0]["counts"][0]["highlighted"].s()
    );

    env.drop_collection("coll1");
}

#[test]
fn SearchOnCyrillicLargeText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, true, false, true, "ru")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!(
        "Петр Великий, царь России, в начале 18 века санкционировал использование западных буквенных форм (ru). Со временем они были в значительной степени приняты на других языках, использующих этот сценарий. Таким образом, в отличие от большинства современных греческих шрифтов, которые сохранили свой собственный набор принципов дизайна для строчных букв (таких как размещение засечек, форма концов штриха и правила толщины штриха, хотя греческие заглавные буквы действительно используют латинский дизайн принципы) современные кириллические шрифты во многом такие же, как современные латинские шрифты того же семейства. Развитие некоторых кириллических компьютерных шрифтов из латинских также способствовало визуальной латинизации кириллического шрифта."
    );

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "Великий", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [true]).get();
    assert_eq!("Петр <mark>Великий</mark>, царь России, в начале", results["hits"][0]["highlights"][0]["snippet"].s());
}

#[test]
fn SearchOnJapaneseLargeText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, true, false, true, "ja")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["title"] = json!(
        "王獣を倒すと入手した折れた角。追放された後、この世に存在すべきではないもの。\n獣域ウルブズの中で帝王と呼ばれていても、魔獣たちの系譜では、その兄たちの万分の一にも満たないだろう。\n「黄金」が無数の獣域ウルブズを捨て紙のように圧縮して偶然にできた異形の魔獣。その角には、黒いウルブズを命じて自分のために空間を溶かす権威が秘めている。"
    );

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "王獣を", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(
        "<mark>王</mark><mark>獣</mark><mark>を</mark><mark>倒す</mark>と入手した折",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );

    results = search!(coll1, "業果材", ["title"], "", EMPTY, EMPTY, [0], 10, 1, FREQUENCY, [false]).get();
    assert_eq!(
        "に空間を溶かす<mark>権威</mark><mark>が</mark><mark>秘</mark>めている。",
        results["hits"][0]["highlights"][0]["snippet"].s()
    );
}

#[test]
fn SearchOnArabicText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, true, false, true, "")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut data = ("جهينة").to_string();
    let mut q = ("جوهينة").to_string();

    let mut dchars = data;
    let mut qchars = q;

    let mut doc = json!({});
    doc["title"] = json!("جهينة");

    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "جوهينة", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true]).get();
    assert_eq!("<mark>جهينة</mark>", results["hits"][0]["highlights"][0]["snippet"].s());
}

#[test]
fn SearchOnArabicTextWithTypo() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, true, false, true, "")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();
    let mut q = ("دوني").to_string();
    let mut title1 = ("سوني").to_string();
    let mut title2 = ("داوني").to_string();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("ينوس");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("ينواد");
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "ينود",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [false],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "",
        10
    )
    .get();
    assert_eq!(2 as usize, results["hits"].size());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
    assert_eq!("0", results["hits"][1]["document"]["id"].s());
}

#[test]
fn SearchOnBulgarianText() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, true, false, true, "bg")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();
    let mut title1 = ("Сърце от любов").to_string();
    let mut title2 = ("Съблезъб тигър").to_string();
    let mut title3 = ("Сърна").to_string();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!(title1);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!(title2);
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("2");
    doc["title"] = json!(title3);
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "Сърце",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        1,
        EMPTY,
        EMPTY,
        10,
        "",
        5,
        5,
        "",
        10
    )
    .get();

    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!("0", results["hits"][0]["document"]["id"].s());
}

#[test]
fn HighlightOfAllQueryTokensShouldConsiderUnicodePoints() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    // For perfomance reasons, we highlight all query tokens in a text only on smaller text
    // Here, "small" threshold must be defined using unicode points and not raw string size.
    let mut fields: Vec<F> = vec![field!("title", field_types::STRING, true, false, true, "")];
    let mut coll1 = env.create_collection("coll1", 1, &fields, "").get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!(
        "رجلا منهم اجتهد اربعين ليله ثم دعا فلم يستجب له فاتي عيسي ابن مريم عليه السلام يشكو اليه ما هو فيه ويساله الدعاء له فتطهر عيسي وصلي ثم"
    );
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(
        coll1,
        "لة ثم دعا فلم يستجب له فأتى عيسى ابن مريم عليه السلام يشكو إل",
        ["title"],
        "",
        EMPTY,
        EMPTY,
        [2],
        10,
        1,
        FREQUENCY,
        [true],
        1
    )
    .get();
    assert_eq!(1 as usize, results["hits"].size());
    assert_eq!(17 as usize, results["hits"][0]["highlights"][0]["matched_tokens"].size());
}

#[test]
fn SearchInGermanLocaleShouldBeTypoTolerant() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_json = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "title_de", "type": "string", "locale": "de"}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(coll_json.clone()).get();

    let mut doc = json!({});
    doc["title_de"] = json!("mülltonne");
    doc["title_en"] = json!("trash bin");
    assert!(coll1.add(doc.dump()).ok());

    let mut results =
        search!(coll1, "mulltonne", ["title_de"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();

    assert_eq!(1, results["found"].i());
}

#[test]
fn ExcludeQueryWithPt() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_json = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "title", "type": "string", "locale": "pt"}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(coll_json.clone()).get();

    let mut doc = json!({});
    doc["id"] = json!("0");
    doc["title"] = json!("nescau em pó tabela nutricional");
    assert!(coll1.add(doc.dump()).ok());

    doc["id"] = json!("1");
    doc["title"] = json!("nescau tabela nutricional");
    assert!(coll1.add(doc.dump()).ok());

    let mut results = search!(coll1, "nescau -pó", ["title"], "", EMPTY, EMPTY, [2], 10, 1, FREQUENCY, [true], 1).get();
    assert_eq!(1, results["found"].i());
    assert_eq!("1", results["hits"][0]["document"]["id"].s());
}

#[test]
fn HandleSpecialCharsInThai() {
    let env = Env::new();
    let mut query_fields: Vec<String> = vec![];
    let mut sort_fields: Vec<SortBy> = vec![];

    let mut coll_json = parse(
        r#"{
            "name": "coll1",
            "fields": [
                {"name": "title_th", "type": "string", "locale": "th"},
                {"name": "sku", "type": "string"}
            ]
        }"#,
    );

    let mut coll1 = env.create_collection_json(coll_json.clone()).get();

    let mut doc = json!({});
    doc["title_th"] = json!("สวัสดี");
    doc["sku"] = json!("12345_");
    assert!(coll1.add(doc.dump()).ok());

    // query string is parsed using the locale of the first field in the query_by list
    let mut results =
        search!(coll1, "12345_", ["title_th", "sku"], "", EMPTY, EMPTY, [2, 0], 10, 1, FREQUENCY, [true, false], 1)
            .get();

    assert_eq!(1, results["found"].i());
}
