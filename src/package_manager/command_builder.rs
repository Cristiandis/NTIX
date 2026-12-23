use std::{io, sync::LazyLock};

use regex::Regex;

use crate::models::options::{ChocoOptions, ScoopOptions, WingetOptions};

static SAFE_ID_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9._\-/]+$").unwrap());

static SAFE_URL_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-zA-Z0-9._~/@:?\-]+$").unwrap());

/// Package IDs end up inside command strings, so they must be injection-free.
pub fn validate_id(id: &str) -> Result<(), Box<dyn std::error::Error>> {
    if id.trim().is_empty() {
        return Err(
            io::Error::new(io::ErrorKind::InvalidInput, "Package ID cannot be empty").into(),
        );
    }

    if !SAFE_ID_PATTERN.is_match(id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Package ID contains invalid characters: {id}"),
        )
        .into());
    }

    Ok(())
}

/// Bucket URLs are interpolated into command strings, so shell metacharacters
/// (`&`, `|`, quotes, spaces, `%`) are rejected.
pub fn validate_url(url: &str) -> Result<(), Box<dyn std::error::Error>> {
    if url.trim().is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "URL cannot be empty").into());
    }

    if url.starts_with('-') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("URL cannot start with '-': {url}"),
        )
        .into());
    }

    if !SAFE_URL_PATTERN.is_match(url) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("URL contains invalid characters: {url}"),
        )
        .into());
    }

    Ok(())
}

pub fn build_choco_install(
    id: &str,
    version: Option<&str>,
    opts: ChocoOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    let mut cmd = format!("choco install {id}");
    if let Some(v) = version {
        validate_id(v)?;
        cmd += format!(" --version {v}").as_str();
    }
    if opts.yes {
        cmd += " -y";
    }
    if opts.force {
        cmd += " --force";
    }
    if opts.ignore_dependencies {
        cmd += " --ignore-dependencies";
    }
    if opts.allow_downgrade {
        cmd += " --allow-downgrade";
    }
    if opts.skip_power_shell {
        cmd += " --skip-scripts";
    }
    if opts.pre {
        cmd += " --pre";
    }
    if let Some(p) = opts.params {
        cmd += format!(" --params=\"'{}'\"", p).as_str();
    }

    Ok(cmd)
}

pub fn build_scoop_install(
    id: &str,
    version: Option<&str>,
    opts: ScoopOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    let mut cmd = if let Some(v) = version {
        validate_id(v)?;
        format!("scoop install {id}@{v}")
    } else {
        format!("scoop install {id}")
    };
    if opts.global {
        cmd += " -g";
    };
    if opts.independent {
        cmd += " -i";
    };
    if opts.no_cache {
        cmd += " -k";
    };
    if opts.skip_hash_check {
        cmd += " -s";
    };
    if let Some(a) = opts.arch {
        cmd += format!(" --arch {}", a).as_str()
    };
    Ok(cmd)
}

pub fn build_choco_upgrade(
    id: &str,
    version: Option<&str>,
    opts: ChocoOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    let mut cmd = format!("choco upgrade {id}");
    if let Some(v) = version {
        validate_id(v)?;
        cmd += format!(" --version {v}").as_str();
    }
    if opts.yes {
        cmd += " -y";
    };
    if opts.force {
        cmd += " --force";
    };
    if opts.pre {
        cmd += " --pre";
    };
    Ok(cmd)
}

pub fn build_scoop_upgrade(
    id: &str,
    opts: ScoopOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    let mut cmd = format!("scoop update {id}");
    if opts.global {
        cmd += " -g";
    };
    Ok(cmd)
}

pub fn build_choco_uninstall(
    id: &str,
    opts: ChocoOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    let mut cmd = format!("choco uninstall {id}");
    if opts.yes {
        cmd += " -y";
    };
    if opts.force {
        cmd += " --force";
    };
    if opts.ignore_dependencies {
        cmd += " --ignore-dependencies";
    };
    Ok(cmd)
}

pub fn build_scoop_uninstall(
    id: &str,
    opts: ScoopOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    let mut cmd = format!("scoop uninstall {id}");
    if opts.global {
        cmd += " -g";
    };
    Ok(cmd)
}

pub fn build_choco_search(id: &str) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    Ok(format!("choco search {id} --limit-output"))
}

pub fn build_choco_search_all_versions(id: &str) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    Ok(format!(
        "choco search {id} --exact --all-versions --limit-output"
    ))
}

pub fn build_scoop_info(id: &str) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    Ok(format!("scoop info {id}"))
}

pub fn build_scoop_bucket_add(
    name: &str,
    url: Option<&str>,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(name)?;
    match url {
        Some(url) => {
            validate_url(url)?;
            Ok(format!("scoop bucket add {name} {url}"))
        }
        None => Ok(format!("scoop bucket add {name}")),
    }
}

pub fn build_scoop_bucket_list() -> String {
    "scoop bucket list".to_string()
}

pub fn build_choco_version() -> String {
    "choco --version".to_string()
}

pub fn build_scoop_version() -> String {
    "scoop --version".to_string()
}

pub fn build_winget_version() -> String {
    "winget --version".to_string()
}

pub fn build_choco_list_installed() -> String {
    "choco list -r --local-only --limit-output".to_string()
}

pub fn build_scoop_list_installed() -> String {
    "scoop list".to_string()
}

pub fn build_choco_outdated() -> String {
    "choco outdated --limit-output".to_string()
}

pub fn build_scoop_status() -> String {
    "scoop status --json".to_string()
}

pub fn build_powershell_install_winget() -> String {
    r#"
        if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
            try {
                Add-AppxPackage -Register "C:\Program Files\WindowsApps\Microsoft.DesktopAppInstaller_*_x64__8wekyb3d8bbwe\AppxManifest.xml" -DisableDevelopmentMode 2>$null
            } catch {
                Start-Process -FilePath "ms-windows-store:" -ArgumentList "pdp?ProductId=9NBLGGH4NNS1" -PassThru | Out-Null
            }
        }
    "#
    .trim()
    .to_string()
}

pub fn build_scoop_bucket_remove(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(name)?;
    Ok(format!("scoop bucket rm {name}"))
}

fn winget_flags(opts: &WingetOptions) -> String {
    let mut flags = String::new();
    if opts.silent {
        flags += " --silent";
    }
    if opts.disable_interactivity {
        flags += " --disable-interactivity";
    }
    flags
}

fn winget_agreements(opts: &WingetOptions) -> &'static str {
    if opts.accept_agreement {
        " --accept-source-agreements --accept-package-agreements"
    } else {
        ""
    }
}

pub fn build_winget_install(
    id: &str,
    version: Option<&str>,
    opts: WingetOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    let mut cmd = format!("winget install --id {id} --exact");
    if let Some(v) = version {
        validate_id(v)?;
        cmd += format!(" --version {v}").as_str();
    }
    cmd += winget_agreements(&opts);
    cmd += &winget_flags(&opts);
    Ok(cmd)
}

pub fn build_winget_upgrade(
    id: &str,
    version: Option<&str>,
    opts: WingetOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    let mut cmd = format!("winget upgrade --id {id} --exact");
    if let Some(v) = version {
        validate_id(v)?;
        cmd += format!(" --version {v}").as_str();
    }
    cmd += winget_agreements(&opts);
    cmd += &winget_flags(&opts);
    Ok(cmd)
}

pub fn build_winget_uninstall(
    id: &str,
    opts: WingetOptions,
) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    let mut cmd = format!("winget uninstall --id {id} --exact");
    if opts.accept_agreement {
        cmd += " --accept-source-agreements";
    }
    cmd += &winget_flags(&opts);
    Ok(cmd)
}

pub fn build_winget_list() -> String {
    "winget list --accept-source-agreements".to_string()
}

pub fn build_winget_show_versions(id: &str) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    Ok(format!(
        "winget show --id {id} --exact --accept-source-agreements --versions"
    ))
}

pub fn build_winget_search(id: &str) -> Result<String, Box<dyn std::error::Error>> {
    validate_id(id)?;
    Ok(format!(
        "winget search --id {id} --exact --accept-source-agreements"
    ))
}
