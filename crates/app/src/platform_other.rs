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
