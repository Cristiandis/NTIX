# Configuration

## Configuration

NTIX uses Lua configuration files. A config file must return a table with two keys: `options` and `pkgs`.

### Minimal config

```lua
local options = {
    winget = { enable = true }
}

local pkgs = {}
pkgs.winget = { "Google.Chrome" }

return { options = options, pkgs = pkgs }
```

### Full simple config

```lua
local options = {
    winget = {
        enable = true,
        acceptAgreements = true,
        silent = true,
        disableInteractivity = false
    },
    chocolatey = {
        enable = true,
        yes = true
    },
    scoop = {
        enable = true,
        buckets = { "main", "extras", "versions" }
    }
}

local pkgs = {}

pkgs.winget = {
    "Google.Chrome",
    { id = "7zip.7zip", version = "23.01" }
}

pkgs.chocolatey = { "ripgrep" }
pkgs.scoop = { "fd", "bat", "neovim" }

return { options = options, pkgs = pkgs }
```

### Structure

| Key           | Purpose                                          |
| ------------- | ------------------------------------------------ |
| `options`         | Configure behavior for each package manager      |
| `pkgs`            | List the packages you want installed             |
| `configFiles`     | (Optional) Manage arbitrary files on disk        |
| `windowsFeatures` | (Optional) Enable or disable Windows features    |

Each package manager section in `pkgs` is an array of packages. Packages can be strings (latest version) or tables with `id` and `version` fields.

### Config files

NTIX can also manage arbitrary files (dotfiles, settings, configs) declaratively. Declare them under `configFiles`, keyed by absolute destination path, with the source path as the value:

```lua
return {
    options = { scoop = { enable = true } },
    pkgs = { scoop = { "fd" } },
    configFiles = {
        ["C:/Users/you/AppData/Roaming/kitty/kitty.conf"] = "configs/kitty.conf",
        ["C:/Users/you/.gitconfig"] = "configs/gitconfig",
    }
}
```

* Destinations must be **absolute paths**. Use `/` as the separator - Lua treats `\` as an escape sequence.
* Sources are resolved **relative to the config file's directory** and must exist when the config is parsed.
* `ntix diff -c` previews the actions (`[new]`, `[update]`, `[orphan]`) and `ntix apply -c` applies them. Orphan removal only drops tracking - the file on disk is never touched.
* Managed config files are tracked in state by content hash, so NTIX only rewrites them when the source changes.

### Windows features

NTIX can enable and disable Windows optional features. Declare them under `windowsFeatures`, keyed by a short alias or a full DISM feature name, with `true` (enable) or `false` (disable):

```lua
return {
    options = {},
    pkgs = {},
    windowsFeatures = {
        hyperv = true,
        ["OpenSSH.Server"] = false,
        wsl = true
    }
}
```

* Aliases are case-insensitive: `hyperv` and `HyperV` are the same key.
* A key that is not an alias is used as a full DISM feature name.

#### Available aliases

| Alias | Feature name(s) |
| --------- | --------- |
| `hyperv` | `Microsoft-Hyper-V-All` |
| `hyperv-tools` | `Microsoft-Hyper-V-Management-PowerShell` |
| `openssh` | `OpenSSH.Server` |
| `openssh-server` | `OpenSSH.Server` |
| `openssh-client` | `OpenSSH.Client` |
| `wsl` | `Microsoft-Windows-Subsystem-Linux`, `VirtualMachinePlatform` |
| `wsl1` | `Microsoft-Windows-Subsystem-Linux` |
| `linux` | `Microsoft-Windows-Subsystem-Linux` |
| `vmp` | `VirtualMachinePlatform` |
| `sandbox` | `Containers-DisposableClientVM` |
| `containers` | `Containers` |
| `netfx3` | `NetFx3` |
| `dotnet35` | `NetFx3` |
| `iis` | `IIS-WebServerRole` |
| `iis-aspnet` | `IIS-ASPNET45` |
| `smb1` | `SMB1Protocol` |
| `telnet` | `TelnetClient` |
| `tftp` | `TFTP` |
| `snmp` | `SNMP` |
| `simple-tcpip` | `SimpleTCP` |
| `wmp` | `WindowsMediaPlayer` |
| `media-player` | `WindowsMediaPlayer` |
| `directplay` | `DirectPlay` |
| `bitlocker` | `BitLocker` |
| `nfs` | `ServicesForNFS-ClientOnly`, `ClientForNFS-Infrastructure` |
| `nfs-client` | `ServicesForNFS-ClientOnly`, `ClientForNFS-Infrastructure` |
| `powershell2` | `MicrosoftWindowsPowerShellV2Root`, `MicrosoftWindowsPowerShellV2` |
| `ie11` | `Internet-Explorer-Optional-amd64` |
| `xps` | `Printing-XPSServices-Features` |
| `workfolders` | `WorkFolders-Client` |

Some aliases map to several features: `wsl`, `nfs`, and `powershell2` set all their listed features together.
* Setting the same feature twice (for example `hyperv` and `Microsoft-Hyper-V-All`, or `hyperv` and `HyperV`) is a config error. An invalid feature name is also an error.
* `ntix diff` compares against the live system state and shows `Features to enable`, `Features to disable`, and `Features to track`. `Features to track` lists configured features that already match Windows but are not yet in state; `ntix apply` adds them to state without changing Windows.
* `ntix apply` runs `Enable-WindowsOptionalFeature` or `Disable-WindowsOptionalFeature` with `-NoRestart`. A restart can be needed before the new state takes effect.
* Removing a feature from the config disables it on the system if state says it was enabled, and drops it from state. With `--no-gc`, NTIX keeps it tracked and does not change it.

The `windowsFeatures` table is merged across `import()` calls like `configFiles`.

### Learn more

* Options Reference - all available options
* Package Lists - string vs pinned, version patterns, deduplication
* Multi-Environment - imports and environment switching
