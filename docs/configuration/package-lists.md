# Package Lists

## Package Lists

Packages are listed under `pkgs`, grouped by manager.

### String form

```lua
pkgs.winget = { "Google.Chrome", "7zip.7zip" }
```

Installs the latest version.

### Pinned versions

```lua
pkgs.winget = {
    "Google.Chrome",
    { id = "7zip.7zip", version = "23.01" }
}
```

Pinned packages are not upgraded and trigger re-install on version drift.

### Version patterns

A version that ends with `*` matches any version with that prefix. This works for winget and Chocolatey packages:

```lua
pkgs.winget = {
    { id = "Microsoft.VisualStudio.Community", version = "18.*" },
    { id = "Some.App", version = "18.0.*" },
    { id = "Dated.App", version = "YY*" }
}
```

* `18.*` matches `18.0.0` and `18.5.2`, but not `19.0.0` or `180.0.0`.
* `18.0.*` matches `18.0` and `18.0.3`, but not `18.1.0`.
* `YY*` matches any version that starts with `YY`, such as `YY240131`.
* Only one `*` at the end is allowed. Prefixes may use letters, digits, `.`, `_`, `+`, and `-`.

For a pattern package, NTIX asks the manager for available versions and picks the highest one that matches the pattern. If the installed version matches the pattern, the package is skipped; with `-u`, it upgrades to the highest matching available version. If the installed version is outside the pattern, NTIX installs the highest matching version. The resolved exact version is stored in state, not the pattern.

An invalid pattern, or a pattern with no matching version, produces a warning and the package is skipped. Scoop does not support version patterns; a `*` version for Scoop is treated as an exact pin and fails validation.

### Deduplication

When using `import()`, packages with the same ID are deduplicated. **Last import wins.**

### Validation

NTIX validates that newly declared packages exist in their managers before diffing; packages already tracked in state are not re-checked. Packages confirmed not to exist are dropped from the diff with a warning, while packages that cannot be verified are kept and flagged.
