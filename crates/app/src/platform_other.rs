//! Stand-ins for the Win32 helpers on macOS and Linux: no acrylic backdrop and no
//! hide-to-tray yet, so these do nothing and `hwnd` reports no handle.
#![allow(dead_code)]
use gpui_kit::Window;

pub type HWND = isize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop {
    None,
    Mica,
    Acrylic,
    MicaAlt,
}

pub fn hwnd(_window: &Window) -> Option<HWND> {
    None
}
pub fn apply_backdrop(_window: &Window, _backdrop: Backdrop, _dark: bool) {}
pub fn hide(_h: HWND) {}
pub fn show(_h: HWND) {}

// The overlay needs Win32: elsewhere it never shows, and no key is registered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl Rect {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}
pub fn set_click_through(_h: HWND, _on: bool) {}
pub fn main_window_of(_pids: &[u32]) -> Option<HWND> {
    None
}
pub fn show_inactive(_h: HWND) {}
pub fn no_frame(_h: HWND) {}
pub fn pid_of(_h: HWND) -> u32 {
    0
}
pub fn foreground() -> Option<HWND> {
    None
}
pub fn activate(_h: HWND) {}
pub fn give_back(_h: HWND) {}
pub fn window_rect(_h: HWND) -> Option<Rect> {
    None
}
pub fn client_rect(_h: HWND) -> Option<Rect> {
    None
}
pub fn monitor_of(_h: HWND) -> Option<Rect> {
    None
}
pub fn scale_of(_h: HWND) -> f32 {
    1.
}
pub fn place(_h: HWND, _r: Rect) {}
pub struct Hotkey {
    pub presses: std::sync::mpsc::Receiver<()>,
}
impl Hotkey {
    pub fn register(_combo: &str) -> Result<Hotkey, String> {
        Err("the overlay is only available on Windows".into())
    }
}
pub struct Follower;
impl Follower {
    pub fn start(_game: HWND, _overlay: HWND, _place: Box<dyn Fn(Rect) -> Rect + Send>) -> Option<Follower> {
        None
    }
}
pub fn parse_hotkey(_text: &str) -> Option<(u32, u32)> {
    None
}
