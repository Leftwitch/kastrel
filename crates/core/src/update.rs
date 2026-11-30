//! Self-update from GitHub releases.
//!
//! A release (built by `.github/workflows/release.yml`) is tagged `vX.Y.Z` and carries one archive
//! per platform (see [`asset_name`]) plus `SHA256SUMS.txt` with `<sha256>  <file name>` lines.
//! The archive is only installed if its checksum matches.
use crate::{fsutil, version::Version, Error, Result};
use std::io::Read;
use std::path::Path;

pub const CHECKSUMS: &str = "SHA256SUMS.txt";

/// `owner/name` of the repository to update from, set by CI at build time.
/// Local builds have none, so they never update themselves.
pub fn repo() -> Option<&'static str> {
    option_env!("KASTREL_UPDATE_REPO").filter(|s| !s.is_empty())
}

/// Name of the release archive for this platform.
pub fn asset_name() -> Option<&'static str> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Some("kastrel-windows-x86_64.zip")
    } else if cfg!(target_os = "macos") {
        Some("kastrel-macos-universal.tar.gz")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("kastrel-linux-x86_64.tar.gz")
    } else {
        None
    }
}

/// Path of the executable inside the archive.
fn exe_in_archive() -> &'static str {
    if cfg!(windows) {
        "Kastrel.exe"
    } else if cfg!(target_os = "macos") {
        "Kastrel.app/Contents/MacOS/Kastrel"
    } else {
        "Kastrel"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub version: Version,
    pub tag: String,
    /// Release notes (Markdown).
    pub notes: String,
    /// Release page on GitHub.
    pub page: String,
    pub asset_url: String,
    pub checksums_url: Option<String>,
}

#[derive(serde::Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(serde::Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

/// Reads GitHub's "latest release" JSON. Some if it is newer than `current` and has `asset`.
pub fn parse_release(json: &str, current: Version, asset: &str) -> Result<Option<Release>> {
    let r: GhRelease = serde_json::from_str(json)?;
    if r.draft || r.prerelease {
        return Ok(None);
    }
    let version = Version::parse(r.tag_name.trim_start_matches(['v', 'V']));
    if version <= current {
        return Ok(None);
    }
    let find = |name: &str| r.assets.iter().find(|a| a.name == name).map(|a| a.browser_download_url.clone());
    let Some(asset_url) = find(asset) else { return Ok(None) };
    Ok(Some(Release { version, tag: r.tag_name.clone(), notes: r.body.clone().unwrap_or_default(), page: r.html_url.clone(), asset_url, checksums_url: find(CHECKSUMS) }))
}

fn api_base() -> String {
    std::env::var("KASTREL_UPDATE_API").unwrap_or_else(|_| "https://api.github.com".into())
}

fn http_error(what: &str, e: ureq::Error) -> Error {
    Error::new(format!("Update check failed: {what}"), e.to_string()).with_solution("Check your internet connection and try again later.")
}

/// Asks GitHub for the latest release of `repo`. `Ok(None)` means up to date (or no release yet).
pub fn check(repo: &str, current: Version) -> Result<Option<Release>> {
    let Some(asset) = asset_name() else { return Ok(None) };
    let url = format!("{}/repos/{repo}/releases/latest", api_base());
    match crate::thunderstore::agent().get(&url).set("Accept", "application/vnd.github+json").call() {
        Ok(resp) => parse_release(&resp.into_string()?, current, asset),
        // no release published yet (or the repository is not public)
        Err(ureq::Error::Status(404, _)) => Ok(None),
        Err(e) => Err(http_error("latest release", e)),
    }
}

/// Lower-case hex SHA-256.
pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Checks `bytes` against the line for `name` in a `SHA256SUMS.txt`.
pub fn verify(bytes: &[u8], sums: &str, name: &str) -> Result<()> {
    let expected = sums.lines().find_map(|l| {
        let mut parts = l.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name).then(|| hash.to_ascii_lowercase())
    });
    match expected {
        None => Err(Error::new("Update not installed", format!("{name} is missing from {CHECKSUMS}."))),
        Some(h) if h == sha256_hex(bytes) => Ok(()),
        Some(_) => Err(Error::new("Update not installed", "The downloaded file is damaged (checksum mismatch).").with_solution("Try again later.")),
    }
}

/// Pulls the executable for this platform out of a release archive.
pub fn extract_exe(archive: &[u8], asset: &str) -> Result<Vec<u8>> {
    let want = exe_in_archive();
    let matches = |path: &str| {
        let p = path.replace('\\', "/");
        p == want || p.ends_with(&format!("/{want}"))
    };
    let mut out = Vec::new();
    if asset.ends_with(".zip") {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(archive)).map_err(|e| Error::new("Update not installed", e.to_string()))?;
        for i in 0..z.len() {
            let mut e = z.by_index(i).map_err(|e| Error::new("Update not installed", e.to_string()))?;
            if e.is_file() && matches(e.name()) {
                e.read_to_end(&mut out)?;
                return Ok(out);
            }
        }
    } else {
        let mut t = tar::Archive::new(flate2::read::GzDecoder::new(archive));
        for e in t.entries()? {
            let mut e = e?;
            let path = e.path()?.to_string_lossy().into_owned();
            if e.header().entry_type().is_file() && matches(&path) {
                e.read_to_end(&mut out)?;
                return Ok(out);
            }
        }
    }
    Err(Error::new("Update not installed", format!("{want} was not found in {asset}.")))
}

/// Puts `new_exe` in place of `exe`. On Windows the running file cannot be overwritten but can be
/// renamed, so it is moved aside to `.old` (removed by [`cleanup`] on the next start).
pub fn replace_exe(exe: &Path, new_exe: &[u8]) -> Result<()> {
    let tmp = exe.with_extension("new");
    std::fs::write(&tmp, new_exe)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))?;
    }
    #[cfg(windows)]
    {
        let old = exe.with_extension("old");
        let _ = std::fs::remove_file(&old);
        std::fs::rename(exe, &old)?;
        if let Err(e) = std::fs::rename(&tmp, exe) {
            let _ = std::fs::rename(&old, exe);
            return Err(e.into());
        }
    }
    #[cfg(not(windows))]
    std::fs::rename(&tmp, exe)?;
    Ok(())
}

/// Downloads, verifies and installs `release`. `progress(done, total)` is called while downloading.
pub fn install(release: &Release, mut progress: impl FnMut(u64, u64)) -> Result<()> {
    let asset = asset_name().ok_or_else(|| Error::new("Update not installed", "No release build for this platform."))?;
    let sums_url = release.checksums_url.as_deref().ok_or_else(|| Error::new("Update not installed", format!("The release has no {CHECKSUMS}.")))?;
    let resp = crate::thunderstore::agent().get(&release.asset_url).call().map_err(|e| http_error("download", e))?;
    let total = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut bytes = Vec::with_capacity(total as usize);
    let mut reader = resp.into_reader();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes.extend_from_slice(&buf[..n]);
        progress(bytes.len() as u64, total);
    }
    let sums = crate::thunderstore::agent().get(sums_url).call().map_err(|e| http_error("checksums", e))?.into_string()?;
    verify(&bytes, &sums, asset)?;
    let exe = fsutil::real_path(&std::env::current_exe()?);
    // macOS: swap the whole signed .app bundle, a lone binary would not match its signature
    if let Some(bundle) = app_bundle(&exe) {
        return replace_bundle(&bundle, &bytes);
    }
    let new_exe = extract_exe(&bytes, asset)?;
    replace_exe(&exe, &new_exe)?;
    record_installed_version(&exe, &release.version.to_string());
    Ok(())
}

/// Uninstall entry written by the Windows installer (`installer/kastrel.iss`, AppId + `_is1`).
#[cfg(windows)]
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{9CD104E7-8660-4B18-9CAC-F11EC59025C8}_is1";

/// Folder the installer put Kastrel in, if `exe` is that installed copy (not a portable one).
#[cfg(windows)]
fn installed_dir(exe: &Path) -> Option<std::path::PathBuf> {
    use winreg::enums::*;
    let key = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(UNINSTALL_KEY).ok()?;
    let location: String = key.get_value("InstallLocation").ok()?;
    let dir = fsutil::real_path(Path::new(location.trim_end_matches(['\u{5c}', '/'])));
    let exe_dir = fsutil::real_path(exe.parent()?);
    exe_dir.as_os_str().eq_ignore_ascii_case(dir.as_os_str()).then_some(dir)
}

/// Keeps "Installed apps" in the Windows settings showing the right version after an in-place
/// update. Does nothing for portable copies.
#[cfg(windows)]
fn record_installed_version(exe: &Path, version: &str) {
    use winreg::enums::*;
    if installed_dir(exe).is_none() {
        return;
    }
    if let Ok(key) = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(UNINSTALL_KEY, KEY_SET_VALUE) {
        let _ = key.set_value("DisplayVersion", &version);
    }
}

#[cfg(not(windows))]
fn record_installed_version(_exe: &Path, _version: &str) {}

/// `/Applications/Kastrel.app` for `/Applications/Kastrel.app/Contents/MacOS/Kastrel` (macOS only).
fn app_bundle(exe: &Path) -> Option<std::path::PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app")).map(Path::to_path_buf)
}

fn bundle_backup(bundle: &Path) -> std::path::PathBuf {
    bundle.with_extension("app.old")
}

/// Unpacks `Kastrel.app` from the release archive next to `bundle` and swaps the two folders.
fn replace_bundle(bundle: &Path, archive: &[u8]) -> Result<()> {
    let parent = bundle.parent().ok_or_else(|| Error::new("Update not installed", "The app folder could not be determined."))?;
    let staging = parent.join(".kastrel-update");
    let _ = std::fs::remove_dir_all(&staging);
    tar::Archive::new(flate2::read::GzDecoder::new(archive)).unpack(&staging)?;
    let new_bundle = staging.join("Kastrel.app");
    if !new_bundle.join("Contents").is_dir() {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(Error::new("Update not installed", "Kastrel.app was not found in the release archive."));
    }
    let old = bundle_backup(bundle);
    let _ = std::fs::remove_dir_all(&old);
    std::fs::rename(bundle, &old)?;
    if let Err(e) = std::fs::rename(&new_bundle, bundle) {
        let _ = std::fs::rename(&old, bundle);
        return Err(e.into());
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(())
}

/// Removes what an earlier update left next to the executable (or app bundle).
pub fn cleanup() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old"));
        let _ = std::fs::remove_file(exe.with_extension("new"));
        if let Some(bundle) = app_bundle(&exe) {
            let _ = std::fs::remove_dir_all(bundle_backup(&bundle));
        }
    }
}

/// Argument passed to the new process so it waits for the old one to quit.
pub const AFTER_UPDATE_ARG: &str = "--after-update";

/// Starts the freshly installed executable; the caller quits afterwards.
pub fn restart() -> Result<()> {
    std::process::Command::new(std::env::current_exe()?).arg(AFTER_UPDATE_ARG).spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn release_json(tag: &str, assets: &[&str]) -> String {
        let assets: Vec<String> = assets.iter().map(|a| format!(r#"{{"name":"{a}","browser_download_url":"https://example.invalid/{a}"}}"#)).collect();
        format!(r#"{{"tag_name":"{tag}","body":"notes","html_url":"https://example.invalid/r","draft":false,"prerelease":false,"assets":[{}]}}"#, assets.join(","))
    }

    #[test]
    fn newer_release_with_asset() {
        let json = release_json("v0.2.0", &["kastrel-windows-x86_64.zip", CHECKSUMS]);
        let r = parse_release(&json, Version::new(0, 1, 0), "kastrel-windows-x86_64.zip").unwrap().unwrap();
        assert_eq!(r.version, Version::new(0, 2, 0));
        assert_eq!(r.asset_url, "https://example.invalid/kastrel-windows-x86_64.zip");
        assert_eq!(r.checksums_url.as_deref(), Some("https://example.invalid/SHA256SUMS.txt"));
    }

    #[test]
    fn same_or_older_or_missing_asset_is_no_update() {
        let json = release_json("v0.1.0", &["kastrel-windows-x86_64.zip"]);
        assert_eq!(parse_release(&json, Version::new(0, 1, 0), "kastrel-windows-x86_64.zip").unwrap(), None);
        let json = release_json("v0.0.9", &["kastrel-windows-x86_64.zip"]);
        assert_eq!(parse_release(&json, Version::new(0, 1, 0), "kastrel-windows-x86_64.zip").unwrap(), None);
        let json = release_json("v9.0.0", &["kastrel-linux-x86_64.tar.gz"]);
        assert_eq!(parse_release(&json, Version::new(0, 1, 0), "kastrel-windows-x86_64.zip").unwrap(), None);
        let pre = release_json("v9.0.0", &["kastrel-windows-x86_64.zip"]).replace(r#""prerelease":false"#, r#""prerelease":true"#);
        assert_eq!(parse_release(&pre, Version::new(0, 1, 0), "kastrel-windows-x86_64.zip").unwrap(), None);
    }

    #[test]
    fn checksum_verification() {
        let data = b"kastrel";
        let sums = format!("{}  other.zip\n{}  kastrel-windows-x86_64.zip\n", "0".repeat(64), sha256_hex(data));
        assert!(verify(data, &sums, "kastrel-windows-x86_64.zip").is_ok());
        assert!(verify(b"tampered", &sums, "kastrel-windows-x86_64.zip").is_err());
        assert!(verify(data, &sums, "missing.zip").is_err());
        // `sha256sum --binary` style
        let star = format!("{} *kastrel-windows-x86_64.zip\n", sha256_hex(data));
        assert!(verify(data, &star, "kastrel-windows-x86_64.zip").is_ok());
    }

    #[test]
    fn extracts_exe_from_zip_and_tar() {
        let want = exe_in_archive();
        let mut zip_bytes = Vec::new();
        {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(&mut zip_bytes));
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("README.txt", o).unwrap();
            z.write_all(b"readme").unwrap();
            z.start_file(want, o).unwrap();
            z.write_all(b"binary").unwrap();
            z.finish().unwrap();
        }
        assert_eq!(extract_exe(&zip_bytes, "x.zip").unwrap(), b"binary");

        let mut tgz = Vec::new();
        {
            let gz = flate2::write::GzEncoder::new(&mut tgz, flate2::Compression::fast());
            let mut t = tar::Builder::new(gz);
            let mut h = tar::Header::new_gnu();
            h.set_size(6);
            h.set_mode(0o755);
            h.set_cksum();
            t.append_data(&mut h, want, &b"binary"[..]).unwrap();
            t.into_inner().unwrap().finish().unwrap();
        }
        assert_eq!(extract_exe(&tgz, "x.tar.gz").unwrap(), b"binary");
        assert!(extract_exe(&zip_bytes[..10], "x.zip").is_err());
    }

    #[test]
    fn replaces_exe_and_cleans_up() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = tmp.path().join(if cfg!(windows) { "Kastrel.exe" } else { "Kastrel" });
        std::fs::write(&exe, b"old").unwrap();
        replace_exe(&exe, b"new").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert!(!exe.with_extension("new").exists());
        if cfg!(windows) {
            assert_eq!(std::fs::read(exe.with_extension("old")).unwrap(), b"old");
        }
    }
}
