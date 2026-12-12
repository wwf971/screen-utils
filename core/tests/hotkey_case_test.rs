//! The keys of the keyboard maps read by the core as the page reads them (fixture/hotkey-case.json,
//! the same cases as app/frontend/tests/hotkey.test.mjs holds react-doc's module to).

use scap::hotkey::key_parse;
use serde_json::Value;

#[test]
fn every_case_is_read_as_the_page_reads_it() {
    let cases: Value = serde_json::from_str(include_str!("fixture/hotkey-case.json")).unwrap();
    for case in cases["caseList"].as_array().unwrap() {
        let key = case["key"].as_str().unwrap();
        let read = key_parse(key, case["isMac"].as_bool().unwrap_or(false)).ok().map(|(_, text)| text);
        assert_eq!(read.as_deref(), case["text"].as_str(), "{key:?}");
    }
}
