# Developing Kastrel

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

## Windows installer
`installer/kastrel.iss` is an Inno Setup 6 script. It installs for the current user into `%LOCALAPPDATA%\Programs\Kastrel`, so the built-in updater can replace `Kastrel.exe` without admin rights. To build it locally:

```powershell
cargo run -p kastrel --release --example export_icon -- installer/kastrel.ico
iscc /DAppVersion=0.1.0 installer\kastrel.iss
```

## Updates
Release builds look for a new version once a day and ask before installing anything. An update is downloaded from the GitHub release, checked against `SHA256SUMS.txt` and takes effect after a restart. The installed and the portable Windows version update the same way: `Kastrel.exe` is replaced in place, and for the installed one the version shown in the Windows settings is updated too. Builds made locally do not update themselves.

## Releasing
1. Set the new version in `Cargo.toml` (`[workspace.package] version`).
2. Commit, then tag and push: `git tag v0.2.0 && git push origin v0.2.0`.
3. The `Release` workflow builds all three platforms plus the Windows installer, writes `SHA256SUMS.txt` and publishes the release. Running the workflow by hand from the Actions tab only builds, without publishing; it can be limited to Windows.

The updater can only reach releases of a public repository.

## Layout
- `crates/core`: all logic, with no UI (ecosystem, detection, profiles, mods.yml, Thunderstore API, install engine, export/import, launching, cfg parser, self-update).
- `crates/app`: the GPUI app (workspace, pages, dialogs, tray, single instance, i18n, updater UI).
- `installer/`: the Windows installer script.
- `docs/`: specifications of r2modman's behaviour that the compatibility work is based on.
- `tools/`: PowerShell helpers for screenshots and UI automation during development.

Data lives in `%APPDATA%\Kastrel` (`~/Library/Application Support/Kastrel` on macOS, `~/.config/Kastrel` on Linux). The mod data folder is `Kastrel/data` inside it by default and can be changed under Settings, Data & folders. Older versions named JustModMan are moved over on first start.
