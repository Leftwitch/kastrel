#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod archipelago;
mod companion;
mod death_note;
mod dialogs;
mod i18n;
mod images;
mod instance;
mod logo;
mod crop;
mod profile_images;
mod pages;
#[cfg(windows)]
mod platform_win;
#[cfg(not(windows))]
#[path = "platform_other.rs"]
mod platform_win;
mod state;
mod theme;
#[cfg(windows)]
mod tray;
#[cfg(not(windows))]
#[path = "tray_other.rs"]
mod tray;
mod widgets;
mod updates;
mod workspace;

use gpui_kit::component::TitleBar;
use gpui_kit::*;
use workspace::Workspace;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(debug_assertions)]
    if args.first().map(String::as_str) == Some("--companion-preview") {
        companion::preview(&args[1..]);
        return;
    }
    let app_dir = kastrel_core::paths::Paths::default_app_dir();
    let other_instance = match args.iter().position(|a| a == kastrel_core::update::AFTER_UPDATE_ARG) {
        Some(i) => {
            args.remove(i);
            instance::wait_for_previous(std::time::Duration::from_secs(15))
        }
        None => instance::already_running(),
    };
    if other_instance {
        instance::forward(&app_dir, &args);
        return;
    }
    kastrel_core::update::cleanup();
    if let Err(e) = kastrel_core::paths::Paths::migrate_legacy_app_dir() {
        log::warn!("could not move the old JustModMan folder: {e}");
    }
    let _ = std::fs::create_dir_all(&app_dir);
    // Register ror2mm:// if nobody handles it yet, or if it still points to the old JustModMan exe.
    let stale = |cmd: &str| cmd.to_lowercase().contains("justmodman.exe");
    if kastrel_core::protocol::registered_command().is_none_or(|c| stale(&c)) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = kastrel_core::protocol::register(&exe);
        }
    }
    let mut settings = kastrel_core::settings::GlobalSettings::load(&app_dir);
    if !app_dir.join("settings.json").exists() {
        settings.locale = if i18n::system_locale().to_lowercase().starts_with("de") { "de".into() } else { "en".into() };
        let _ = settings.save(&app_dir);
    }
    i18n::set_locale(&settings.locale);

    gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(move |cx| {
        gpui_kit::init(cx);
        workspace::bind_keys(cx);
        pages::configs::bind(cx);
        pages::browse::bind(cx);
        let mut opts = TitleBar::window_options();
        opts.window_background = WindowBackgroundAppearance::MicaBackdrop;
        if let Some(t) = opts.titlebar.as_mut() {
            t.title = Some("Kastrel".into());
        }
        opts.window_min_size = Some(size(px(960.), px(600.)));
        let bounds = Bounds::centered(None, size(px(settings.window_width.max(960.)), px(settings.window_height.max(600.))), cx);
        opts.window_bounds = Some(if settings.window_maximized { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) });
        let transparent = settings.transparency;
        let dark = settings.dark_theme;
        let args2 = args.clone();
        let (main_window, ws) = gpui_kit::open_window(opts, cx, move |window, cx| {
            window.on_next_frame(move |w, _| {
                platform_win::apply_backdrop(w, if transparent { platform_win::Backdrop::Acrylic } else { platform_win::Backdrop::Mica }, dark)
            });
            cx.new(|cx| Workspace::new(window, cx, args2))
        })
        .expect("failed to open window");
        let _ = ws;
        // the companion window may still be open: closing the main window ends the app anyway
        cx.on_window_closed(move |cx, _| {
            if !cx.windows().contains(&main_window) {
                cx.quit();
            }
        })
        .detach();
    });
}
