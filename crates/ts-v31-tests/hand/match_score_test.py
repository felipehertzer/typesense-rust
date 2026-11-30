"""Hand edits of the match_score_test draft."""
EDITS = []

def _port(name, body, attrs=""):
    EDITS.append((name, None, "#[test]\n" + attrs + "fn " + name + "() {\n" + body.strip("\n") + "\n}\n"))

_port("TokenOffsetsExceedWindowSize", r'''
    let token_positions: Vec<TokenPositions> = (0..12).map(|_| tp(false, &[1])).collect();
    let this_match = m(&token_positions, true, false);
    assert_eq!(WINDOW_SIZE, this_match.words_present as usize);
''')

_port("MatchScoreV2", r'''
    let mut token_offsets = vec![tp(false, &[25]), tp(false, &[26]), tp(false, &[11, 18, 24, 60]), tp(false, &[14, 27, 63])];
    let mut mt = m(&token_offsets, true, false);
    assert_eq!(4, mt.words_present);
    assert_eq!(3, mt.distance);
    assert!(!has_phrase_match(&token_offsets));
    assert_eq!(vec![25, 26, 24, 27], mt.window);
    // without populate window
    mt = m(&token_offsets, false, false);
    assert_eq!(4, mt.words_present);
    assert_eq!(3, mt.distance);
    assert_eq!(0, mt.window.len());

    token_offsets = vec![tp(false, &[38, 50, 170, 187, 195, 222]), tp(true, &[39, 140, 171, 189, 223]), tp(false, &[169, 180])];
    mt = m(&token_offsets, true, true);
    assert_eq!(3, mt.words_present);
    assert_eq!(2, mt.distance);
    assert_eq!(0, mt.exact_match);
    assert!(!has_phrase_match(&token_offsets));
    assert_eq!(vec![170, 171, 169], mt.window);

    token_offsets = vec![tp(false, &[38, 50, 187, 195, 201]), tp(false, &[120, 167, 171, 223]), tp(true, &[240, 250])];
    mt = m(&token_offsets, true, false);
    assert_eq!(1, mt.words_present);
    assert_eq!(0, mt.distance);
    assert_eq!(0, mt.exact_match);
    assert!(!has_phrase_match(&token_offsets));
    assert_eq!(vec![38, MAX_DISPLACEMENT, MAX_DISPLACEMENT], mt.window);
    // without populate window
    mt = m(&token_offsets, false, false);
    assert_eq!(1, mt.words_present);
    assert_eq!(0, mt.distance);
    assert_eq!(0, mt.window.len());
    assert_eq!(0, mt.exact_match);

    // exact match
    token_offsets = vec![tp(false, &[0]), tp(true, &[2]), tp(false, &[1])];
    mt = m(&token_offsets, true, true);
    assert_eq!(3, mt.words_present);
    assert_eq!(2, mt.distance);
    assert_eq!(1, mt.exact_match);
    assert!(!has_phrase_match(&token_offsets));
    mt = m(&token_offsets, true, false);
    assert_eq!(3, mt.words_present);
    assert_eq!(2, mt.distance);
    assert_eq!(0, mt.exact_match);
    assert!(!has_phrase_match(&token_offsets));

    token_offsets = vec![tp(false, &[1]), tp(false, &[2]), tp(true, &[3])];
    mt = m(&token_offsets, true, true);
    assert_eq!(0, mt.exact_match);
    assert!(has_phrase_match(&token_offsets));

    token_offsets = vec![tp(false, &[0]), tp(false, &[1]), tp(false, &[2])];
    mt = m(&token_offsets, true, true);
    assert_eq!(0, mt.exact_match);
    assert!(has_phrase_match(&token_offsets));

    token_offsets = vec![tp(false, &[74]), tp(false, &[75]), tp(false, &[3, 42])];
    mt = m(&token_offsets, true, true);
    assert_eq!(vec![74, 75, MAX_DISPLACEMENT], mt.window);

    // check phrase match
    token_offsets = vec![tp(false, &[38, 50, 187, 195, 201]), tp(false, &[120, 167, 171, 196]), tp(true, &[197, 250])];
    assert!(has_phrase_match(&token_offsets));
    token_offsets = vec![tp(false, &[120, 167, 171, 196]), tp(false, &[38, 50, 187, 195, 201]), tp(true, &[197, 250])];
    assert!(!has_phrase_match(&token_offsets));
''')

_port("MatchScoreWithOffsetWrapAround", r'''
    // v31's `external/token_offsets/file/token_offsets.txt` (a gist its build downloads, sha256 55c1c510…):
    // `TS_V31_TOKEN_OFFSETS`, else `token_offsets.txt` in the test models dir.
    let path = std::env::var("TS_V31_TOKEN_OFFSETS").unwrap_or_else(|_| format!("{}/token_offsets.txt", ts_v31_tests::test_models_dir()));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut token_offsets: Vec<TokenPositions> = Vec::new();
    for line in text.lines() {
        if line == "last_token:" {
            token_offsets.push(tp(false, &[]));
        } else {
            token_offsets.last_mut().unwrap().positions.push(line.trim().parse::<u16>().unwrap());
        }
    }
    assert!(!has_phrase_match(&token_offsets));
    let mt = m(&token_offsets, true, true);
    assert_eq!(2, mt.words_present);
    assert_eq!(2, mt.distance);
    assert_eq!(2, mt.window.len());
    assert_eq!(4062, mt.window[0]);
    assert_eq!(4060, mt.window[1]);
''')
