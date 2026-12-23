use ntix_rs::models::version_pattern::{
    compare_versions, is_pattern, is_valid_pattern, latest_matching, version_matches,
};

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn pattern_detection_and_validation() {
    assert!(is_pattern("18.*"));
    assert!(is_pattern("YY*"));
    assert!(!is_pattern("18.0.0"));
    for valid in ["18.*", "18.0.*", "2022.1-beta.*", "18.x.*", "YY*", "2401*"] {
        assert!(is_valid_pattern(valid), "should accept {valid}");
    }
    for invalid in ["*", "18**", "18.*.*", "", "18. .*", "18 .*"] {
        assert!(!is_valid_pattern(invalid), "should reject {invalid:?}");
    }
}

#[test]
fn version_matches_prefix_and_exact() {
    assert!(version_matches("18.*", "18.0.0"));
    assert!(version_matches("18.*", "18.5.2"));
    assert!(!version_matches("18.*", "19.0.0"));
    assert!(!version_matches("18.*", "180.0.0"));
    assert!(version_matches("18.0.*", "18.0.3"));
    assert!(version_matches("18.0.*", "18.0"));
    assert!(!version_matches("18.0.*", "18.1.0"));
    assert!(version_matches("1.0", "1.0"));
    assert!(!version_matches("1.0", "1.0.1"));
    assert!(version_matches("18*", "18.0.0"));
    assert!(version_matches("YY*", "YY240131"));
    assert!(!version_matches("YY*", "XX240131"));
    assert!(!version_matches("YYZZ**", "YYZZ"));
}

#[test]
fn compare_versions_is_numeric() {
    assert!(compare_versions("18.0.10", "18.0.9").is_gt());
    assert!(compare_versions("18.0", "18.0.0").is_lt());
    assert!(compare_versions("18.2.0", "18.2.0").is_eq());
}

#[test]
fn latest_matching_picks_highest_match() {
    let versions = strings(&["19.1.0", "18.0.3", "18.2.5", "17.9.0", "18.0.0"]);
    assert_eq!(
        latest_matching(&versions, "18.*").map(String::as_str),
        Some("18.2.5")
    );
    assert_eq!(
        latest_matching(&versions, "18.0.*").map(String::as_str),
        Some("18.0.3")
    );
    assert_eq!(latest_matching(&versions, "20.*"), None);
    let dates = strings(&["240101", "240131", "250101"]);
    assert_eq!(
        latest_matching(&dates, "24*").map(String::as_str),
        Some("240131")
    );
}
