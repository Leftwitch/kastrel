//! Colours and component-theme setup (dark, translucent, Material-like).
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub window: Hsla,
    pub sidebar: Hsla,
    pub content: Hsla,
    pub surface: Hsla,
    pub surface_hover: Hsla,
    pub surface_active: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub dim: Hsla,
    pub accent: Hsla,
    pub accent_fg: Hsla,
    pub accent_soft: Hsla,
    pub danger: Hsla,
    pub warning: Hsla,
    pub info: Hsla,
    pub popover: Hsla,
    pub dark: bool,
}

fn rgba_f(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    Rgba { r: r as f32 / 255., g: g as f32 / 255., b: b as f32 / 255., a }.into()
}

pub fn accent_color(name: &str) -> (u8, u8, u8) {
    match name {
        "blue" => (96, 165, 250),
        "purple" => (167, 139, 250),
        "orange" => (251, 146, 60),
        "pink" => (244, 114, 182),
        "teal" => (45, 212, 191),
        _ => (92, 219, 92),
    }
}

impl Palette {
    pub fn new(dark: bool, accent: &str, transparent: bool) -> Self {
        let (ar, ag, ab) = accent_color(accent);
        let t = |a: f32| if transparent { a } else { 1.0 };
        if dark {
            Self {
                window: rgba_f(14, 16, 20, t(0.30)),
                sidebar: rgba_f(30, 34, 41, t(0.40)),
                content: rgba_f(10, 12, 15, t(0.22)),
                surface: rgba_f(255, 255, 255, 0.045),
                surface_hover: rgba_f(255, 255, 255, 0.075),
                surface_active: rgba_f(255, 255, 255, 0.11),
                border: rgba_f(255, 255, 255, 0.07),
                text: rgba_f(232, 234, 237, 1.0),
                muted: rgba_f(160, 166, 174, 1.0),
                dim: rgba_f(110, 116, 126, 1.0),
                accent: rgba_f(ar, ag, ab, 1.0),
                accent_fg: rgba_f(10, 20, 10, 1.0),
                accent_soft: rgba_f(ar, ag, ab, 0.16),
                danger: rgba_f(248, 113, 113, 1.0),
                warning: rgba_f(251, 191, 36, 1.0),
                info: rgba_f(96, 165, 250, 1.0),
                popover: rgba_f(32, 36, 43, 0.98),
                dark,
            }
        } else {
            Self {
                window: rgba_f(243, 245, 248, t(0.70)),
                sidebar: rgba_f(255, 255, 255, t(0.55)),
                content: rgba_f(250, 251, 252, t(0.45)),
                surface: rgba_f(0, 0, 0, 0.035),
                surface_hover: rgba_f(0, 0, 0, 0.06),
                surface_active: rgba_f(0, 0, 0, 0.09),
                border: rgba_f(0, 0, 0, 0.08),
                text: rgba_f(24, 26, 30, 1.0),
                muted: rgba_f(90, 96, 104, 1.0),
                dim: rgba_f(140, 146, 154, 1.0),
                accent: rgba_f((ar as f32 * 0.7) as u8, (ag as f32 * 0.7) as u8, (ab as f32 * 0.7) as u8, 1.0),
                accent_fg: rgba_f(255, 255, 255, 1.0),
                accent_soft: rgba_f(ar, ag, ab, 0.18),
                danger: rgba_f(220, 38, 38, 1.0),
                warning: rgba_f(217, 119, 6, 1.0),
                info: rgba_f(37, 99, 235, 1.0),
                popover: rgba_f(252, 252, 253, 0.98),
                dark,
            }
        }
    }
}

/// Apply the palette to gpui-component's global theme.
pub fn apply(p: &Palette, cx: &mut App) {
    Theme::change(if p.dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    let t = Theme::global_mut(cx);
    let c = &mut t.colors;
    let clear = hsla(0., 0., 0., 0.);
    c.background = clear;
    c.title_bar = clear;
    c.title_bar_border = clear;
    c.sidebar = clear;
    c.foreground = p.text;
    c.muted_foreground = p.muted;
    c.border = p.border;
    c.input = p.border;
    c.primary = p.accent;
    c.primary_hover = p.accent.opacity(0.88);
    c.primary_active = p.accent.opacity(0.78);
    c.primary_foreground = p.accent_fg;
    c.button_primary = p.accent;
    c.button_primary_hover = p.accent.opacity(0.88);
    c.button_primary_active = p.accent.opacity(0.78);
    c.button_primary_foreground = p.accent_fg;
    c.button_secondary = p.surface_active;
    c.button_secondary_hover = p.surface_hover;
    c.button_secondary_foreground = p.text;
    c.button = p.surface;
    c.button_hover = p.surface_hover;
    c.button_active = p.surface_active;
    c.button_foreground = p.text;
    c.ring = p.accent.opacity(0.6);
    c.caret = p.accent;
    c.selection = p.accent.opacity(0.3);
    c.popover = p.popover;
    c.popover_foreground = p.text;
    c.accent = p.surface_active;
    c.accent_foreground = p.text;
    c.list = clear;
    c.list_hover = p.surface_hover;
    c.list_active = p.accent_soft;
    c.list_active_border = p.accent;
    c.switch = p.surface_active;
    c.secondary = p.surface;
    c.secondary_hover = p.surface_hover;
    c.secondary_active = p.surface_active;
    c.secondary_foreground = p.text;
    c.tab_bar = clear;
    c.tab = clear;
    c.tab_active = p.surface_active;
    c.tab_active_foreground = p.text;
    c.tab_foreground = p.muted;
    c.progress_bar = p.accent;
    c.slider_bar = p.accent;
    c.slider_thumb = p.accent;
    c.link = p.accent;
    c.link_hover = p.accent.opacity(0.85);
    c.scrollbar = clear;
    c.danger = p.danger;
    c.warning = p.warning;
    c.info = p.info;
    c.success = p.accent;
    t.tokens = gpui_kit::component::ThemeTokens::from(&t.colors);
    // dialogs paint `tokens.background`; keep them opaque while the window itself stays translucent
    t.tokens.background = p.popover.into();
    t.radius = px(8.);
    t.radius_lg = px(14.);
    t.shadow = true;
}
