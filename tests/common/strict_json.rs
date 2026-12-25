//! Compare a historical HTML byte lock with the intentional JSON escape change.
pub fn assert_legacy_page(actual: &str, baseline: &str) {
    let mut expected = baseline.to_owned();
    for id in ["docli-data", "docli-search", "docli-site"] {
        let marker = format!("<script id=\"{id}\" type=\"application/json\">");
        let Some(start) = expected.find(&marker).map(|n| n + marker.len()) else {
            continue;
        };
        let end = start + expected[start..].find("</script>").unwrap();
        let actual_start = actual.find(&marker).expect("generated JSON script") + marker.len();
        let actual_end = actual_start + actual[actual_start..].find("</script>").unwrap();
        let old_value: serde_json::Value = serde_json::from_str(&expected[start..end]).unwrap();
        let new_value: serde_json::Value =
            serde_json::from_str(&actual[actual_start..actual_end]).unwrap();
        assert_eq!(old_value, new_value, "{id} JSON value changed");
        let strict = expected[start..end]
            .replace("<\\/", "</")
            .replace('<', "\\u003c")
            .replace('>', "\\u003e")
            .replace('&', "\\u0026")
            .replace('\u{2028}', "\\u2028")
            .replace('\u{2029}', "\\u2029");
        expected.replace_range(start..end, &strict);
    }
    assert_eq!(actual, expected, "only embedded JSON escaping may change");
}
