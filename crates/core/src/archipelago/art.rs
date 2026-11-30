//! Pictures for the games of a multiworld.
//!
//! Archipelago knows games only by name. Games that Thunderstore knows come with cover art and
//! a Steam id; for the others the Steam store is asked once by name and the answer is kept.
use crate::Result;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

/// Game names differ in punctuation between sources ("R.E.P.O" / "R.E.P.O.",
/// "Monster Hunter World" / "Monster Hunter: World"): compare letters and digits only.
pub fn game_key(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

/// The store entry that is this game: the same name, or else the shortest one that merely
/// adds to it or drops an addition ("... - GOTY Edition", "... Remake"). Anything looser
/// would put another game's picture next to a player.
pub fn pick_app(key: &str, results: &[(u64, String)]) -> Option<u64> {
    if key.len() < 4 {
        return results.iter().find(|(_, n)| game_key(n) == key).map(|(id, _)| *id);
    }
    let mut best: Option<(usize, u64)> = None;
    for (id, name) in results {
        let k = game_key(name);
        if k == key {
            return Some(*id);
        }
        if k.len() >= 6 && (k.starts_with(key) || key.starts_with(&k)) {
            let extra = k.len().abs_diff(key.len());
            if best.is_none_or(|(e, _)| extra < e) {
                best = Some((extra, *id));
            }
        }
    }
    best.map(|(_, id)| id)
}

/// Ask the Steam store for a game by name. `Ok(None)`: the store has no game of that name.
pub fn steam_search(name: &str) -> Result<Option<u64>> {
    let v: Value = crate::thunderstore::agent()
        .get("https://store.steampowered.com/api/storesearch/")
        .query("term", name)
        .query("l", "english")
        .query("cc", "US")
        .timeout(Duration::from_secs(12))
        .call()?
        .into_json()
        .map_err(|e| crate::Error::new("Steam search", e.to_string()))?;
    let results: Vec<(u64, String)> = v
        .get("items")
        .and_then(|i| i.as_array())
        .map(|a| a.iter().filter_map(|x| Some((x.get("id")?.as_u64()?, x.get("name")?.as_str()?.to_string()))).collect())
        .unwrap_or_default();
    Ok(pick_app(&game_key(name), &results))
}

/// Remembered answers of [`steam_search`] by [`game_key`]; 0 = the store has no such game.
pub fn load_ids(file: &Path) -> HashMap<String, u64> {
    std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_ids(file: &Path, ids: &HashMap<String, u64>) {
    if let Some(p) = file.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    if let Ok(t) = serde_json::to_string(ids) {
        let _ = std::fs::write(file, t);
    }
}

/// Wide picture for the top of a window.
pub fn hero_url(app_id: u64) -> String {
    format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/library_hero.jpg")
}

/// Small wide picture, good as a thumbnail.
pub fn capsule_url(app_id: u64) -> String {
    format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/capsule_231x87.jpg")
}

/// Medium wide picture for cards.
pub fn header_url(app_id: u64) -> String {
    format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{app_id}/header.jpg")
}

/// Card picture and thumbnail of a game as the store names them. Newer games keep them at
/// addresses that cannot be built from the id, so this is asked where [`header_url`] or
/// [`capsule_url`] lead nowhere. `Ok(None)`: the store shows no such pictures.
pub fn steam_pictures(app_id: u64) -> Result<Option<(String, String)>> {
    let v: Value = crate::thunderstore::agent()
        .get("https://store.steampowered.com/api/appdetails")
        .query("appids", &app_id.to_string())
        .query("filters", "basic")
        .timeout(Duration::from_secs(12))
        .call()?
        .into_json()
        .map_err(|e| crate::Error::new("Steam pictures", e.to_string()))?;
    Ok(pictures_of(&v, app_id))
}

fn pictures_of(v: &Value, app_id: u64) -> Option<(String, String)> {
    let data = v.get(app_id.to_string())?.get("data")?;
    // without the "?t=..." at the end, so the file type stays readable from the address
    let url = |k: &str| data.get(k).and_then(|u| u.as_str()).map(|u| u.split('?').next().unwrap_or(u).to_string()).filter(|u| u.starts_with("https://"));
    Some((url("header_image")?, url("capsule_image")?))
}

/// Remembered answers of [`steam_pictures`] by Steam id.
pub fn load_pictures(file: &Path) -> HashMap<u64, (String, String)> {
    std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_pictures(file: &Path, pictures: &HashMap<u64, (String, String)>) {
    if let Ok(t) = serde_json::to_string(pictures) {
        let _ = std::fs::write(file, t);
    }
}

/// A drawn face for a player, from DiceBear (style "thumbs", public domain).
///
/// The same name gives the same face on every computer. The name itself stays here: the
/// service only gets a number computed from it.
pub fn avatar_url(name: &str) -> String {
    // FNV-1a, because the standard hasher may change between Rust versions
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.trim().to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("https://api.dicebear.com/9.x/thumbs/png?seed={h:016x}&size=128")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_pictures_are_read_without_their_cache_stamp() {
        let v: Value = serde_json::from_str(r#"{"7":{"success":true,"data":{"header_image":"https://x.test/a/header.jpg?t=1","capsule_image":"https://x.test/a/capsule_231x87.jpg?t=1"}}}"#).unwrap();
        assert_eq!(pictures_of(&v, 7), Some(("https://x.test/a/header.jpg".to_string(), "https://x.test/a/capsule_231x87.jpg".to_string())));
        assert_eq!(pictures_of(&v, 8), None);
        assert_eq!(pictures_of(&serde_json::from_str(r#"{"7":{"success":false}}"#).unwrap(), 7), None);
    }

    #[test]
    fn a_face_belongs_to_a_name_without_naming_it() {
        assert_eq!(avatar_url("Mag"), avatar_url(" mag "));
        assert_ne!(avatar_url("Mag"), avatar_url("Tim"));
        assert!(!avatar_url("Secret Name").to_lowercase().contains("secret"));
        assert_eq!(avatar_url(""), "https://api.dicebear.com/9.x/thumbs/png?seed=cbf29ce484222325&size=128");
    }

    #[test]
    fn keys_ignore_punctuation() {
        assert_eq!(game_key("R.E.P.O."), game_key("R.E.P.O"));
        assert_eq!(game_key("Monster Hunter: World"), game_key("Monster Hunter World"));
    }

    #[test]
    fn only_the_same_game_is_picked() {
        let r = |v: &[(u64, &str)]| -> Vec<(u64, String)> { v.iter().map(|(i, n)| (*i, n.to_string())).collect() };
        assert_eq!(pick_app(&game_key("Factorio"), &r(&[(1, "Factorio: Space Age"), (2, "Factorio")])), Some(2));
        assert_eq!(pick_app(&game_key("Sekiro: Shadows Die Twice"), &r(&[(3, "Sekiro™: Shadows Die Twice - GOTY Edition")])), Some(3));
        assert_eq!(pick_app(&game_key("Resident Evil 4 Remake"), &r(&[(5, "Resident Evil 4"), (6, "Resident Evil 4 (2005)")])), Some(5));
        // another game of the series is not this game
        assert_eq!(pick_app(&game_key("Ratchet & Clank 2"), &r(&[(7, "Ratchet & Clank: Rift Apart")])), None);
        assert_eq!(pick_app(&game_key("Twilight Princess"), &r(&[(8, "Princess Maker 2")])), None);
        // very short names need an exact match
        assert_eq!(pick_app(&game_key("FTL"), &r(&[(9, "FTL: Faster Than Light")])), None);
    }
}
