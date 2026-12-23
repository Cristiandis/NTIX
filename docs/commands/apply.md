# apply

## ntix apply

Install, upgrade, and remove packages to match your config.

### Usage

```bash
ntix apply [config-path] [options]
```

If no path is provided, NTIX uses `~/ntix/config.lua` (creating it on first run).

> Requires **administrator privileges**.

### Options

| Flag                | Short | Description                                      |
| ------------------- | ----- | ------------------------------------------------ |
| `--dry-run`         | `-d`  | Preview without applying                        |
| `--adopt`           | `-a`  | Adopt already-installed packages into NTIX state |
| `--upgrade`         | `-u`  | Check for and apply available upgrades           |
| `--apply-configs`   | `-c`  | Apply `configFiles` declared in the config       |
| `--no-gc`           |       | Skip orphan removal and Windows feature disabling on removal |
| `--stop-on-failure` |       | Halt on first failure                           |

By default, `apply` does **not** check for upgrades - it only installs missing packages, removes orphans, and enforces pinned versions. Pass `-u` to also upgrade unpinned packages and version pattern packages to the highest matching available version.

### What it does

1. Loads config
2. Computes diff
3. Acquires the lock file (fails if another `apply` is running)
4. Adds missing scoop buckets and removes orphaned ones (if scoop is enabled)
5. Enables and disables Windows optional features, tracks features that already match the system, and drops orphaned feature tracking
6. Installs packages
7. Upgrades packages (only with `-u`)
8. Removes orphaned packages (unless `--no-gc`)
9. Adopts installed packages into state (only with `-a`)
10. Applies `configFiles` (only with `-c`)
11. Updates the state file after each operation

Orphaned packages are removed automatically. Use `--no-gc` to skip. Orphan cleanup only considers managers detected on the system; packages tracked for a manager that is not installed are left in state.

Windows feature changes run `Enable-WindowsOptionalFeature` and `Disable-WindowsOptionalFeature` with `-NoRestart`. A restart can be needed before a feature change takes effect. Removing a feature from the config disables it on the system if state says it was enabled; `--no-gc` skips that and keeps it tracked instead. If a disable fails, the feature stays in state so the next `apply` retries it.

If a manager exits nonzero but the package is in the desired state (for example winget reports an install as "already installed"), `apply` verifies against the installed-package list and treats the outcome as successful. The same check confirms a removal when a package was already gone.
