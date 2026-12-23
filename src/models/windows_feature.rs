/// One Windows optional feature to manage, resolved to its full DISM name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowsFeatureEntry {
    pub name: String,
    pub enabled: bool,
}

/// Short aliases for common Windows optional features. Each alias maps to one
/// or more full DISM feature names.
pub const FEATURE_ALIASES: &[(&str, &[&str])] = &[
    ("hyperv", &["Microsoft-Hyper-V-All"]),
    ("hyperv-tools", &["Microsoft-Hyper-V-Management-PowerShell"]),
    ("openssh", &["OpenSSH.Server"]),
    ("openssh-server", &["OpenSSH.Server"]),
    ("openssh-client", &["OpenSSH.Client"]),
    (
        "wsl",
        &[
            "Microsoft-Windows-Subsystem-Linux",
            "VirtualMachinePlatform",
        ],
    ),
    ("wsl1", &["Microsoft-Windows-Subsystem-Linux"]),
    ("linux", &["Microsoft-Windows-Subsystem-Linux"]),
    ("vmp", &["VirtualMachinePlatform"]),
    ("sandbox", &["Containers-DisposableClientVM"]),
    ("containers", &["Containers"]),
    ("netfx3", &["NetFx3"]),
    ("dotnet35", &["NetFx3"]),
    ("iis", &["IIS-WebServerRole"]),
    ("iis-aspnet", &["IIS-ASPNET45"]),
    ("smb1", &["SMB1Protocol"]),
    ("telnet", &["TelnetClient"]),
    ("tftp", &["TFTP"]),
    ("snmp", &["SNMP"]),
    ("simple-tcpip", &["SimpleTCP"]),
    ("wmp", &["WindowsMediaPlayer"]),
    ("media-player", &["WindowsMediaPlayer"]),
    ("directplay", &["DirectPlay"]),
    ("bitlocker", &["BitLocker"]),
    (
        "nfs",
        &["ServicesForNFS-ClientOnly", "ClientForNFS-Infrastructure"],
    ),
    (
        "nfs-client",
        &["ServicesForNFS-ClientOnly", "ClientForNFS-Infrastructure"],
    ),
    (
        "powershell2",
        &[
            "MicrosoftWindowsPowerShellV2Root",
            "MicrosoftWindowsPowerShellV2",
        ],
    ),
    ("ie11", &["Internet-Explorer-Optional-amd64"]),
    ("xps", &["Printing-XPSServices-Features"]),
    ("workfolders", &["WorkFolders-Client"]),
];

/// Resolves a config key to full feature names. Aliases match without regard
/// to case; any other key is treated as a full DISM feature name.
pub fn resolve_feature(key: &str) -> Vec<String> {
    let lower = key.to_ascii_lowercase();
    if let Some((_, names)) = FEATURE_ALIASES.iter().find(|(alias, _)| *alias == lower) {
        return names.iter().map(|name| name.to_string()).collect();
    }
    vec![key.to_string()]
}
