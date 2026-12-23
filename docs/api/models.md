# Models

## Models

Data types in `ntix_rs::models`.

### PackageEntry

A package declaration from the config file.

```rust
pub struct PackageEntry {
    pub id: String,
    pub version: Option<String>,
}

impl PackageEntry {
    pub fn new(id: impl Into<String>) -> Self;
}
```

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `id` | `String` | required | Package identifier |
| `version` | `Option<String>` | `None` | Exact pinned version, or a trailing-`*` pattern like `18.*` for winget/Chocolatey; `None` = latest |

### PackageSpec

A resolved package with its source manager.

```rust
pub struct PackageSpec {
    pub id: String,
    pub version: Option<String>,
    pub source: PackageManager,
}
```

| Field | Type | Description |
|-------|------|-------------|
| `id` | `String` | Package identifier |
| `version` | `Option<String>` | Concrete version to use (resolved pattern version or upgrade target); `None` if unpinned |
| `source` | `PackageManager` | `Winget`, `Chocolatey`, or `Scoop` |

### UpgradeInfo

Version information for an available upgrade. Defined in `models::installed_packages`.

```rust
pub struct UpgradeInfo {
    pub current_version: String,
    pub available_version: String,
}

impl UpgradeInfo {
    pub fn new(current_version: impl Into<String>, available_version: impl Into<String>) -> Self;
}
```

### InstalledPackages

Packages currently installed on the system. Defined in `models::installed_packages`.

```rust
pub struct InstalledPackages {
    pub winget: HashMap<String, String>,
    pub chocolatey: HashMap<String, String>,
    pub scoop: HashMap<String, String>,
}

impl InstalledPackages {
    pub fn packages(&self, manager: PackageManager) -> &HashMap<String, String>;
    pub fn packages_mut(&mut self, manager: PackageManager) -> &mut HashMap<String, String>;
}
```

Each map maps package ID to the installed version string. `packages` / `packages_mut` select the map for a given manager.

### State

NTIX's tracked package state.

```rust
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub version: i32,
    pub winget: HashMap<String, String>,
    pub chocolatey: HashMap<String, String>,
    pub scoop: HashMap<String, String>,
    pub scoop_buckets: HashMap<String, Option<String>>,
    #[serde(default)]
    pub config_files: HashMap<String, String>,
    #[serde(default)]
    pub windows_features: HashMap<String, bool>,
}

impl State {
    pub fn packages(&self, manager: PackageManager) -> &HashMap<String, String>;
    pub fn packages_mut(&mut self, manager: PackageManager) -> &mut HashMap<String, String>;
}
```

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `version` | `i32` | `2` | State file format version |
| `winget` | `HashMap<String, String>` | empty | Tracked winget packages |
| `chocolatey` | `HashMap<String, String>` | empty | Tracked chocolatey packages |
| `scoop` | `HashMap<String, String>` | empty | Tracked scoop packages |
| `scoop_buckets` | `HashMap<String, Option<String>>` | empty | Scoop buckets added by NTIX (name to URL) |
| `config_files` | `HashMap<String, String>` | empty | Managed config files (absolute dest path to content hash); `#[serde(default)]` |
| `windows_features` | `HashMap<String, bool>` | empty | Managed Windows features (full DISM name to whether NTIX set it enabled); `#[serde(default)]` |

`packages` / `packages_mut` select the per-manager map. `config_files` and `windows_features` deserialize as empty when absent from an older state file.

### DiffResult

The computed set of actions to apply.

```rust
pub struct DiffResult {
    pub to_install: Vec<PackageSpec>,
    pub to_upgrade: Vec<PackageSpec>,
    pub to_skip: Vec<PackageSpec>,
    pub to_remove: Vec<PackageSpec>,
    pub to_adopt: Vec<PackageSpec>,
    pub to_untracked: Vec<PackageSpec>,
    pub buckets_to_add: Vec<ScoopBucket>,
    pub buckets_to_remove: Vec<ScoopBucket>,
    pub config_files_to_create: Vec<ConfigFileEntry>,
    pub config_files_to_update: Vec<ConfigFileEntry>,
    pub config_files_no_longer_managed: Vec<String>,
    pub features_to_enable: Vec<String>,
    pub features_to_disable: Vec<String>,
    pub features_no_longer_managed: Vec<String>,
    pub features_to_track: Vec<(String, bool)>,
    pub warnings: Vec<String>,
    pub manager_validation: ValidationResult,
}

impl DiffResult {
    pub fn is_empty(&self) -> bool;
}
```

| Field | Type | Description |
|-------|------|-------------|
| `to_install` | `Vec<PackageSpec>` | Packages to install |
| `to_upgrade` | `Vec<PackageSpec>` | Packages to upgrade (only with `--upgrade`) |
| `to_skip` | `Vec<PackageSpec>` | Packages already at desired state |
| `to_remove` | `Vec<PackageSpec>` | Orphaned packages to remove |
| `to_adopt` | `Vec<PackageSpec>` | Externally installed packages to adopt into state |
| `to_untracked` | `Vec<PackageSpec>` | Installed packages not tracked in state (informational only) |
| `buckets_to_add` | `Vec<ScoopBucket>` | Scoop buckets to add |
| `buckets_to_remove` | `Vec<ScoopBucket>` | Scoop buckets tracked by NTIX but no longer configured |
| `config_files_to_create` | `Vec<ConfigFileEntry>` | Files to create on disk |
| `config_files_to_update` | `Vec<ConfigFileEntry>` | Files whose source content changed |
| `config_files_no_longer_managed` | `Vec<String>` | Dest paths tracked in state but no longer in config |
| `features_to_enable` | `Vec<String>` | Full DISM names of Windows features to enable |
| `features_to_disable` | `Vec<String>` | Full DISM names of Windows features to disable |
| `features_no_longer_managed` | `Vec<String>` | Windows features tracked in state but no longer in config |
| `features_to_track` | `Vec<(String, bool)>` | Configured features matching the live system but absent from state (name, enabled); applied as state only |
| `warnings` | `Vec<String>` | Non-fatal warnings |
| `manager_validation` | `ValidationResult` | Result of the capability-detection pass |
| `is_empty()` | `bool` | True when no action list has entries. Warnings and the informational lists (`to_skip`, `to_untracked`) are ignored, so a diff with only those is empty. Any feature action or `features_to_track` entry makes it non-empty |

### ConfigFileEntry

An arbitrary file managed by NTIX, copied from `src` to `dest`. Both paths are resolved to absolute paths at config-load time.

```rust
pub struct ConfigFileEntry {
    pub dest: PathBuf,
    pub src: PathBuf,
}
```

| Field | Type | Description |
|-------|------|-------------|
| `dest` | `PathBuf` | Absolute destination path |
| `src` | `PathBuf` | Absolute source path (resolved from the config file's directory) |

### ValidationResult

Outcome of the single package-manager capability check shared by `diff` and `apply`.

```rust
pub struct ValidationResult {
    pub warnings: Vec<String>,
    pub winget_installed: bool,
    pub choco_installed: bool,
    pub scoop_installed: bool,
}

impl ValidationResult {
    pub fn installed(&self, manager: PackageManager) -> bool;
}
```

`installed` returns whether the given manager was detected on the system.

### ImportNode

Tracks the import tree produced while parsing configuration.

```rust
pub struct ImportNode {
    pub path: PathBuf,
    pub children: Vec<ImportNode>,
}
```

### NTIXConfig

The fully parsed configuration.

```rust
pub struct NTIXConfig {
    pub options: NTIXOptions,
    pub winget_packages: Vec<PackageEntry>,
    pub choco_packages: Vec<PackageEntry>,
    pub scoop_packages: Vec<PackageEntry>,
    pub config_files: Vec<ConfigFileEntry>,
    pub windows_features: Vec<WindowsFeatureEntry>,
    pub imports: Vec<ImportNode>,
}

impl NTIXConfig {
    pub fn packages(&self, manager: PackageManager) -> &[PackageEntry];
}
```

`packages` selects the declared package list for a given manager.

### WindowsFeatureEntry

A Windows optional feature declared in `windowsFeatures`, resolved to its full DISM name. Defined in `models::windows_feature`.

```rust
pub struct WindowsFeatureEntry {
    pub name: String,
    pub enabled: bool,
}

pub const FEATURE_ALIASES: &[(&str, &[&str])];

pub fn resolve_feature(key: &str) -> Vec<String>;
```

| Field | Type | Description |
|-------|------|-------------|
| `name` | `String` | Full DISM feature name |
| `enabled` | `bool` | `true` to enable, `false` to disable |

`FEATURE_ALIASES` maps short aliases (`hyperv`, `wsl`, `openssh`, `telnet`, and others) to one or more DISM names. `resolve_feature` matches aliases case-insensitively and returns the input unchanged when it is not an alias.

### Version patterns

The `models::version_pattern` module handles trailing-`*` versions used by winget and Chocolatey packages.

```rust
pub fn is_pattern(version: &str) -> bool;
pub fn is_valid_pattern(version: &str) -> bool;
pub fn version_matches(pattern: &str, version: &str) -> bool;
pub fn compare_versions(a: &str, b: &str) -> Ordering;
pub fn latest_matching<'a>(versions: &'a [String], pattern: &str) -> Option<&'a String>;
```

- `is_pattern` is true when the string contains `*`.
- `is_valid_pattern` accepts one trailing `*` after a non-empty prefix of letters, digits, `.`, `_`, `+`, and `-`.
- `version_matches` does a case-insensitive prefix match for patterns (a prefix ending in `.` also matches the version without that dot), and an exact case-insensitive match otherwise.
- `compare_versions` compares dot-separated numeric parts.
- `latest_matching` picks the highest version that matches the pattern.
