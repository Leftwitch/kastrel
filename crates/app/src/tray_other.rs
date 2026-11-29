//! No tray icon on macOS and Linux yet (the window stays open while a game runs).
#![allow(dead_code)]

pub struct Tray;

pub enum TrayAction {
    Show,
    Quit,
}

impl Tray {
    pub fn new(_tooltip: &str, _accent: (u8, u8, u8)) -> Option<Self> {
        None
    }
    pub fn poll(&self) -> Option<TrayAction> {
        None
    }
}
