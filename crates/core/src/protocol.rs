//! `ror2mm://` links ("Install with Mod Manager" on Thunderstore).

/// `ror2mm://v1/install/thunderstore.io/Owner/Name/1.0.0/` -> `Owner-Name-1.0.0`
pub fn parse(url: &str) -> Option<String> {
    let lower = url.to_lowercase();
    let start = lower.find("ror2mm://")?;
    let rest = &url[start + "ror2mm://".len()..];
    let rest = rest.strip_prefix("v1/install/")?;
    let slash = rest.find('/')?;
    let host = &rest[..slash];
    if !host.to_lowercase().ends_with("thunderstore.io") {
        return None;
    }
    let path = rest[slash + 1..].trim_end_matches('/');
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() < 3 {
        return None;
    }
    Some(parts.join("-"))
}

/// Register this executable as handler for `ror2mm://` (current user).
#[cfg(windows)]
pub fn register(exe: &std::path::Path) -> std::io::Result<()> {
    use winreg::enums::*;
    let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(r"Software\Classes\ror2mm")?;
    key.set_value("", &"URL:ror2mm Protocol")?;
    key.set_value("URL Protocol", &"")?;
    let (icon, _) = key.create_subkey("DefaultIcon")?;
    icon.set_value("", &format!("\"{}\",0", exe.display()))?;
    let (cmd, _) = key.create_subkey(r"shell\open\command")?;
    cmd.set_value("", &format!("\"{}\" \"%1\"", exe.display()))?;
    Ok(())
}

#[cfg(windows)]
pub fn registered_command() -> Option<String> {
    use winreg::enums::*;
    winreg::RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Classes\ror2mm\shell\open\command")
        .ok()?
        .get_value::<String, _>("")
        .ok()
}

#[cfg(not(windows))]
pub fn register(_exe: &std::path::Path) -> std::io::Result<()> {
    Ok(())
}
#[cfg(not(windows))]
pub fn registered_command() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse() {
        assert_eq!(super::parse("ror2mm://v1/install/thunderstore.io/bbepis/BepInExPack/5.4.2117/").as_deref(), Some("bbepis-BepInExPack-5.4.2117"));
        assert_eq!(super::parse("ror2mm://v1/install/beta.thunderstore.io/a/b/1.0.0").as_deref(), Some("a-b-1.0.0"));
        assert!(super::parse("ror2mm://v1/install/evil.com/a/b/1.0.0").is_none());
    }
}
