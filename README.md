# Kastrel

A fast, native Thunderstore mod manager, written in Rust with [GPUI](https://gpui.rs) (via gpui-kit).
It replaces r2modman and stays compatible with it: profiles, `mods.yml`, `.r2z` exports, profile codes and the Thunderstore "Install with Mod Manager" links work the same way.

## Highlights
- **Automatic game detection.** Steam libraries (`libraryfolders.vdf` / `appmanifest`), Epic (`LauncherInstalled.dat`) and Xbox, read on demand. No list of 350 games to scroll through.
- **Translucent dark UI** (Windows acrylic), with your choice of accent colour, in English or German.
- **Works like a normal desktop app.** Ctrl+Z/Ctrl+Y, multi-select (Ctrl/Shift), Delete and Space, drag & drop for the load order, right-click menus, back and forward (Alt+←/→, mouse side buttons), breadcrumb navigation, dialogs.
- **Tray mode.** "Play modded" hides the window in the system tray and brings it back when the game exits.
- **Thunderstore browser** with a virtualised list of all mods, README/CHANGELOG/dependencies, category filters and version selection. Dependencies are resolved automatically.
- **Config editor.** A structured BepInEx `.cfg` editor (switches, dropdowns, multi-select) plus a raw editor with syntax highlighting. Saving only changes the edited lines.
- **Profiles.** Create, rename, duplicate and delete (undo with Ctrl+Z). Import and export as a code or an `.r2z` file. Drop `.r2z`, `.zip` or `.dll` files onto the window to import them.
- **Mod loaders.** All 15 loaders from the Thunderstore ecosystem: BepInEx, MelonLoader, Northstar, GDWeave, ReturnOfModding, Shimloader, Lovely, …
- **Bring over r2modman.** On first start you can copy your r2modman profiles or share r2modman's data folder.

See [FEATURES.md](FEATURES.md) for the full comparison with r2modman 3.2.21.

## Download
Builds for Windows, macOS and Linux are attached to each [release](../../releases):

| Platform | File |
|---|---|
| Windows (x64) | `kastrel-windows-x86_64-setup.exe`, the installer (recommended) |
| Windows (x64), portable | `kastrel-windows-x86_64.zip`, contains `Kastrel.exe` to run from any folder |
| macOS (Apple Silicon and Intel) | `kastrel-macos-universal.tar.gz`, contains `Kastrel.app` |
| Linux (x64) | `kastrel-linux-x86_64.tar.gz`, contains the `Kastrel` binary, an icon and a `.desktop` file |

Windows is the main platform. The macOS and Linux builds are new and untested: game detection and launching have only been tried on Windows so far, and there is no tray mode on those systems yet.

The macOS app is not notarized. On first start, right-click it and choose Open, or run `xattr -dr com.apple.quarantine Kastrel.app`.
The installer sets Kastrel up for your user only, in `%LOCALAPPDATA%\Programs\Kastrel`, with a Start menu entry and no admin prompt. Uninstall it under Settings, Apps; your profiles in `%APPDATA%\Kastrel` stay.
The Windows files are not code-signed, so SmartScreen may warn on first start; choose "More info" and "Run anyway".

## Updates
Release builds look for a new version once a day (Settings, Behaviour, Updates) and ask before installing anything. An update is downloaded from the GitHub release, checked against `SHA256SUMS.txt` and takes effect after a restart. The installed and the portable Windows version update the same way: `Kastrel.exe` is replaced in place, and for the installed one the version shown in the Windows settings is updated too. Builds made locally do not update themselves.

## Build & run
Requirements: Rust (stable). On Windows also the Visual Studio Build Tools (MSVC). On Linux the packages listed in `.github/workflows/release.yml`.

```powershell
cargo run -p kastrel --release
```

The executable is `target\release\Kastrel.exe` (`target/release/Kastrel` elsewhere).

Tests:

```powershell
cargo test -p kastrel-core                                        # unit tests
cargo test -p kastrel                                             # app tests (translations)
cargo test -p kastrel-core --test live -- --ignored --nocapture   # live test against Thunderstore
```

## Releasing
1. Set the new version in `Cargo.toml` (`[workspace.package] version`).
2. Commit, then tag and push: `git tag v0.2.0 && git push origin v0.2.0`.
3. The `Release` workflow builds all three platforms plus the Windows installer (`installer/kastrel.iss`, Inno Setup), writes `SHA256SUMS.txt` and publishes the release. Running the workflow by hand from the Actions tab only builds, without publishing.

The updater can only reach releases of a public repository.

## Layout
- `crates/core`: all logic, with no UI (ecosystem, detection, profiles, mods.yml, Thunderstore API, install engine, export/import, launching, cfg parser, self-update).
- `crates/app`: the GPUI app (workspace, pages, dialogs, tray, single instance, i18n, updater UI).
- `docs/`: specifications of r2modman's behaviour that the compatibility work is based on.
- `tools/`: PowerShell helpers for screenshots and UI automation during development.

Data lives in `%APPDATA%\Kastrel` (`~/Library/Application Support/Kastrel` on macOS, `~/.config/Kastrel` on Linux). The mod data folder is `Kastrel/data` inside it by default and can be changed under Settings, Data & folders. Older versions named JustModMan are moved over on first start.
