# Roadmap

Released features and future plans for NTIX.

## Released

### Arbitrary Config Files

Manage dotfiles, shell configurations, and system settings declaratively - similar to NixOS Home Manager. Define the desired state of files on disk and NTIX will create or update them:

```lua
configFiles = {
    ["C:/Users/you/.gitconfig"] = "configs/gitconfig"
}
```

Declare them under `configFiles` in any config, preview with `ntix diff -c` and apply with `ntix apply -c`. See [Configuration](configuration/README.md).

### Windows Optional Features

Enable and disable Windows optional features like Hyper-V, OpenSSH Server, WSL, and .NET Framework directly from your config:

```lua
windowsFeatures = {
    hyperv = true,
    openssh = false
}
```

Keys can be short aliases or full DISM names. NTIX compares them with the live system state, enables or disables them on `ntix apply`, and tracks them in state. Removing a feature from the config disables it on the system (unless `--no-gc`). Changes use `-NoRestart`, so a restart can be needed. See [Configuration](configuration/README.md).

### Version Patterns

Match a family of versions with a trailing `*`:

```lua
pkgs.winget = {
    { id = "Microsoft.VisualStudio.Community", version = "18.*" },
    { id = "Some.App", version = "YY*" }
}
```

`18.*` matches `18.0.0`, and `18.0.*` matches `18.0.3`. NTIX picks the highest matching version. With `-u`, pattern packages upgrade to the highest matching available version. Supported by winget and Chocolatey; see [Package Lists](configuration/package-lists.md).

## Upcoming

### Nix-Shells

Temporary environments with specific packages available for your current session. Run `ntix shell config.lua`, get a subshell with your declared packages in PATH, and clean up on exit:

```bash
ntix shell dev-config.lua
# packages available here
exit  # packages cleaned up
```
