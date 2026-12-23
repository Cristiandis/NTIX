use std::collections::HashMap;

use regex::Regex;

use crate::models::installed_packages::UpgradeInfo;
use crate::models::version_pattern;
use crate::package_manager::command_builder;
use crate::package_manager::command_runner::{CommandRunner, command_produces_output};

pub async fn is_installed(runner: &dyn CommandRunner) -> bool {
    command_produces_output(runner, &command_builder::build_choco_version()).await
}

pub async fn get_installed_packages(
    runner: &dyn CommandRunner,
) -> Result<HashMap<String, String>, Box<dyn std::error::Error + Send + Sync>> {
    let mut result = HashMap::new();
    let output = runner
        .run_output(&command_builder::build_choco_list_installed(), true)
        .await;
    if output.is_empty() {
        return Err("Failed to list packages".into());
    }
    let regex = Regex::new(r"(?m)^([^|]+)\|([^|]+)$").unwrap();
    for cap in regex.captures_iter(&output) {
        let id = cap[1].trim();
        let ver = cap[2].trim();
        if !id.is_empty() && !ver.is_empty() {
            result.insert(id.to_string(), ver.to_string());
        }
    }
    Ok(result)
}

pub async fn get_upgradable_packages(runner: &dyn CommandRunner) -> HashMap<String, UpgradeInfo> {
    let mut result = HashMap::new();
    let output = runner
        .run_output(&command_builder::build_choco_outdated(), true)
        .await;
    if output.is_empty() {
        return result;
    }
    let regex = Regex::new(r"(?m)^([^|]+)\|([^|]+)\|([^|]+)\|.*$").unwrap();
    for cap in regex.captures_iter(&output) {
        let id = cap[1].trim();
        let cur = cap[2].trim();
        let avail = cap[3].trim();
        if !id.is_empty() && !cur.is_empty() && !avail.is_empty() {
            result.insert(id.to_string(), UpgradeInfo::new(cur, avail));
        }
    }
    result
}

pub async fn get_available_versions(
    runner: &dyn CommandRunner,
    id: &str,
) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>> {
    let command =
        command_builder::build_choco_search_all_versions(id).map_err(|e| e.to_string())?;
    let output = runner.run_output(&command, true).await;
    let regex = Regex::new(r"(?m)^([^|]+)\|([^|]+)$").unwrap();
    let versions: Vec<String> = regex
        .captures_iter(&output)
        .filter(|cap| cap[1].trim().eq_ignore_ascii_case(id))
        .map(|cap| cap[2].trim().to_string())
        .filter(|version| !version.is_empty())
        .collect();
    if versions.is_empty() {
        return Err(format!("No versions found for chocolatey package {id}").into());
    }
    Ok(versions)
}

pub async fn latest_matching_version(
    runner: &dyn CommandRunner,
    id: &str,
    pattern: &str,
) -> Result<Option<String>, String> {
    let versions = get_available_versions(runner, id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(version_pattern::latest_matching(&versions, pattern).cloned())
}

pub async fn package_exists(
    runner: &dyn CommandRunner,
    id: &str,
) -> Result<Option<bool>, Box<dyn std::error::Error + Send + Sync>> {
    let command = command_builder::build_choco_search(id).map_err(|e| e.to_string())?;
    let output = runner.run_output(&command, true).await;
    if output.is_empty() {
        return Ok(Some(false));
    }
    let pattern = format!(r"(?mi)^{}\|", regex::escape(id));
    if Regex::new(&pattern).unwrap().is_match(&output) {
        Ok(Some(true))
    } else {
        Ok(None)
    }
}
