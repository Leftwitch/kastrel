//! Thin Win32 helpers (backdrop, show/hide) operating on GPUI's HWND.
#![allow(unsafe_code)]
use gpui_kit::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::HWND;

pub fn hwnd(window: &Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
        _ => None,
    }
}

/// Backdrop kinds for DWMWA_SYSTEMBACKDROP_TYPE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backdrop { None = 1, Mica = 2, Acrylic = 3, MicaAlt = 4 }

pub fn apply_backdrop(window: &Window, backdrop: Backdrop, dark: bool) {
    use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
    use windows_sys::Win32::UI::Controls::MARGINS;
    let Some(h) = hwnd(window) else { return };
    unsafe {
        let dark_v: i32 = dark as i32;
        DwmSetWindowAttribute(h, 20, &dark_v as *const _ as _, 4); // DWMWA_USE_IMMERSIVE_DARK_MODE
        let v: i32 = backdrop as i32;
        DwmSetWindowAttribute(h, 38, &v as *const _ as _, 4); // DWMWA_SYSTEMBACKDROP_TYPE
        let m = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
        DwmExtendFrameIntoClientArea(h, &m);
        let round: i32 = 2; // DWMWCP_ROUND
        DwmSetWindowAttribute(h, 33, &round as *const _ as _, 4);
    }
}

pub fn hide(h: HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    unsafe { ShowWindow(h, SW_HIDE) };
}

pub fn show(h: HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW, IsIconic};
    unsafe {
        ShowWindow(h, SW_SHOW);
        if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); }
        SetForegroundWindow(h);
    }
}
