//! The JSON parser against v31's own answers: `fixtures/parse-v31.jsonl` holds bodies sent as one import line to a
//! 31.0.rc25 server, with the text after "Bad JSON: " of its answer (nlohmann 3.11.2's `what()`), or null where it
//! parsed the line (a document, or a value that is not one). Each body is hex, so ill-formed UTF-8 stays as sent;
//! v31 leaves it out of a write request's body before parsing (`http_req::to_json`), and so does this test.

use serde_json::Value;

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

#[test]
fn parse_errors_are_v31s_word_for_word() {
    let mut checked = 0;
    let mut wrong = Vec::new();
    for line in include_str!("fixtures/parse-v31.jsonl").lines().filter(|l| !l.trim().is_empty()) {
        let row: Value = serde_json::from_str(line).expect("fixture line");
        let body = unhex(row["body_hex"].as_str().expect("body_hex"));
        let expected = row["what"].as_str().map(str::to_string);
        let got = ts_json::nl::error(ts_json::nl::drop_invalid_utf8(&body).as_bytes());
        if got != expected {
            wrong.push(format!("{:?}\n  v31:  {expected:?}\n  here: {got:?}", String::from_utf8_lossy(&body)));
        }
        checked += 1;
    }
    assert!(checked >= 60, "fixture has {checked} rows");
    assert!(wrong.is_empty(), "{} of {checked} differ:\n{}", wrong.len(), wrong.join("\n"));
}
