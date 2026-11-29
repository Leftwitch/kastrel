# Kastrel

A fast, native Thunderstore mod manager for Windows, written in Rust with [GPUI](https://gpui.rs) (via gpui-kit).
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

## Build & run
Requirements: Rust (stable) and the Visual Studio Build Tools (MSVC).

```powershell
cargo run -p kastrel --release
```

The executable is `target\release\Kastrel.exe`. It is portable: just copy it anywhere.

Tests:

```powershell
cargo test -p kastrel-core                                   # unit tests
cargo test -p kastrel-core --test live -- --ignored --nocapture   # live test against Thunderstore
```

## Layout
- `crates/core`: all logic, with no UI (ecosystem, detection, profiles, mods.yml, Thunderstore API, install engine, export/import, launching, cfg parser).
- `crates/app`: the GPUI app (workspace, pages, dialogs, tray, single instance, i18n).
- `docs/`: specifications of r2modman's behaviour that the compatibility work is based on.
- `tools/`: PowerShell helpers for screenshots and UI automation during development.

Data lives in `%APPDATA%\Kastrel`. The mod data folder is `%APPDATA%\Kastrel\data` by default and can be changed under Settings → Data & folders.
