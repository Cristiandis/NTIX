use std::cmp::Ordering;

use regex::Regex;

pub fn is_pattern(version: &str) -> bool {
    version.contains('*')
}

fn pattern_prefix(pattern: &str) -> Option<&str> {
    pattern
        .strip_suffix('*')
        .filter(|prefix| !prefix.is_empty() && !prefix.contains('*'))
}

pub fn is_valid_pattern(version: &str) -> bool {
    pattern_prefix(version).is_some_and(|prefix| {
        prefix
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
    })
}

fn pattern_regex(prefix: &str) -> Regex {
    match prefix.strip_suffix('.').filter(|base| !base.is_empty()) {
        Some(base) => Regex::new(&format!(r"(?i)^{}(\.|$)", regex::escape(base))).unwrap(),
        None => Regex::new(&format!(r"(?i)^{}", regex::escape(prefix))).unwrap(),
    }
}

pub fn version_matches(pattern: &str, version: &str) -> bool {
    match pattern_prefix(pattern) {
        Some(prefix) => pattern_regex(prefix).is_match(version),
        None => version.eq_ignore_ascii_case(pattern),
    }
}

pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let parts = |version: &str| -> Vec<u64> {
        version
            .split('.')
            .map(|part| {
                part.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
                    .parse()
                    .unwrap_or(0)
            })
            .collect()
    };
    parts(a).iter().cmp(parts(b).iter())
}

pub fn latest_matching<'a>(versions: &'a [String], pattern: &str) -> Option<&'a String> {
    let regex = pattern_prefix(pattern).map(pattern_regex);
    versions
        .iter()
        .filter(|version| match &regex {
            Some(regex) => regex.is_match(version),
            None => version.eq_ignore_ascii_case(pattern),
        })
        .max_by(|a, b| compare_versions(a, b))
}
