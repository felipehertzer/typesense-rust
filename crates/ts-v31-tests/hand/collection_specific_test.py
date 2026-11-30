"""Hand edits of the collection_specific_test draft: (test, old, new), or (test, None, port) for a whole test."""
import re


def _map_arg(m):
    pairs = re.findall(r'\{\s*("(?:[^"\\]|\\.)*")\s*,\s*("(?:[^"\\]|\\.)*")\s*\}', m.group(2))
    return f"{m.group(1)}(&env, params(&[" + ", ".join(f"({k}, {v})" for k, v in pairs) + "]))"


# The fixture's helpers take the test's `env`; their map argument is a `params(…)`.
CPP_RULES = [
    (r"\b(setupPhraseFilterCollection|setupInfixFilterCollection)\(\)", r"\1(&env)"),
    (r"\b(searchPhraseWithEmptyFilter|searchInfix)\(\s*\{((?:\s*\{[^{}]*\}\s*,?)*)\s*\}\s*\)", _map_arg),
]

EDITS = [
    # `[&]` lambdas that change the captured `params`, map iterators: ported by hand.
    ("PhraseConjunctionScoresSurviveShrinkingIntersection", None, r"""
#[test]
fn PhraseConjunctionScoresSurviveShrinkingIntersection() {
    let env = Env::new();
    let created = env.create_collection_json(parse(r#"{"name":"phrase_score_shrink","fields":[
        {"name":"title","type":"string"}, {"name":"description","type":"string"}]}"#));
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    for doc in [
        r#"{"id":"1","title":"alpha beta","description":"gamma delta epsilon zeta"}"#,
        r#"{"id":"2","title":"alpha beta gamma delta","description":"nothing"}"#,
        r#"{"id":"3","title":"epsilon zeta","description":"gamma delta"}"#,
        r#"{"id":"4","title":"nothing","description":"alpha beta gamma delta epsilon zeta"}"#,
        r#"{"id":"5","title":"alpha beta epsilon zeta","description":"gamma delta"}"#,
    ] {
        assert!(collection.add(doc).ok());
    }
    let search = |q: &str| {
        phrase_search(&env, &params(&[("collection", "phrase_score_shrink"), ("q", q), ("query_by", "title,description"),
            ("query_by_weights", "10,2"), ("num_typos", "0"), ("prefix", "false"), ("drop_tokens_threshold", "0"),
            ("typo_tokens_threshold", "0")]))
    };
    let two = search("\"alpha beta\" \"gamma delta\"");
    let three = search("\"alpha beta\" \"gamma delta\" \"epsilon zeta\"");
    assert_eq!(4, two["found"].i());
    assert_eq!(3, three["found"].i());
    let (two_scores, three_scores) = (phrase_scores(&two), phrase_scores(&three));
    assert_eq!(set(&["1", "4", "5"]), three_scores.keys().cloned().collect());
    for (id, score) in &three_scores {
        assert_eq!(two_scores[id], *score);
    }
    assert!(three_scores["1"] > three_scores["4"]);
    assert!(three_scores["5"] > three_scores["4"]);
}
"""),
    ("PhraseConjunctionSingleFieldScoreBoundary", None, r"""
#[test]
fn PhraseConjunctionSingleFieldScoreBoundary() {
    let env = Env::new();
    let created = env.create_collection_json(parse(r#"{"name":"phrase_single_boundary","fields":[{"name":"title","type":"string"}]}"#));
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    for i in 0..=20000 {
        let title = if i == 0 { "alpha unique" } else if i >= 9999 { "alpha beta" } else { "alpha" };
        assert!(collection.add(json!({"id": i.to_string(), "title": title}).dump()).ok());
    }
    let mut p = params(&[("collection", "phrase_single_boundary"), ("query_by", "title"), ("num_typos", "0"),
        ("prefix", "false"), ("drop_tokens_threshold", "0"), ("typo_tokens_threshold", "0"),
        ("filter_by", "id:=[9999,10000,19998,19999,20000]")]);
    let mut search = |p: &mut BTreeMap<String, String>, q: &str| {
        p.insert("q".into(), q.into());
        phrase_search(&env, p)
    };
    let alpha = search(&mut p, "\"alpha\"");
    let beta = search(&mut p, "\"beta\"");
    let both = search(&mut p, "\"alpha\" \"beta\"");
    let reversed = search(&mut p, "\"beta\" \"alpha\"");
    let (alpha_scores, beta_scores, both_scores) = (phrase_scores(&alpha), phrase_scores(&beta), phrase_scores(&both));
    assert_eq!(5, alpha_scores.len());
    assert_eq!(5, beta_scores.len());
    assert_eq!(5, both_scores.len());
    assert!(alpha_scores["9999"] > 0);
    assert_eq!(0, alpha_scores["10000"]);
    assert!(beta_scores["19998"] > 0);
    assert_eq!(0, beta_scores["19999"]);
    assert_eq!(beta_scores, both_scores);
    assert_eq!(both_scores, phrase_scores(&reversed));
    p.insert("filter_by".into(), "id:=0".into());
    let unique = search(&mut p, "\"unique\"");
    assert_eq!(1, unique["found"].i());
    assert!(unique["hits"][0]["text_match"].i() > 0);
    assert_eq!(0, search(&mut p, "\"unique\" \"absent\"")["found"].i());
}
"""),
    ("PhraseConjunctionPrefilterPreservesScoringCap", None, r"""
#[test]
fn PhraseConjunctionPrefilterPreservesScoringCap() {
    let env = Env::new();
    let created = env.create_collection_json(parse(r#"{"name":"phrase_prefilter_cap","fields":[
        {"name":"title","type":"string"}, {"name":"description","type":"string"}]}"#));
    assert!(created.ok(), "{}", created.error());
    let collection = created.get();
    for i in 0..=10000 {
        let doc = json!({"id": i.to_string(), "title": "beta", "description": if i == 0 || i == 10000 { "alpha" } else { "filler" }});
        assert!(collection.add(doc.dump()).ok());
    }
    let mut p = params(&[("collection", "phrase_prefilter_cap"), ("q", "\"alpha\" \"beta\""), ("query_by", "title,description"),
        ("query_by_weights", "10,2"), ("num_typos", "0"), ("prefix", "false"), ("drop_tokens_threshold", "0"),
        ("typo_tokens_threshold", "0")]);
    let json = phrase_search(&env, &p);
    assert_eq!(2, json["found"].i());
    let scores = phrase_scores(&json);
    assert_eq!(2, scores.len());
    assert!(scores["0"] > scores["10000"]);
    assert!(scores["10000"] > 0);
    p.insert("filter_by".into(), "id:=[0,10000]".into());
    let mut control_scores = |query: &str| {
        p.insert("q".into(), query.into());
        let control = phrase_search(&env, &p);
        assert_eq!(2, control["found"].i());
        phrase_scores(&control)
    };
    let alpha_scores = control_scores("\"alpha\"");
    let beta_scores = control_scores("\"beta\"");
    assert_eq!(2, alpha_scores.len());
    assert_eq!(2, beta_scores.len());
    assert_eq!(alpha_scores["10000"], scores["10000"]);
    assert_eq!(beta_scores["0"], scores["0"]);
}
"""),
]

BLOCKED = {
}
for _why, _tests in BLOCKED.items():
    for _t in _tests:
        EDITS.append((_t, f"#[test]\nfn {_t}() {{", f"#[test]\n#[ignore = \"blocked: {_why}\"]\nfn {_t}() {{"))


EDITS += [
    ("DeleteOverridesOnDiskDuringCollDropAndSynonymsShouldBeSaved", None, r"""
#[test]
fn DeleteOverridesOnDiskDuringCollDropAndSynonymsShouldBeSaved() {
    let env = Env::new();
    // The fixture's sets (`setupCollection`).
    env.synonym_manager().add_synonym_index("index", env.synonym_index("index"));
    env.curation_manager().add_curation_index("index", env.curation_index("index"));
    let fields = vec![field!("title", field_types::STRING, false), field!("points", field_types::INT32, false)];
    for i in 0..=10 {
        let coll_name = format!("coll{i}");
        env.drop_collection(&coll_name);
        assert!(env.create_collection(&coll_name, 1, &fields, "points").ok());
    }

    let mut curation_json = json!({"id": "exclude-rule", "rule": {"query": "of", "match": curation_t::MATCH_EXACT}});
    curation_json["excludes"] = json!([{"id": "4"}, {"id": "11"}]);
    let mut curation = curation_t::default();
    curation_t::parse(&curation_json, "", &mut curation);
    env.curation_manager().upsert_curation_item("index", &curation_json);

    // add synonym
    env.synonym_manager().upsert_synonym_item("index", json!({"id": "ipod-synonyms", "synonyms": ["ipod", "i pod", "pod"]}));

    env.drop_collection("coll1");

    // curations should have been deleted from the store (`CurationIndex::OLD_COLLECTION_OVERRIDE_PREFIX`)
    let mut stored_values: Vec<String> = Vec::new();
    env.store_scan_fill("$CO", &mut stored_values);
    assert!(stored_values.is_empty());

    // synonyms should not be deleted from the store (`SynonymIndex::COLLECTION_SYNONYM_PREFIX`)
    env.store_scan_fill("$NCY", &mut stored_values);
    assert!(!stored_values.is_empty());

    let get_op = env.synonym_manager().get_synonym_index("index");
    assert!(get_op.ok());
    assert_eq!(1, get_op.get().list(0, 0).unwrap().len());
}
"""),
]
