# state

## ntix state

Display the packages NTIX is currently tracking.

### Usage

```bash
ntix state
```

### Output

```
NTIX State:
  winget: Google.Chrome (latest)
  winget: 7zip.7zip (23.01)
  chocolatey: ripgrep (latest)
  scoop: fd (latest)
  config files:
    C:/Users/you/AppData/Roaming/app/settings.toml (a1b2c3d4)
  windows features:
    TelnetClient (enabled)
```

### State file

Stored at `%LOCALAPPDATA%/ntix/state.json`.

Tracks package ID and version per manager, managed config files (by hash), and Windows features (full DISM name and whether NTIX set them enabled or disabled). Used to detect orphans, version drift, and avoid re-installing managed packages.
