use std::{collections::HashMap, io, sync::LazyLock};

use regex::Regex;

use crate::package_manager::command_runner::CommandRunner;

static SAFE_FEATURE_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]*$").unwrap());

/// Feature names end up inside a PowerShell command string, so they must be
/// injection-free.
pub fn validate_feature_name(name: &str) -> Result<(), Box<dyn std::error::Error>> {
    if name.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Windows feature name cannot be empty",
        )
        .into());
    }

    if !SAFE_FEATURE_NAME.is_match(name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Windows feature name contains invalid characters: {name}"),
        )
        .into());
    }

    Ok(())
}

pub fn build_get_feature_states() -> String {
    r#"powershell.exe -NoProfile -NonInteractive -Command "Get-WindowsOptionalFeature -Online | ForEach-Object { $_.FeatureName + '|' + $_.State }""#
        .to_string()
}

pub fn build_enable_feature(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    validate_feature_name(name)?;
    Ok(format!(
        "powershell.exe -NoProfile -NonInteractive -Command \"Enable-WindowsOptionalFeature -Online -FeatureName '{name}' -All -NoRestart\""
    ))
}

pub fn build_disable_feature(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    validate_feature_name(name)?;
    Ok(format!(
        "powershell.exe -NoProfile -NonInteractive -Command \"Disable-WindowsOptionalFeature -Online -FeatureName '{name}' -NoRestart\""
    ))
}

/// Parses `FeatureName|State` lines from `Get-WindowsOptionalFeature -Online`.
/// Keys are lowercase feature names; values are true when enabled.
pub fn parse_feature_states(output: &str) -> HashMap<String, bool> {
    let mut states = HashMap::new();
    for line in output.lines() {
        let Some((name, state)) = line.trim().split_once('|') else {
            continue;
        };
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        let state = state.trim().to_ascii_lowercase();
        if state.is_empty() {
            continue;
        }
        let enabled = state == "enabled" || state == "enablepending";
        states.insert(name.to_ascii_lowercase(), enabled);
    }
    states
}

pub async fn get_feature_states(
    runner: &dyn CommandRunner,
) -> Result<HashMap<String, bool>, String> {
    let output = runner.run_output(&build_get_feature_states(), true).await;
    let states = parse_feature_states(&output);
    if states.is_empty() {
        return Err(
            "Could not read Windows optional features (run as administrator?).".to_string(),
        );
    }
    Ok(states)
}
