//! Persisted settings (same fields/defaults as r2modman, stored as JSON files).
use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GlobalSettings {
    pub dark_theme: bool,
    /// Data folder override; empty => default.
    pub data_directory: String,
    pub expanded_cards: bool,
    pub funky_mode_enabled: bool,
    pub ignore_cache: bool,
    pub steam_directory: Option<String>,
    /// settingsIdentifier of the last game.
    pub last_selected_game: Option<String>,
    pub favourite_games: Vec<String>,
    pub default_game: Option<String>,
    pub default_store: Option<String>,
    pub preview_panel_width: f32,
    pub locale: String,
    // ---- Kastrel extras ----
    /// Hide to tray while a game is running and restore when it exits.
    pub tray_while_playing: bool,
    /// Closing the window keeps the app in the tray.
    pub close_to_tray: bool,
    /// Games the user added manually (settingsIdentifier) although not detected.
    pub manual_games: Vec<String>,
    /// Games hidden from the sidebar.
    pub hidden_games: Vec<String>,
    pub show_all_games: bool,
    pub accent: String,
    pub transparency: bool,
    pub r2modman_import_offered: bool,
    pub window_width: f32,
    pub window_height: f32,
    pub window_maximized: bool,
    /// Per-game mod storage folder (internal folder name -> path), e.g. on another drive.
    pub game_storage: std::collections::HashMap<String, String>,
    /// Sidebar shown as a narrow icon rail.
    pub sidebar_collapsed: bool,
    /// Look for a new release on start (at most once a day).
    pub check_updates: bool,
    /// Unix time of the last update check.
    pub last_update_check: i64,
    /// Release tag the user chose to skip.
    pub skipped_update: String,
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            dark_theme: true,
            data_directory: String::new(),
            expanded_cards: false,
            funky_mode_enabled: false,
            ignore_cache: false,
            steam_directory: None,
            last_selected_game: None,
            favourite_games: vec![],
            default_game: None,
            default_store: None,
            preview_panel_width: 450.0,
            locale: "en".into(),
            tray_while_playing: true,
            close_to_tray: false,
            manual_games: vec![],
            hidden_games: vec![],
            show_all_games: false,
            accent: "green".into(),
            transparency: true,
            r2modman_import_offered: false,
            window_width: 1280.0,
            window_height: 800.0,
            window_maximized: false,
            game_storage: Default::default(),
            sidebar_collapsed: false,
            check_updates: true,
            last_update_check: 0,
            skipped_update: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SortBy {
    #[default]
    Custom,
    ModName,
    Author,
    InstallDate,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SortDirection {
    #[default]
    Standard,
    Reverse,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DisabledPosition {
    None,
    #[default]
    Custom,
    First,
    Last,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GameSettings {
    pub game_directory: Option<String>,
    pub installed_disable_position: DisabledPosition,
    pub installed_sort_by: SortBy,
    pub installed_sort_direction: SortDirection,
    pub last_selected_profile: String,
    pub launch_parameters: String,
    pub linked_files: Vec<String>,
    pub launch_type: String,
    pub last_selected_platform: Option<String>,
}

impl Default for GameSettings {
    fn default() -> Self {
        Self {
            game_directory: None,
            installed_disable_position: DisabledPosition::Custom,
            installed_sort_by: SortBy::Custom,
            installed_sort_direction: SortDirection::Standard,
            last_selected_profile: "Default".into(),
            launch_parameters: String::new(),
            linked_files: vec![],
            launch_type: "Auto".into(),
            last_selected_platform: None,
        }
    }
}

fn read_json<T: for<'de> Deserialize<'de> + Default>(p: &PathBuf) -> T {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok()).unwrap_or_default()
}

fn write_json<T: Serialize>(p: &PathBuf, v: &T) -> crate::Result<()> {
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(v)?)?;
    std::fs::rename(&tmp, p)?;
    Ok(())
}

impl GlobalSettings {
    pub fn load(app_dir: &std::path::Path) -> Self {
        read_json(&app_dir.join("settings.json"))
    }
    pub fn save(&self, app_dir: &std::path::Path) -> crate::Result<()> {
        write_json(&app_dir.join("settings.json"), self)
    }
}

impl GameSettings {
    pub fn load(paths: &Paths, settings_identifier: &str) -> Self {
        read_json(&paths.game_settings_dir().join(format!("{settings_identifier}.json")))
    }
    pub fn save(&self, paths: &Paths, settings_identifier: &str) -> crate::Result<()> {
        write_json(&paths.game_settings_dir().join(format!("{settings_identifier}.json")), self)
    }
}
