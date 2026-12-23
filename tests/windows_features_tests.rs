use std::fs;
use std::path::PathBuf;

use indicatif::ProgressBar;
use ntix_rs::config::config_loader;
use ntix_rs::diff::diff_engine::compute_diff;
use ntix_rs::execution::execution_engine::{Output, apply_diff};
use ntix_rs::models::diff_result::DiffResult;
use ntix_rs::models::installed_packages::InstalledPackages;
use ntix_rs::models::manager_validation::ValidationResult;
use ntix_rs::models::ntix_config::NTIXConfig;
use ntix_rs::models::options::NTIXOptions;
use ntix_rs::models::state::State;
use ntix_rs::models::windows_feature::{FEATURE_ALIASES, WindowsFeatureEntry, resolve_feature};
use ntix_rs::package_manager::probes::{Presence, Probes};
use ntix_rs::package_manager::windows_features;

mod common;
use common::MockCommandRunner;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(common::unique_tag(tag));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn config_path(dir: &std::path::Path) -> PathBuf {
    let path = dir.join("config.lua");
    fs::write(&path, "return { options = {}, pkgs = {} }").unwrap();
    path
}

fn config_with_features(spec: &str) -> NTIXConfig {
    NTIXConfig {
        windows_features: spec
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                let (key, value) = line.split_once('=').unwrap();
                WindowsFeatureEntry {
                    name: key.trim().to_string(),
                    enabled: value.trim() == "on",
                }
            })
            .collect(),
        ..Default::default()
    }
}

async fn run_diff(config: &NTIXConfig, state: &State, runner: &MockCommandRunner) -> DiffResult {
    let installed = InstalledPackages::default();
    let probes = Probes {
        runner: Some(runner),
        installed: Some(&installed),
        presence: Some(Presence {
            winget: true,
            choco: true,
            scoop: true,
        }),
        skip_package_validation: true,
    };
    compute_diff(
        config,
        state,
        &probes,
        false,
        false,
        &ProgressBar::new_spinner(),
    )
    .await
    .expect("compute_diff should not error")
}

async fn apply(
    diff: &DiffResult,
    state: &mut State,
    path: &std::path::Path,
    runner: &MockCommandRunner,
    stop_on_failure: bool,
) -> bool {
    apply_diff(
        diff,
        &NTIXOptions::default(),
        state,
        path,
        stop_on_failure,
        &ValidationResult::default(),
        false,
        Output::default(),
        Some(runner),
    )
    .await
}

fn temp_state_path(tag: &str) -> PathBuf {
    let dir = temp_dir(tag);
    dir.join("state.json")
}

// ---- model: aliases and resolution ----

#[test]
fn resolve_feature_expands_aliases_and_passes_through_full_names() {
    assert_eq!(resolve_feature("hyperv"), vec!["Microsoft-Hyper-V-All"]);
    assert_eq!(resolve_feature("HyperV"), vec!["Microsoft-Hyper-V-All"]);
    assert_eq!(
        resolve_feature("WSL"),
        vec![
            "Microsoft-Windows-Subsystem-Linux",
            "VirtualMachinePlatform"
        ]
    );
    assert_eq!(
        resolve_feature("Microsoft-Windows-Subsystem-Linux"),
        vec!["Microsoft-Windows-Subsystem-Linux"]
    );
    assert_eq!(
        resolve_feature("Some-Custom.Feature"),
        vec!["Some-Custom.Feature"]
    );
}

#[test]
fn every_alias_is_lowercase_with_valid_feature_names() {
    assert!(!FEATURE_ALIASES.is_empty());
    for (alias, names) in FEATURE_ALIASES {
        assert_eq!(
            alias,
            &alias.to_ascii_lowercase(),
            "alias must be lowercase: {alias}"
        );
        assert!(
            !names.is_empty(),
            "alias {alias} must map to at least one feature"
        );
        for name in *names {
            windows_features::validate_feature_name(name)
                .unwrap_or_else(|e| panic!("alias {alias} has invalid feature {name}: {e}"));
        }
    }
}

// ---- ops: validation, command building, parsing ----

#[test]
fn validate_feature_name_filters_normal_and_unsafe_names() {
    for name in ["Microsoft-Hyper-V-All", "OpenSSH.Server", "NetFx3"] {
        assert!(
            windows_features::validate_feature_name(name).is_ok(),
            "should accept {name}"
        );
    }
    for name in ["", "   ", "bad name", "bad'name", "bad;name", "-leading"] {
        assert!(
            windows_features::validate_feature_name(name).is_err(),
            "should reject {name:?}"
        );
    }
}

#[test]
fn build_enable_and_disable_commands_include_name_and_norestart() {
    let enable = windows_features::build_enable_feature("Microsoft-Hyper-V-All").unwrap();
    assert!(enable.starts_with("powershell.exe"));
    assert!(enable.contains("Enable-WindowsOptionalFeature"));
    assert!(enable.contains("-FeatureName 'Microsoft-Hyper-V-All'"));
    assert!(enable.contains("-All"));
    assert!(enable.contains("-NoRestart"));

    let disable = windows_features::build_disable_feature("TelnetClient").unwrap();
    assert!(disable.contains("Disable-WindowsOptionalFeature"));
    assert!(disable.contains("-FeatureName 'TelnetClient'"));
    assert!(disable.contains("-NoRestart"));
    assert!(!disable.contains("-All"));

    assert!(windows_features::build_enable_feature("bad'name").is_err());
    assert!(windows_features::build_disable_feature("bad name").is_err());
}

#[test]
fn build_get_feature_states_command_lists_feature_name_and_state() {
    let cmd = windows_features::build_get_feature_states();
    assert!(cmd.contains("Get-WindowsOptionalFeature -Online"));
    assert!(cmd.contains("FeatureName"));
    assert!(cmd.contains("State"));
}

#[test]
fn parse_feature_states_maps_enabled_and_pending_to_true() {
    let output = "\
Microsoft-Hyper-V-All|Enabled
OpenSSH.Server|Disabled
VirtualMachinePlatform|EnablePending
TelnetClient|DisablePending

garbage line without separator
|Enabled
bad|
";
    let states = windows_features::parse_feature_states(output);
    assert_eq!(states.get("microsoft-hyper-v-all"), Some(&true));
    assert_eq!(states.get("openssh.server"), Some(&false));
    assert_eq!(states.get("virtualmachineplatform"), Some(&true));
    assert_eq!(states.get("telnetclient"), Some(&false));
    assert_eq!(states.len(), 4);
}

#[tokio::test]
async fn get_feature_states_reads_mock_output_and_errors_on_empty_output() {
    let mut runner = MockCommandRunner::new();
    runner.output_responses.insert(
        "Get-WindowsOptionalFeature".to_string(),
        "NetFx3|Enabled\nSMB1Protocol|Disabled".to_string(),
    );
    let states = windows_features::get_feature_states(&runner).await.unwrap();
    assert_eq!(states.get("netfx3"), Some(&true));
    assert_eq!(states.get("smb1protocol"), Some(&false));

    let runner = MockCommandRunner::new();
    let err = windows_features::get_feature_states(&runner)
        .await
        .unwrap_err();
    assert!(
        err.contains("Could not read Windows optional features"),
        "got: {err}"
    );
}

// ---- config loader ----

#[test]
fn load_windows_features_parses_alias_and_full_name() {
    let dir = temp_dir("wf_load");
    let path = config_path(&dir);
    let lua = r#"
        return {
            options = {},
            pkgs = {},
            windowsFeatures = {
                hyperv = true,
                ["OpenSSH.Server"] = false,
                wsl = true
            }
        }
    "#;
    let config = config_loader::load_from_string(lua, path.clone()).unwrap();
    let names: Vec<(&str, bool)> = config
        .windows_features
        .iter()
        .map(|e| (e.name.as_str(), e.enabled))
        .collect();
    assert!(names.contains(&("Microsoft-Hyper-V-All", true)));
    assert!(names.contains(&("OpenSSH.Server", false)));
    assert!(names.contains(&("Microsoft-Windows-Subsystem-Linux", true)));
    assert!(names.contains(&("VirtualMachinePlatform", true)));
    assert_eq!(config.windows_features.len(), 4);

    let missing =
        config_loader::load_from_string("return { options = {}, pkgs = {} }", path).unwrap();
    assert!(missing.windows_features.is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn load_windows_features_via_global_table_works() {
    let dir = temp_dir("wf_global");
    let path = config_path(&dir);
    let lua = r#"
        windowsFeatures.hyperv = true
        return { options = {}, pkgs = {} }
    "#;
    let config = config_loader::load_from_string(lua, path).unwrap();
    assert_eq!(config.windows_features.len(), 1);
    assert_eq!(config.windows_features[0].name, "Microsoft-Hyper-V-All");
    assert!(config.windows_features[0].enabled);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn load_windows_features_invalid_inputs_error() {
    let cases = [
        (
            "wf_badtype",
            "return { options = {}, pkgs = {}, windowsFeatures = 5 }",
            "'windowsFeatures' must be a table",
        ),
        (
            "wf_badvalue",
            r#"return { options = {}, pkgs = {}, windowsFeatures = { hyperv = "yes" } }"#,
            "must be true or false",
        ),
        (
            "wf_conflict",
            r#"return { options = {}, pkgs = {}, windowsFeatures = { hyperv = true, ["Microsoft-Hyper-V-All"] = false } }"#,
            "both set feature 'Microsoft-Hyper-V-All'",
        ),
        (
            "wf_caseconflict",
            "return { options = {}, pkgs = {}, windowsFeatures = { hyperv = true, HyperV = false } }",
            "both set feature",
        ),
        (
            "wf_badname",
            r#"return { options = {}, pkgs = {}, windowsFeatures = { ["bad name"] = true } }"#,
            "invalid characters",
        ),
    ];
    for (tag, lua, expected) in cases {
        let dir = temp_dir(tag);
        let path = config_path(&dir);
        let err = config_loader::load_from_string(lua, path).unwrap_err();
        let msg = format!("{err}");
        assert!(msg.contains(expected), "case {tag}: got {msg}");
        fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn load_windows_features_imported_files_merge() {
    let dir = temp_dir("wf_import");
    fs::write(
        dir.join("base.lua"),
        r#"
        return {
            windowsFeatures = { hyperv = true }
        }
    "#,
    )
    .unwrap();
    let path = dir.join("main.lua");
    fs::write(&path, "return {}").unwrap();
    let lua = r#"
        import("base.lua")
        windowsFeatures = windowsFeatures or {}
        windowsFeatures.telnet = false
        return { options = {}, pkgs = {}, windowsFeatures = windowsFeatures }
    "#;
    let config = config_loader::load_from_string(lua, path).unwrap();
    let names: Vec<&str> = config
        .windows_features
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert!(names.contains(&"Microsoft-Hyper-V-All"));
    assert!(names.contains(&"TelnetClient"));
    fs::remove_dir_all(&dir).unwrap();
}

// ---- diff engine ----

#[tokio::test]
async fn diff_marks_feature_to_enable_and_disable() {
    let mut runner = MockCommandRunner::new();
    runner.output_responses.insert(
        "Get-WindowsOptionalFeature".to_string(),
        "Microsoft-Hyper-V-All|Disabled\nTelnetClient|Enabled".to_string(),
    );
    let config = config_with_features("Microsoft-Hyper-V-All = on\nTelnetClient = off");
    let diff = run_diff(&config, &State::default(), &runner).await;
    assert_eq!(diff.features_to_enable, vec!["Microsoft-Hyper-V-All"]);
    assert_eq!(diff.features_to_disable, vec!["TelnetClient"]);
    assert!(!diff.is_empty());
}

#[tokio::test]
async fn diff_matching_feature_is_untracked_or_marked_tracked() {
    let mut runner = MockCommandRunner::new();
    runner.output_responses.insert(
        "Get-WindowsOptionalFeature".to_string(),
        "Microsoft-Hyper-V-All|Enabled".to_string(),
    );
    let config = config_with_features("Microsoft-Hyper-V-All = on");
    let diff = run_diff(&config, &State::default(), &runner).await;
    assert!(diff.features_to_enable.is_empty());
    assert!(diff.features_to_disable.is_empty());
    assert!(diff.warnings.is_empty());
    assert_eq!(
        diff.features_to_track,
        vec![("Microsoft-Hyper-V-All".to_string(), true)]
    );

    let mut state = State::default();
    state
        .windows_features
        .insert("microsoft-hyper-v-all".to_string(), true);
    let diff = run_diff(&config, &state, &runner).await;
    assert!(diff.features_to_track.is_empty());
    assert!(diff.is_empty());
}

#[tokio::test]
async fn diff_unknown_feature_and_query_failure_add_warnings() {
    let mut runner = MockCommandRunner::new();
    runner.output_responses.insert(
        "Get-WindowsOptionalFeature".to_string(),
        "Microsoft-Hyper-V-All|Enabled".to_string(),
    );
    let config = config_with_features("Does-Not-Exist = on");
    let diff = run_diff(&config, &State::default(), &runner).await;
    assert!(diff.features_to_enable.is_empty());
    assert!(
        diff.warnings
            .iter()
            .any(|w| w.contains("Windows feature not found: Does-Not-Exist")),
        "got: {:?}",
        diff.warnings
    );

    let runner = MockCommandRunner::new();
    let config = config_with_features("Microsoft-Hyper-V-All = on");
    let diff = run_diff(&config, &State::default(), &runner).await;
    assert!(diff.features_to_enable.is_empty());
    assert!(diff.features_to_disable.is_empty());
    assert!(
        diff.warnings
            .iter()
            .any(|w| w.contains("Could not read Windows optional features")),
        "got: {:?}",
        diff.warnings
    );
}

#[tokio::test]
async fn diff_orphans_tracked_features_but_not_managed_ones() {
    let state_with_feature = || {
        let mut state = State::default();
        state
            .windows_features
            .insert("Microsoft-Hyper-V-All".to_string(), true);
        state
    };

    let runner = MockCommandRunner::new();
    let diff = run_diff(&NTIXConfig::default(), &state_with_feature(), &runner).await;
    assert_eq!(
        diff.features_no_longer_managed,
        vec!["Microsoft-Hyper-V-All"]
    );
    assert_eq!(diff.features_to_disable, vec!["Microsoft-Hyper-V-All"]);
    assert!(!diff.is_empty());

    let mut disabled_state = State::default();
    disabled_state
        .windows_features
        .insert("TelnetClient".to_string(), false);
    let diff = run_diff(&NTIXConfig::default(), &disabled_state, &runner).await;
    assert_eq!(diff.features_no_longer_managed, vec!["TelnetClient"]);
    assert!(diff.features_to_disable.is_empty());

    let mut runner = MockCommandRunner::new();
    runner.output_responses.insert(
        "Get-WindowsOptionalFeature".to_string(),
        "microsoft-hyper-v-all|Enabled".to_string(),
    );
    let config = config_with_features("microsoft-hyper-v-all = on");
    let diff = run_diff(&config, &state_with_feature(), &runner).await;
    assert!(diff.features_no_longer_managed.is_empty());
}

// ---- execution engine ----

#[tokio::test]
async fn apply_enables_and_disables_features_and_updates_state() {
    let runner = MockCommandRunner::new();
    let mut state = State::default();
    let path = temp_state_path("wf_apply");
    let diff = DiffResult {
        features_to_enable: vec!["Microsoft-Hyper-V-All".to_string()],
        features_to_disable: vec!["TelnetClient".to_string()],
        ..Default::default()
    };

    let ok = apply(&diff, &mut state, &path, &runner, false).await;
    assert!(ok);
    assert_eq!(
        state.windows_features.get("Microsoft-Hyper-V-All"),
        Some(&true)
    );
    assert_eq!(state.windows_features.get("TelnetClient"), Some(&false));

    let commands = runner.commands();
    assert!(commands.iter().any(
        |c| c.contains("Enable-WindowsOptionalFeature") && c.contains("Microsoft-Hyper-V-All")
    ));
    assert!(
        commands
            .iter()
            .any(|c| c.contains("Disable-WindowsOptionalFeature") && c.contains("TelnetClient"))
    );

    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("windowsFeatures"));
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[tokio::test]
async fn apply_feature_failure_marks_false_and_keeps_state() {
    let runner = MockCommandRunner::new();
    *runner.run_handler.lock().unwrap() = Some(Box::new(|_: &str| 1));
    let mut state = State::default();
    let path = temp_state_path("wf_fail");
    let diff = DiffResult {
        features_to_enable: vec!["Microsoft-Hyper-V-All".to_string()],
        ..Default::default()
    };

    let ok = apply(&diff, &mut state, &path, &runner, false).await;
    assert!(!ok);
    assert!(!state.windows_features.contains_key("Microsoft-Hyper-V-All"));
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[tokio::test]
async fn apply_feature_failure_with_stop_on_failure_stops_early() {
    let runner = MockCommandRunner::new();
    *runner.run_handler.lock().unwrap() = Some(Box::new(|_: &str| 1));
    let mut state = State::default();
    let path = temp_state_path("wf_stop");
    let diff = DiffResult {
        features_to_enable: vec!["Feature-A".to_string(), "Feature-B".to_string()],
        ..Default::default()
    };

    let ok = apply(&diff, &mut state, &path, &runner, true).await;
    assert!(!ok);
    assert_eq!(runner.commands().len(), 1);
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[tokio::test]
async fn apply_tracks_matching_configured_features() {
    let runner = MockCommandRunner::new();
    let mut state = State::default();
    let path = temp_state_path("wf_track");
    let diff = DiffResult {
        features_to_track: vec![("Microsoft-Hyper-V-All".to_string(), true)],
        ..Default::default()
    };

    let ok = apply(&diff, &mut state, &path, &runner, false).await;
    assert!(ok);
    assert_eq!(
        state.windows_features.get("Microsoft-Hyper-V-All"),
        Some(&true)
    );
    assert!(runner.commands().is_empty());
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("Microsoft-Hyper-V-All"));
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[tokio::test]
async fn apply_orphan_feature_is_disabled_and_removed_from_state() {
    let runner = MockCommandRunner::new();
    let mut state = State::default();
    state
        .windows_features
        .insert("Old-Feature".to_string(), true);
    state
        .windows_features
        .insert("Off-Feature".to_string(), false);
    let path = temp_state_path("wf_orphan");
    let diff = DiffResult {
        features_to_disable: vec!["Old-Feature".to_string()],
        features_no_longer_managed: vec!["Old-Feature".to_string(), "Off-Feature".to_string()],
        ..Default::default()
    };

    let ok = apply(&diff, &mut state, &path, &runner, false).await;
    assert!(ok);
    assert!(state.windows_features.is_empty());
    let commands = runner.commands();
    assert_eq!(commands.len(), 1);
    assert!(commands[0].contains("Disable-WindowsOptionalFeature"));
    assert!(commands[0].contains("Old-Feature"));
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[tokio::test]
async fn apply_orphan_feature_disable_failure_keeps_state() {
    let runner = MockCommandRunner::new();
    *runner.run_handler.lock().unwrap() = Some(Box::new(|_: &str| 1));
    let mut state = State::default();
    state
        .windows_features
        .insert("Old-Feature".to_string(), true);
    let path = temp_state_path("wf_orphan_fail");
    let diff = DiffResult {
        features_to_disable: vec!["Old-Feature".to_string()],
        features_no_longer_managed: vec!["Old-Feature".to_string()],
        ..Default::default()
    };

    let ok = apply(&diff, &mut state, &path, &runner, false).await;
    assert!(!ok);
    assert_eq!(state.windows_features.get("Old-Feature"), Some(&true));
    fs::remove_dir_all(path.parent().unwrap()).unwrap();
}

#[tokio::test]
async fn state_round_trip_preserves_windows_features() {
    let dir = temp_dir("wf_roundtrip");
    let path = dir.join("state.json");
    let mut state = State::default();
    state
        .windows_features
        .insert("Microsoft-Hyper-V-All".to_string(), true);
    state
        .windows_features
        .insert("TelnetClient".to_string(), false);

    assert!(ntix_rs::state_management::state_service::save_state_to(&state, &path).unwrap());
    let loaded =
        ntix_rs::state_management::state_service::load_state_from(&path).expect("should load");
    assert_eq!(
        loaded.windows_features.get("Microsoft-Hyper-V-All"),
        Some(&true)
    );
    assert_eq!(loaded.windows_features.get("TelnetClient"), Some(&false));
    fs::remove_dir_all(&dir).unwrap();
}
