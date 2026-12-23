use colored::Colorize;
use indicatif::{ProgressBar, ProgressStyle};
use ntix_rs::config::config_loader;
use ntix_rs::execution::execution_engine::{self, Output};
use ntix_rs::lock::lock_file::LockFile;
use ntix_rs::models::diff_result::DiffResult;
use ntix_rs::models::options::ScoopBucket;
use ntix_rs::models::package_manager::PackageManager;
use ntix_rs::models::package_spec::PackageSpec;
use ntix_rs::models::{import_node::ImportNode, ntix_config::NTIXConfig, state::State};
use ntix_rs::package_manager::probes::Probes;
use ntix_rs::state_management::state_service;
use ntix_rs::{diff, process_helper};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

/// Returns `None` when a default config was just created and the caller
/// should exit early (the user still needs to edit it).
/// When `no_gc` is set, orphan removals are filtered out before the diff is
/// printed, so the printed tree always matches what will actually be applied.
async fn resolve_and_compute(
    config_path: Option<PathBuf>,
    command_name: &str,
    adopt: bool,
    upgrade: bool,
    apply_config: bool,
    no_gc: bool,
) -> Result<Option<(NTIXConfig, State, DiffResult)>, Box<dyn std::error::Error>> {
    let is_new = config_path.is_none() && !config_loader::DEFAULT_CONFIG_PATH.is_file();
    let resolved_path = config_loader::ensure_default_config(config_path);

    if is_new {
        println!(
            "{}",
            format!("Created default config at {}", resolved_path.display()).green()
        );
        println!(
            "Edit it to add your packages, then run {} again.",
            format!("ntix {command_name}").bold()
        );
        return Ok(None);
    }

    let config = config_loader::load(resolved_path.clone())?;
    let state = state_service::load_state().unwrap_or_default();

    let config_file_name = resolved_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();

    let spinner = ProgressBar::new_spinner();
    spinner.set_style(ProgressStyle::default_spinner().template("{spinner:.yellow} {msg}")?);
    spinner.enable_steady_tick(Duration::from_millis(100));
    spinner.set_message(config_file_name.clone().bold().to_string());

    let mut diff: DiffResult = diff::diff_engine::compute_diff(
        &config,
        &state,
        &Probes::default(),
        adopt,
        upgrade,
        &spinner,
    )
    .await?;
    spinner.finish_and_clear();

    if apply_config {
        diff::diff_engine::compute_config_files_diff(&mut diff, &config, &state);
    }

    if no_gc {
        diff.to_remove.clear();
        diff.buckets_to_remove.clear();
        let orphan_features: HashSet<String> = diff
            .features_no_longer_managed
            .iter()
            .map(|name| name.to_ascii_lowercase())
            .collect();
        diff.features_to_disable
            .retain(|name| !orphan_features.contains(&name.to_ascii_lowercase()));
        diff.features_no_longer_managed.clear();
    }

    print_diff_tree(&config_file_name, &config, &diff, apply_config);

    for w in &diff.warnings {
        eprintln!("{}", format!("Warning: {}", w).yellow());
    }

    Ok(Some((config, state, diff)))
}

pub async fn apply(
    config_path: Option<PathBuf>,
    dry_run: bool,
    no_gc: bool,
    stop_on_failure: bool,
    adopt: bool,
    upgrade: bool,
    apply_config: bool,
) -> Result<i32, Box<dyn std::error::Error>> {
    if !process_helper::is_running_as_admin() {
        eprintln!(
            "{}",
            "Error: ntix apply requires administrator privileges.".red()
        );
        eprintln!("Please re-run in an elevated terminal (Run as Administrator).");
        return Ok(1);
    }

    let _lock = LockFile::acquire()?;

    let Some((config, mut state, diff)) =
        resolve_and_compute(config_path, "apply", adopt, upgrade, apply_config, no_gc).await?
    else {
        return Ok(0);
    };

    if dry_run {
        println!("\n{}", "(Dry run - no changes made)".yellow());
        return Ok(0);
    }

    if diff.is_empty() {
        return Ok(0);
    }

    let state_path = state_service::get_state_path()?;

    let output = Output {
        line: Some(&|line: &str| println!("{line}")),
        error: Some(&|err: &str| eprintln!("{}", err.red())),
    };
    let success = execution_engine::apply_diff(
        &diff,
        &config.options,
        &mut state,
        &state_path,
        stop_on_failure,
        &diff.manager_validation,
        apply_config,
        output,
        None,
    )
    .await;

    if success {
        println!("\n{}", "Done.".green());
        Ok(0)
    } else {
        eprintln!("\n{}", "Some operations failed.".red());
        Ok(1)
    }
}

pub async fn diff_cmd(
    config_path: Option<PathBuf>,
    adopt: bool,
    upgrade: bool,
    apply_config: bool,
) -> Result<i32, Box<dyn std::error::Error>> {
    resolve_and_compute(config_path, "diff", adopt, upgrade, apply_config, false).await?;
    Ok(0)
}

pub fn state_cmd() -> Result<i32, Box<dyn std::error::Error>> {
    let Some(state) = state_service::load_state() else {
        println!("{}", "No state file found.".yellow());
        return Ok(0);
    };

    println!("{}", "NTIX State:".bold());

    let manager_maps = PackageManager::ALL.map(|manager| (state.packages(manager), manager));
    if manager_maps.iter().all(|(map, _)| map.is_empty()) {
        println!("  {}", "(empty)".dimmed());
    } else {
        for (map, source) in manager_maps {
            print_state_map(map, source);
        }
    }

    if !state.config_files.is_empty() {
        println!("  {}", "config files:".bold());
        for (dest, hash) in &state.config_files {
            println!("    {}", format!("{dest} ({hash:.8})").white());
        }
    }

    if !state.windows_features.is_empty() {
        println!("  {}", "windows features:".bold());
        let mut features: Vec<_> = state.windows_features.iter().collect();
        features.sort_by(|a, b| a.0.cmp(b.0));
        for (name, enabled) in features {
            let status = if *enabled { "enabled" } else { "disabled" };
            println!("    {}", format!("{name} ({status})").white());
        }
    }

    Ok(0)
}

fn print_state_map(map: &HashMap<String, String>, source: PackageManager) {
    for (id, ver) in map {
        println!(
            "  {}",
            source_color(source, &format!("{source}: {id} ({ver})"))
        );
    }
}

fn source_color(source: PackageManager, text: &str) -> colored::ColoredString {
    match source {
        PackageManager::Winget => text.truecolor(139, 0, 139),
        PackageManager::Chocolatey => text.blue(),
        PackageManager::Scoop => text.magenta(),
    }
}

type SectionRenderer<'a> = Box<dyn Fn(bool) + 'a>;

fn print_diff_tree(
    config_file_name: &str,
    config: &NTIXConfig,
    diff: &DiffResult,
    apply_config: bool,
) {
    let mut sections: Vec<SectionRenderer<'_>> = Vec::new();

    if !config.imports.is_empty() {
        sections.push(Box::new(|is_last| {
            println!(
                "{}",
                tree_branch("", is_last) + &"imports".dimmed().to_string()
            );
            print_import_children(&config.imports, &tree_continuation("", is_last));
        }));
    }
    if !diff.to_install.is_empty() {
        sections.push(Box::new(|is_last| {
            print_package_section(
                &diff.to_install,
                &format!("\u{2191} To install ({})", diff.to_install.len()),
                |s: String| s.green(),
                VersionStyle::Paren,
                is_last,
            );
        }));
    }
    if !diff.to_upgrade.is_empty() {
        sections.push(Box::new(|is_last| {
            print_package_section(
                &diff.to_upgrade,
                &format!("\u{2191} To upgrade ({})", diff.to_upgrade.len()),
                |s: String| s.yellow(),
                VersionStyle::Arrow,
                is_last,
            );
        }));
    }
    if !diff.to_adopt.is_empty() {
        sections.push(Box::new(|is_last| {
            print_package_section(
                &diff.to_adopt,
                &format!("\u{271a} To adopt ({})", diff.to_adopt.len()),
                |s: String| s.cyan(),
                VersionStyle::Paren,
                is_last,
            );
        }));
    }
    if !diff.to_untracked.is_empty() {
        sections.push(Box::new(|is_last| {
            print_package_section(
                &diff.to_untracked,
                &format!(
                    "\u{2713} Installed, not managed ({})",
                    diff.to_untracked.len()
                ),
                |s: String| s.dimmed(),
                VersionStyle::Paren,
                is_last,
            );
        }));
    }
    if !diff.to_skip.is_empty() {
        sections.push(Box::new(|is_last| {
            print_header(
                &format!("\u{2713} Already managed ({})", diff.to_skip.len()),
                |s: String| s.dimmed(),
                is_last,
            );
        }));
    }
    if !diff.buckets_to_add.is_empty() {
        sections.push(Box::new(|is_last| {
            print_header(
                &format!("\u{2191} Buckets to add ({})", diff.buckets_to_add.len()),
                |s: String| s.green(),
                is_last,
            );
            print_buckets(&diff.buckets_to_add, is_last);
        }));
    }
    if !diff.buckets_to_remove.is_empty() {
        sections.push(Box::new(|is_last| {
            print_header(
                &format!(
                    "\u{2193} Buckets to remove ({})",
                    diff.buckets_to_remove.len()
                ),
                |s: String| s.red(),
                is_last,
            );
            print_buckets(&diff.buckets_to_remove, is_last);
        }));
    }
    if !diff.features_to_enable.is_empty() {
        sections.push(Box::new(|is_last| {
            print_header(
                &format!(
                    "\u{2191} Features to enable ({})",
                    diff.features_to_enable.len()
                ),
                |s: String| s.green(),
                is_last,
            );
            print_feature_names(&diff.features_to_enable, is_last);
        }));
    }
    if !diff.features_to_disable.is_empty() {
        sections.push(Box::new(|is_last| {
            print_header(
                &format!(
                    "\u{2193} Features to disable ({})",
                    diff.features_to_disable.len()
                ),
                |s: String| s.red(),
                is_last,
            );
            print_feature_names(&diff.features_to_disable, is_last);
        }));
    }
    if !diff.features_to_track.is_empty() {
        sections.push(Box::new(|is_last| {
            let names: Vec<String> = diff
                .features_to_track
                .iter()
                .map(|(name, _)| name.clone())
                .collect();
            print_header(
                &format!(
                    "\u{2713} Features to track ({})",
                    diff.features_to_track.len()
                ),
                |s: String| s.yellow(),
                is_last,
            );
            print_feature_names(&names, is_last);
        }));
    }
    if !diff.to_remove.is_empty() {
        sections.push(Box::new(|is_last| {
            print_package_section(
                &diff.to_remove,
                &format!("\u{2717} Orphans ({})", diff.to_remove.len()),
                |s: String| s.red(),
                VersionStyle::None,
                is_last,
            );
        }));
    }
    if apply_config
        && (!diff.config_files_to_create.is_empty()
            || !diff.config_files_to_update.is_empty()
            || !diff.config_files_no_longer_managed.is_empty())
    {
        sections.push(Box::new(|is_last| {
            let total = diff.config_files_to_create.len()
                + diff.config_files_to_update.len()
                + diff.config_files_no_longer_managed.len();
            print_header(
                &format!("\u{2691} Config files ({total})"),
                |s: String| s.white(),
                is_last,
            );
            let prefix = tree_continuation("", is_last);
            for entry in &diff.config_files_to_create {
                println!(
                    "{}",
                    prefix.clone()
                        + "["
                        + "new".green().to_string().as_str()
                        + "] "
                        + &entry.dest.display().to_string()
                );
            }
            for entry in &diff.config_files_to_update {
                println!(
                    "{}",
                    prefix.clone()
                        + "["
                        + "update".yellow().to_string().as_str()
                        + "] "
                        + &entry.dest.display().to_string()
                );
            }
            for dest in &diff.config_files_no_longer_managed {
                println!(
                    "{}{}{}",
                    prefix.clone(),
                    "[orphan]".red(),
                    " ".to_string() + dest.as_str()
                );
            }
        }));
    }

    println!("{}", config_file_name.bold());

    let total = sections.len();
    for (i, render) in sections.iter().enumerate() {
        render(i + 1 == total);
    }

    if diff.is_empty() {
        println!("{}", "Nothing to do.".dimmed());
    }
}

fn print_header<F>(label: &str, color: F, is_last: bool)
where
    F: Fn(String) -> colored::ColoredString,
{
    println!(
        "{}",
        tree_branch("", is_last) + &color(label.to_string()).to_string()
    );
}

fn print_package_section<F>(
    packages: &[PackageSpec],
    label: &str,
    color: F,
    style: VersionStyle,
    is_last: bool,
) where
    F: Fn(String) -> colored::ColoredString,
{
    print_header(label, color, is_last);
    print_grouped(packages, style, &tree_continuation("", is_last));
}

fn print_feature_names(names: &[String], is_last: bool) {
    let mut sorted: Vec<&String> = names.iter().collect();
    sorted.sort();
    for (j, name) in sorted.iter().enumerate() {
        println!(
            "{}{}",
            tree_branch(&tree_continuation("", is_last), j + 1 == sorted.len()),
            name.white()
        );
    }
}

fn print_buckets(buckets: &[ScoopBucket], is_last: bool) {
    let mut buckets: Vec<_> = buckets.iter().collect();
    buckets.sort_by(|a, b| a.name.cmp(&b.name));
    for (j, bucket) in buckets.iter().enumerate() {
        println!(
            "{}{}",
            tree_branch(&tree_continuation("", is_last), j + 1 == buckets.len()),
            bucket.name.magenta()
        );
    }
}

fn tree_branch(prefix: &str, is_last: bool) -> String {
    format!(
        "{}{}",
        prefix,
        if is_last {
            "\u{2514}\u{2500}\u{2500} "
        } else {
            "\u{251c}\u{2500}\u{2500} "
        }
    )
}

fn tree_continuation(prefix: &str, is_last: bool) -> String {
    format!("{}{}", prefix, if is_last { "    " } else { "\u{2502}   " })
}

fn print_import_children(imports: &[ImportNode], prefix: &str) {
    let count = imports.len();
    for (i, import) in imports.iter().enumerate() {
        println!(
            "{}{}",
            tree_branch(prefix, i + 1 == count),
            import.path.display().to_string().dimmed()
        );
        if !import.children.is_empty() {
            print_import_children(&import.children, &tree_continuation(prefix, i + 1 == count));
        }
    }
}

#[derive(Clone, Copy)]
enum VersionStyle {
    None,
    Paren,
    Arrow,
}

fn print_grouped(packages: &[PackageSpec], style: VersionStyle, prefix: &str) {
    let mut sources: Vec<PackageManager> = packages.iter().map(|p| p.source).collect();
    sources.sort();
    sources.dedup();

    let count = sources.len();
    for (i, source) in sources.iter().enumerate() {
        let mut group: Vec<&PackageSpec> =
            packages.iter().filter(|p| p.source == *source).collect();
        group.sort_by(|a, b| a.id.cmp(&b.id));
        let source_last = i + 1 == count;
        let child_prefix = tree_continuation(prefix, source_last);

        if group.len() == 1 {
            let pkg = group[0];
            println!(
                "{}{}",
                tree_branch(prefix, source_last),
                source_color(
                    *source,
                    &format!("{source}: {}{}", pkg.id, version_suffix(pkg, style))
                )
            );
        } else {
            println!(
                "{}{}",
                tree_branch(prefix, source_last),
                source_color(*source, &format!("{source} ({})", group.len()))
            );
            let pkg_count = group.len();
            for (j, pkg) in group.iter().enumerate() {
                println!(
                    "{}{}",
                    tree_branch(&child_prefix, j + 1 == pkg_count),
                    source_color(
                        *source,
                        &format!("{}{}", pkg.id, version_suffix(pkg, style))
                    )
                );
            }
        }
    }
}

fn version_suffix(pkg: &PackageSpec, style: VersionStyle) -> String {
    let version = match pkg.version.as_deref() {
        Some(v) => v,
        None => return String::new(),
    };
    match style {
        VersionStyle::None => String::new(),
        VersionStyle::Paren => format!(" ({version})"),
        VersionStyle::Arrow => format!(" \u{2192} {version}"),
    }
}
