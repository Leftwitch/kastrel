//! Settings page (global + per-game), searchable and grouped by category.
use crate::i18n::tr;
use crate::state::*;
use crate::widgets::*;
use crate::workspace::*;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::Sizable;
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::component::Disableable as _;
use kastrel_core::{fsutil, misc, thunderstore, Error};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    All,
    Game,
    Profile,
    Appearance,
    Mods,
    Data,
    Behaviour,
    Archipelago,
    /// The Archipelago settings of one game, on that game's settings page.
    GameArchipelago,
    Debugging,
}

impl Category {
    const ALL: [Category; 9] = [Category::All, Category::Game, Category::Profile, Category::Mods, Category::Appearance, Category::Behaviour, Category::Archipelago, Category::Data, Category::Debugging];
    fn label(&self) -> &'static str {
        match self {
            Category::All => tr("All"),
            Category::Game => tr("Game"),
            Category::Profile => tr("Profile"),
            Category::Appearance => tr("Appearance"),
            Category::Mods => tr("Mods & cache"),
            Category::Data => tr("Data & folders"),
            Category::Behaviour => tr("Behaviour"),
            Category::Archipelago | Category::GameArchipelago => tr("Archipelago"),
            Category::Debugging => tr("Debugging"),
        }
    }
    fn icon(&self) -> IconName {
        match self {
            Category::All => IconName::LayoutDashboard,
            Category::Game => IconName::Gamepad2,
            Category::Profile => IconName::Layers,
            Category::Appearance => IconName::Palette,
            Category::Mods => IconName::Package,
            Category::Data => IconName::HardDrive,
            Category::Behaviour => IconName::SlidersHorizontal,
            Category::Archipelago | Category::GameArchipelago => IconName::Globe,
            Category::Debugging => IconName::Wrench,
        }
    }
}

pub struct SettingsState {
    pub search: Entity<InputState>,
    pub category: Category,
    pub exporting: bool,
    pub exported_code: Option<String>,
    pub import_pending: Option<(PathBuf, kastrel_core::export::ExportFormat)>,
    pub importing: Option<String>,
    pub local_import_pending: Option<PathBuf>,
}

impl SettingsState {
    pub fn new(window: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(tr("Search settings  (Ctrl+F)")));
        cx.subscribe(&search, |_, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify()
            }
        })
        .detach();
        Self { search, category: Category::All, exporting: false, exported_code: None, import_pending: None, importing: None, local_import_pending: None }
    }
}

struct Entry {
    cat: Category,
    title: String,
    desc: String,
    control: AnyElement,
}

/// Buttons side by side of which one is chosen.
fn segments(id: &'static str, p: &crate::theme::Palette, items: Vec<(String, bool, Box<dyn Fn(&mut Workspace, &mut Context<Workspace>)>)>, cx: &mut Context<Workspace>) -> Div {
    let mut row = div().flex().flex_wrap().items_center().gap_1().p_0p5().rounded(px(8.)).bg(p.surface);
    for (i, (label, on, pick)) in items.into_iter().enumerate() {
        row = row.child(Button::new((id, i)).small().when(on, |b| b.primary()).when(!on, |b| b.ghost()).label(label).on_click(cx.listener(move |this, _, _, cx| {
            pick(this, cx);
            cx.notify()
        })));
    }
    row
}

impl Workspace {
    /// The Archipelago settings: app-wide defaults in the app's settings, and the current
    /// game's own choices (or "as the app") on the game's settings page.
    fn archipelago_entries(&mut self, cx: &mut Context<Self>) -> Vec<Entry> {
        use crate::archipelago::KeyScope;
        use kastrel_core::archipelago::CompanionForm;
        let p = self.pal;
        let mut v = vec![];
        let form_name = |f: CompanionForm| match f {
            CompanionForm::Overlay => tr("Overlay"),
            CompanionForm::Window => tr("Window"),
            CompanionForm::Off => tr("Off"),
        };
        // the overlay (and with it its key and the DeathLink notes) exists on Windows only
        let overlay = crate::archipelago::OVERLAY_AVAILABLE;
        let shown = |f: CompanionForm| if f == CompanionForm::Overlay && !overlay { CompanionForm::Window } else { f };
        let forms: Vec<CompanionForm> = [CompanionForm::Overlay, CompanionForm::Window, CompanionForm::Off].into_iter().filter(|f| overlay || *f != CompanionForm::Overlay).collect();
        // ---- app-wide
        let app_form = shown(CompanionForm::from_name(&self.settings.companion_form));
        v.push(Entry {
            cat: Category::Archipelago,
            title: tr("Companion while playing").into(),
            desc: if overlay {
                tr("How the Archipelago companion shows up while you play: as an overlay over the game, called up with the key below, as a window of its own that opens with the game, or not by itself. A game can choose differently in its own settings.").into()
            } else {
                tr("How the Archipelago companion shows up while you play: as a window of its own that opens with the game, or not by itself. A game can choose differently in its own settings.").into()
            },
            control: segments("ap-form", &p, forms.iter().map(|f| {
                let f = *f;
                (form_name(f).to_string(), app_form == f, Box::new(move |this: &mut Workspace, _: &mut Context<Workspace>| {
                    this.settings.companion_form = f.name().into();
                    this.save_settings();
                    this.register_overlay_key();
                }) as Box<dyn Fn(&mut Workspace, &mut Context<Workspace>)>)
            }).collect(), cx).into_any_element(),
        });
        if overlay {
            let app_key = self.settings.overlay.hotkey.clone();
            v.push(Entry {
                cat: Category::Archipelago,
                title: tr("Overlay key").into(),
                desc: match (&self.overlay_key_error, self.overlay_key_recording) {
                    (Some(e), _) => e.clone(),
                    _ => tr("Shows and hides the overlay over a running game. Click the key and press another combination to change it. Works when the game runs in a window or borderless fullscreen, not in exclusive fullscreen.").into(),
                },
                control: self.key_recorder(KeyScope::App, app_key, cx).into_any_element(),
            });
            v.push(Entry {
                cat: Category::Archipelago,
                title: tr("DeathLink notes").into(),
                desc: tr("When someone in the Archipelago room dies with DeathLink, a short note shows who it was, in the bottom left corner of the game. It needs DeathLink to be on in your game.").into(),
                control: Switch::new("deathlink-sw").checked(self.settings.deathlink_notes).on_click(cx.listener(|this, c: &bool, _, cx| {
                    this.settings.deathlink_notes = *c;
                    this.save_settings();
                    cx.notify()
                })).into_any_element(),
            });
        }
        // ---- the current game, where it has Archipelago support
        if self.game.is_none() || self.ap_recipe().is_none() {
            return v;
        }
        let like_app = |what: &str| format!("{} ({what})", tr("As the app"));
        let game_form = self.game_settings.companion_form.as_deref().map(|n| shown(CompanionForm::from_name(n)));
        let mut items: Vec<(String, bool, Box<dyn Fn(&mut Workspace, &mut Context<Workspace>)>)> = vec![(like_app(form_name(app_form)), game_form.is_none(), Box::new(|this: &mut Workspace, _: &mut Context<Workspace>| {
            this.game_settings.companion_form = None;
            this.save_game_settings();
            this.register_overlay_key();
        }))];
        for f in forms.iter().copied() {
            items.push((form_name(f).to_string(), game_form == Some(f), Box::new(move |this: &mut Workspace, _: &mut Context<Workspace>| {
                this.game_settings.companion_form = Some(f.name().into());
                this.save_game_settings();
                this.register_overlay_key();
            })));
        }
        v.push(Entry {
            cat: Category::GameArchipelago,
            title: tr("Archipelago companion while playing").into(),
            desc: tr("For this game only. \"As the app\" follows the app's Archipelago settings.").into(),
            control: segments("ap-game-form", &p, items, cx).into_any_element(),
        });
        if !overlay {
            return v;
        }
        let own_key = self.game_settings.overlay_hotkey.clone();
        let shown_key = self.overlay_hotkey();
        v.push(Entry {
            cat: Category::GameArchipelago,
            title: tr("Overlay key").into(),
            desc: match (&self.overlay_key_error, &own_key) {
                (Some(e), _) => e.clone(),
                (None, Some(_)) => tr("A key of its own for this game.").into(),
                (None, None) => tr("The app's key. Click it and press another combination to give this game a key of its own.").into(),
            },
            control: div()
                .flex()
                .items_center()
                .gap_2()
                .child(self.key_recorder(KeyScope::Game, shown_key, cx))
                .when(own_key.is_some(), |d| {
                    d.child(Button::new("ap-game-key-reset").small().ghost().label(tr("Use the app's key")).on_click(cx.listener(|this, _, _, cx| {
                        this.game_settings.overlay_hotkey = None;
                        this.save_game_settings();
                        this.overlay_key_changed(cx);
                    })))
                })
                .into_any_element(),
        });
        let game_notes = self.game_settings.deathlink_notes;
        let on_off = |b: bool| if b { tr("On") } else { tr("Off") };
        let mut items: Vec<(String, bool, Box<dyn Fn(&mut Workspace, &mut Context<Workspace>)>)> = vec![(like_app(on_off(self.settings.deathlink_notes)), game_notes.is_none(), Box::new(|this: &mut Workspace, _: &mut Context<Workspace>| {
            this.game_settings.deathlink_notes = None;
            this.save_game_settings();
        }))];
        for b in [true, false] {
            items.push((on_off(b).to_string(), game_notes == Some(b), Box::new(move |this: &mut Workspace, _: &mut Context<Workspace>| {
                this.game_settings.deathlink_notes = Some(b);
                this.save_game_settings();
            })));
        }
        v.push(Entry {
            cat: Category::GameArchipelago,
            title: tr("DeathLink notes").into(),
            desc: tr("For this game only. \"As the app\" follows the app's Archipelago settings.").into(),
            control: segments("ap-game-notes", &p, items, cx).into_any_element(),
        });
        v
    }

    /// A key combination to click and then press anew; Esc keeps the old one.
    fn key_recorder(&self, scope: crate::archipelago::KeyScope, current: String, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = self.pal;
        let recording = self.overlay_key_recording == Some(scope);
        let focus = if scope == crate::archipelago::KeyScope::App { &self.overlay_key_focus } else { &self.game_key_focus };
        div()
            .id(if scope == crate::archipelago::KeyScope::App { "ovl-key" } else { "ovl-game-key" })
            .track_focus(focus)
            .h(px(30.))
            .min_w(px(150.))
            .px_3()
            .rounded(px(8.))
            .border_1()
            .border_color(if recording { p.accent } else { p.border })
            .bg(if recording { p.accent_soft } else { p.surface })
            .flex()
            .items_center()
            .justify_center()
            .gap_2()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .hover(|s| s.border_color(p.accent))
            .child(icon(IconName::Keyboard).size_4().text_color(if recording { p.accent } else { p.muted }))
            .child(if recording { tr("Press the keys…").to_string() } else { current })
            .on_click(cx.listener(move |this, _, window, cx| {
                this.overlay_key_error = None;
                if this.overlay_key_recording == Some(scope) {
                    this.overlay_key_recording = None;
                    this.register_overlay_key();
                } else {
                    this.overlay_key_recording = Some(scope);
                    // or pressing the current combination would call up the overlay
                    this.overlay_key = None;
                    let focus = if scope == crate::archipelago::KeyScope::App { this.overlay_key_focus.clone() } else { this.game_key_focus.clone() };
                    window.focus(&focus, cx);
                }
                cx.notify()
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if this.overlay_key_recording.is_some() {
                    cx.stop_propagation();
                    this.overlay_key_typed(&ev.keystroke, cx);
                }
            }))
    }
}

impl Workspace {
    fn path_row(&self, label: &str, path: Option<PathBuf>, id: &'static str) -> Div {
        let p = self.pal;
        let has = path.as_ref().map(|x| x.exists()).unwrap_or(false);
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().w(px(110.)).text_xs().text_color(p.dim).child(label.to_string()))
            .child(div().flex_1().min_w_0().px_2().py_1().rounded(px(6.)).bg(p.surface_active).text_xs().truncate().child(path.as_ref().map(|x| x.display().to_string()).unwrap_or_else(|| tr("Not set").into())))
            .when(has, |d| {
                let pth = path.clone().unwrap();
                d.child(Button::new(id).xsmall().ghost().icon(IconName::FolderOpen).tooltip(tr("Browse")).on_click(move |_, _, _| fsutil::open_path(&pth)))
            })
    }

    pub fn apply_appearance(&mut self, cx: &mut Context<Self>) {
        self.pal = crate::theme::Palette::new(self.settings.dark_theme, &self.settings.accent, self.settings.transparency);
        crate::theme::apply(&self.pal, cx);
        self.save_settings();
        cx.notify();
    }

    fn pick_game_folder(&mut self, cx: &mut Context<Self>) {
        let Some(g) = self.game.clone() else { return };
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(format!("Locate {} executable", g.display_name).into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(exe) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| {
                        let ok = if this.platform == "xbox-game-pass" {
                            fsutil::file_name(&exe).eq_ignore_ascii_case("gamelaunchhelper.exe")
                        } else {
                            kastrel_core::detect::validate_exe(&g, &exe)
                        };
                        if ok {
                            let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                            this.game_settings.game_directory = Some(dir.display().to_string());
                            this.save_game_settings();
                            this.toast(tr("Game folder updated"));
                        } else {
                            this.error(Error::new(
                                format!("Failed to set the {} folder", g.display_name),
                                format!("The selected executable must be any of the following: {}", g.exe_names.join(", ")),
                            ));
                        }
                        cx.notify()
                    });
                }
            }
        })
        .detach();
    }

    fn pick_steam_folder(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(tr("Locate Steam executable").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(exe) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| {
                        let n = fsutil::file_name(&exe).to_lowercase();
                        if n == "steam.exe" || n == "steam.sh" {
                            let dir = exe.parent().map(|p| p.display().to_string());
                            this.settings.steam_directory = dir.clone();
                            this.save_settings();
                            this.installed = std::sync::Arc::new(kastrel_core::detect::Installed::scan(dir.as_deref(), false));
                            this.rebuild_games();
                            this.toast(tr("Steam folder updated"));
                        } else {
                            this.error(Error::new(tr("Failed to set the Steam folder"), tr("The Steam executable (steam.exe) was not selected.")));
                        }
                        cx.notify()
                    });
                }
            }
        })
        .detach();
    }

    fn pick_data_folder(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some(tr("Select data folder").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(dir) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| this.set_data_folder(dir, cx));
                }
            }
        })
        .detach();
    }

    pub fn set_data_folder(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        let empty = std::fs::read_dir(&dir).map(|mut d| d.next().is_none()).unwrap_or(true);
        let marker = fsutil::find_child_ci(&dir, ".ddir.mm").is_some();
        let is_r2 = dir == kastrel_core::paths::Paths::r2modman_dir();
        let is_default = dir == self.paths.app_dir.join("data");
        if !(empty || marker || is_r2 || is_default) {
            self.error(Error::new(tr("Selected folder is not empty"), "Choose an empty folder, an existing Kastrel/r2modman data folder, or r2modman's folder."));
            cx.notify();
            return;
        }
        if !is_r2 && !is_default {
            let _ = std::fs::write(dir.join(".ddir.mm"), "");
        }
        self.settings.data_directory = if is_default { String::new() } else { dir.display().to_string() };
        self.save_settings();
        let roots = self.paths.game_roots.clone();
        self.paths = kastrel_core::paths::Paths::new(dir, self.paths.app_dir.clone());
        self.paths.game_roots = roots;
        self.packages.clear();
        if let Some(g) = self.game.clone() {
            self.game = None;
            if let Some(i) = self.games.iter().position(|e| e.game.settings_identifier == g.settings_identifier) {
                self.select_game(i, cx);
            }
        }
        self.toast(tr("Data folder changed"));
        cx.notify();
    }

    pub fn import_r2modman(&mut self, cx: &mut Context<Self>) {
        let src = kastrel_core::paths::Paths::r2modman_dir();
        let dst = self.paths.root.clone();
        if src == dst {
            self.toast("Already using r2modman's data folder");
            return;
        }
        let tx = self.tx.clone();
        let sid = self.sid();
        std::thread::spawn(move || {
            let mut n = 0;
            for game in fsutil::children(&src).into_iter().filter(|p| p.join("profiles").is_dir()) {
                let gname = fsutil::file_name(&game);
                for prof in fsutil::children(&game.join("profiles")).into_iter().filter(|p| p.is_dir()) {
                    let pname = fsutil::file_name(&prof);
                    let mut target = dst.join(&gname).join("profiles").join(&pname);
                    if target.exists() {
                        target = dst.join(&gname).join("profiles").join(format!("{pname} (r2modman)"));
                        if target.exists() {
                            continue;
                        }
                    }
                    if fsutil::copy_folder(&prof, &target).is_ok() {
                        n += 1;
                    }
                }
                // copy only the cache entries the profiles reference (the full cache can be huge)
                let cache = game.join("cache");
                for prof in fsutil::children(&game.join("profiles")).into_iter().filter(|p| p.is_dir()) {
                    for m in kastrel_core::manifest::read_mod_list(&prof).unwrap_or_default() {
                        let v = m.version.to_string();
                        let src_c = cache.join(&m.name).join(&v);
                        let dst_c = dst.join(&gname).join("cache").join(&m.name).join(&v);
                        if src_c.is_dir() && !dst_c.exists() {
                            let _ = fsutil::copy_folder(&src_c, &dst_c);
                        }
                    }
                }
            }
            let _ = tx.send(Msg::Toast(format!("Imported {n} profiles from r2modman")));
            let _ = tx.send(Msg::ProfilesChanged { game: sid, select: None });
        });
        self.toast("Copying r2modman profiles in the background…");
        cx.notify();
    }

    fn entries(&mut self, cx: &mut Context<Self>) -> Vec<Entry> {
        let p = self.pal;
        let ws = cx.entity();
        let mut v: Vec<Entry> = vec![];
        let has_game = self.game.is_some();
        // ---------------- Game
        if let Some(g) = self.game.clone() {
            let dir = self.game_dir();
            let platforms = g.platforms();
            let cur_platform = self.platform.clone();
            v.push(Entry {
                cat: Category::Game,
                title: tr("Game folder").into(),
                desc: tr("Detected automatically. Change it only if the game is installed somewhere Kastrel cannot find.").into(),
                control: div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.path_row(tr("Game folder"), dir.clone(), "br-game"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(Button::new("set-game").small().ghost().label(tr("Change…")).on_click(cx.listener(|this, _, _, cx| this.pick_game_folder(cx))))
                            .when(self.game_settings.game_directory.is_some(), |d| {
                                d.child(Button::new("reset-game").small().ghost().label(tr("Use detected folder")).on_click(cx.listener(|this, _, _, cx| {
                                    this.game_settings.game_directory = None;
                                    this.save_game_settings();
                                    cx.notify()
                                })))
                            }),
                    )
                    .into_any_element(),
            });
            v.push(Entry {
                cat: Category::Game,
                title: tr("Store / platform").into(),
                desc: tr("Which store manages your game. This decides how the game is launched.").into(),
                control: Button::new("platform")
                    .small()
                    .outline()
                    .label(kastrel_core::ecosystem::platform_label(&cur_platform))
                    .icon(IconName::ChevronDown)
                    .dropdown_menu({
                        let ws = ws.clone();
                        move |menu, _, _| {
                            let mut menu = menu;
                            for pl in &platforms {
                                let ws = ws.clone();
                                let pl2 = pl.clone();
                                menu = menu.item(PopupMenuItem::new(format!("{}{}", kastrel_core::ecosystem::platform_label(pl), if pl == "steam-direct" { " (direct exe)" } else { "" })).checked(*pl == cur_platform).on_click(move |_, _, cx| {
                                    ws.update(cx, |this, cx| {
                                        this.platform = pl2.clone();
                                        this.game_settings.last_selected_platform = Some(pl2.clone());
                                        this.save_game_settings();
                                        cx.notify()
                                    })
                                }));
                            }
                            menu
                        }
                    })
                    .into_any_element(),
            });
            if self.platform.starts_with("steam") {
                v.push(Entry {
                    cat: Category::Game,
                    title: tr("Steam folder").into(),
                    desc: tr("The folder containing steam.exe. Found automatically via the registry.").into(),
                    control: div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(self.path_row(tr("Steam folder"), self.installed.steam_dir.clone(), "br-steam"))
                        .child(Button::new("set-steam").small().ghost().label(tr("Change…")).on_click(cx.listener(|this, _, _, cx| this.pick_steam_folder(cx))))
                        .into_any_element(),
                });
            }
            let modded = self.modded_args_string().unwrap_or_else(|| "(available after installing a mod loader)".into());
            v.push(Entry {
                cat: Category::Game,
                title: tr("Launch arguments").into(),
                desc: format!("{} {}", tr("Custom arguments added when starting the game. Current:"), if self.game_settings.launch_parameters.is_empty() { tr("none") } else { &self.game_settings.launch_parameters }),
                control: div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_xs().text_color(p.dim).child(format!("Modded: {modded}")))
                    .child(Button::new("launch-args").small().ghost().icon(IconName::SquareTerminal).label(tr("Set launch arguments…")).on_click(cx.listener(|_, _, window, cx| crate::dialogs::launch_args(cx.entity(), window, cx))))
                    .into_any_element(),
            });
            if self.platform.starts_with("steam") {
                v.push(Entry {
                    cat: Category::Game,
                    title: tr("Reset installation").into(),
                    desc: format!("{} ({})", tr("Fix problems caused by corrupted files or leftovers from manual modding. Deletes everything in the game folder and verifies the files through Steam."), g.steam_folder_name),
                    control: Button::new("reset-inst").small().danger().icon(IconName::RotateCw).label(tr("Reset installation…")).on_click(cx.listener(|_, _, window, cx| crate::dialogs::reset_installation(cx.entity(), window, cx))).into_any_element(),
                });
            }
        }
        // ---------------- Profile
        if has_game {
            let disabled = self.mods.iter().filter(|m| !m.enabled).count();
            let outdated = self.packages().map(|l| self.mods.iter().filter(|m| kastrel_core::deps::is_outdated(m, &l).is_some()).count()).unwrap_or(0);
            v.push(Entry {
                cat: Category::Profile,
                title: tr("Export profile").into(),
                desc: tr("Export your mod list and configs to share with friends, as a code or an .r2z file (compatible with r2modman).").into(),
                control: div()
                    .flex()
                    .gap_2()
                    .child(Button::new("exp-file").small().ghost().icon(IconName::File).label(tr("As a file…")).on_click(cx.listener(|this, _, _, cx| this.export_file(cx))))
                    .child(Button::new("exp-code").small().primary().icon(IconName::Share2).label(tr("As a code")).loading(self.set.exporting).on_click(cx.listener(|this, _, _, cx| this.export_code(cx))))
                    .into_any_element(),
            });
            v.push(Entry {
                cat: Category::Profile,
                title: tr("Change mod state").into(),
                desc: match disabled {
                    0 => tr("All of your mods are currently enabled.").into(),
                    n if n == self.mods.len() => tr("All of your mods are currently disabled.").into(),
                    1 => "You have 1 mod disabled.".into(),
                    n => format!("You have {n} mods disabled."),
                },
                control: div()
                    .flex()
                    .gap_2()
                    .child(Button::new("en-all").small().ghost().label(tr("Enable all mods")).on_click(cx.listener(|this, _, _, cx| {
                        let n = this.mods.iter().map(|m| m.name.clone()).collect();
                        this.set_enabled(n, true, true);
                        this.navigate(Page::Installed, cx)
                    })))
                    .child(Button::new("dis-all").small().ghost().label(tr("Disable all mods")).on_click(cx.listener(|this, _, _, cx| {
                        let n = this.mods.iter().map(|m| m.name.clone()).collect();
                        this.set_enabled(n, false, true);
                        this.navigate(Page::Installed, cx)
                    })))
                    .into_any_element(),
            });
            v.push(Entry {
                cat: Category::Profile,
                title: tr("Update all mods").into(),
                desc: match outdated {
                    0 => tr("All mods are up to date.").into(),
                    1 => "1 mod has an update available.".into(),
                    n => format!("{n} mods have an update available."),
                },
                control: Button::new("upd-all-s").small().primary().disabled(outdated == 0).label(tr("Update all mods")).on_click(cx.listener(|_, _, window, cx| crate::dialogs::update_all(cx.entity(), window, cx))).into_any_element(),
            });
            v.push(Entry {
                cat: Category::Profile,
                title: tr("Import local mod").into(),
                desc: tr("Install a mod offline from a .zip or .dll file. You can also drop files onto the window.").into(),
                control: Button::new("imp-local-s").small().ghost().icon(IconName::Import).label(tr("Import local mod…")).on_click(cx.listener(|this, _, _, cx| this.pick_local_mod(cx))).into_any_element(),
            });
        }
        // ---------------- Mods & cache
        let ignore = self.settings.ignore_cache;
        v.push(Entry {
            cat: Category::Mods,
            title: tr("Mod cache").into(),
            desc: if ignore { tr("Disabled: ignores the cache and re-downloads each time (mods are still written to the cache).").into() } else { tr("Enabled: reusing cached downloads (recommended).").into() },
            control: div()
                .flex()
                .items_center()
                .gap_3()
                .child(Switch::new("cache-sw").checked(!ignore).on_click(cx.listener(|this, c: &bool, _, cx| {
                    this.settings.ignore_cache = !*c;
                    this.save_settings();
                    cx.notify()
                })))
                .when(has_game, |d| {
                    d.child(Button::new("clean-cache").small().ghost().icon(IconName::Trash).label(tr("Clean cache")).tooltip(tr("Removes cached mods that aren't in any profile")).on_click(cx.listener(|this, _, _, cx| {
                        let paths = this.paths.clone();
                        let folder = this.folder();
                        let tx = this.tx.clone();
                        std::thread::spawn(move || match misc::clean_cache(&paths, &folder) {
                            Ok(b) => {
                                let _ = tx.send(Msg::Toast(format!("Cache cleaned, freed {}", fsutil::human_size(b))));
                            }
                            Err(e) => {
                                let _ = tx.send(Msg::Error(e));
                            }
                        });
                        cx.notify()
                    })))
                })
                .into_any_element(),
        });
        if let Some(g) = self.game.clone() {
            let s = self.sync.get(&g.settings_identifier).cloned().unwrap_or_default();
            let status = if let Some(l) = &s.label {
                l.clone()
            } else if let Some(e) = &s.error {
                format!("Error refreshing the mod list: {}", e.message)
            } else if let Some(l) = self.packages() {
                format!("{} {} · {} {}", l.len(), tr("mods"), tr("last updated"), l.updated.map(|u| u.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string()).unwrap_or_else(|| "never".into()))
            } else {
                tr("No mod list available").into()
            };
            v.push(Entry {
                cat: Category::Game,
                title: tr("Online mod list").into(),
                desc: format!("{} {status}", tr("Check for new mod releases, or clear the local copy.")),
                control: div()
                    .flex()
                    .gap_2()
                    .child(Button::new("ref-list").small().ghost().icon(IconName::RefreshCw).label(tr("Refresh")).loading(s.running).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(g) = this.game.clone() {
                            this.start_sync(&g, true);
                        }
                        cx.notify()
                    })))
                    .child(Button::new("del-list").small().ghost().icon(IconName::Trash).label(tr("Delete copy")).disabled(s.running).on_click(cx.listener(|this, _, _, cx| {
                        if let Some(g) = this.game.clone() {
                            thunderstore::reset_local(&this.paths.package_db_dir(), &g.settings_identifier);
                            this.packages.remove(&g.settings_identifier);
                            this.start_sync(&g, true);
                        }
                        cx.notify()
                    })))
                    .into_any_element(),
            });
        }
        v.push(Entry {
            cat: Category::Mods,
            title: tr("Preferred Thunderstore CDN").into(),
            desc: format!("Switch the CDN until the app is restarted. This might bypass issues with downloading mods. Current: {}.", thunderstore::cdn_label()),
            control: Button::new("cdn").small().ghost().label(tr("Toggle preferred CDN")).on_click(cx.listener(|this, _, _, cx| {
                let h = thunderstore::toggle_cdn();
                this.toast(format!("Now using {h}"));
                cx.notify()
            })).into_any_element(),
        });
        // ---------------- Appearance
        let loc = self.settings.locale.clone();
        v.push(Entry {
            cat: Category::Appearance,
            title: tr("Language").into(),
            desc: tr("Language of the user interface.").into(),
            control: Button::new("lang")
                .small()
                .outline()
                .icon(IconName::Globe)
                .label(crate::i18n::LOCALES.iter().find(|(c, _)| loc.starts_with(*c)).map(|(_, n)| *n).unwrap_or("English"))
                .dropdown_menu({
                    let ws = ws.clone();
                    move |menu, _, _| {
                        let mut menu = menu;
                        for (code, name) in crate::i18n::LOCALES {
                            let ws = ws.clone();
                            menu = menu.item(PopupMenuItem::new(format!("{name} ({code})")).checked(loc.starts_with(*code)).on_click(move |_, _, cx| {
                                ws.update(cx, |this, cx| {
                                    this.settings.locale = code.to_string();
                                    crate::i18n::set_locale(code);
                                    this.save_settings();
                                    cx.notify()
                                })
                            }));
                        }
                        menu
                    }
                })
                .into_any_element(),
        });
        let dark = self.settings.dark_theme;
        v.push(Entry {
            cat: Category::Appearance,
            title: tr("Theme").into(),
            desc: tr("Choose between a light or dark appearance.").into(),
            control: div()
                .flex()
                .gap_1()
                .child(Button::new("th-dark").small().when(dark, |b| b.primary()).when(!dark, |b| b.ghost()).icon(IconName::Moon).label(tr("Dark")).on_click(cx.listener(|this, _, _, cx| {
                    this.settings.dark_theme = true;
                    this.apply_appearance(cx)
                })))
                .child(Button::new("th-light").small().when(!dark, |b| b.primary()).when(dark, |b| b.ghost()).icon(IconName::Sun).label(tr("Light")).on_click(cx.listener(|this, _, _, cx| {
                    this.settings.dark_theme = false;
                    this.apply_appearance(cx)
                })))
                .into_any_element(),
        });
        let accent = self.settings.accent.clone();
        v.push(Entry {
            cat: Category::Appearance,
            title: tr("Accent colour").into(),
            desc: tr("Colour used for highlights and buttons.").into(),
            control: div()
                .flex()
                .gap_2()
                .children(["green", "blue", "purple", "teal", "orange", "pink"].into_iter().map(|a| {
                    let (r, g, b) = crate::theme::accent_color(a);
                    let sel = accent == a;
                    div()
                        .id(SharedString::from(format!("acc-{a}")))
                        .size(px(24.))
                        .rounded_full()
                        .cursor_pointer()
                        .bg(rgb(((r as u32) << 16) | ((g as u32) << 8) | b as u32))
                        .when(sel, |d| d.border_2().border_color(p.text))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings.accent = a.to_string();
                            this.apply_appearance(cx)
                        }))
                }))
                .into_any_element(),
        });
        let transp = self.settings.transparency;
        v.push(Entry {
            cat: Category::Appearance,
            title: tr("Transparency").into(),
            desc: tr("Use the translucent Windows acrylic backdrop.").into(),
            control: Switch::new("tr-sw").checked(transp).on_click(cx.listener(|this, c: &bool, window, cx| {
                this.settings.transparency = *c;
                crate::platform_win::apply_backdrop(window, if *c { crate::platform_win::Backdrop::Acrylic } else { crate::platform_win::Backdrop::Mica }, this.settings.dark_theme);
                this.apply_appearance(cx)
            })).into_any_element(),
        });
        let exp = self.settings.expanded_cards;
        v.push(Entry {
            cat: Category::Appearance,
            title: tr("Expand cards by default").into(),
            desc: tr("Show installed mod cards fully expanded rather than collapsed.").into(),
            control: Switch::new("exp-sw").checked(exp).on_click(cx.listener(|this, c: &bool, _, cx| {
                this.settings.expanded_cards = *c;
                this.save_settings();
                cx.notify()
            })).into_any_element(),
        });
        let funky = self.settings.funky_mode_enabled;
        v.push(Entry {
            cat: Category::Appearance,
            title: tr("Enable funky mode").into(),
            desc: tr("It's funky mode.").into(),
            control: Switch::new("funky-sw").checked(funky).on_click(cx.listener(|this, c: &bool, _, cx| {
                this.settings.funky_mode_enabled = *c;
                this.save_settings();
                cx.notify()
            })).into_any_element(),
        });
        // ---------------- Behaviour
        let auto_update = self.settings.check_updates;
        let release_build = kastrel_core::update::repo().is_some();
        let checking = matches!(self.update, UpdateState::Checking);
        v.push(Entry {
            cat: Category::Behaviour,
            title: tr("Updates").into(),
            desc: if release_build {
                format!("{} v{}. {}", tr("Installed version:"), kastrel_core::APP_VERSION, tr("Kastrel looks for a new release once a day and asks before installing it."))
            } else {
                format!("{} v{}. {}", tr("Installed version:"), kastrel_core::APP_VERSION, tr("This copy was built locally and does not update itself."))
            },
            control: div()
                .flex()
                .items_center()
                .gap_3()
                .when(release_build, |d| {
                    d.child(Switch::new("upd-sw").checked(auto_update).label(tr("Automatically")).on_click(cx.listener(|this, c: &bool, _, cx| {
                        this.settings.check_updates = *c;
                        this.save_settings();
                        cx.notify()
                    })))
                    .child(Button::new("upd-check").small().ghost().icon(IconName::RefreshCw).label(tr("Check now")).loading(checking).on_click(cx.listener(|this, _, _, cx| {
                        this.check_for_update(true);
                        cx.notify()
                    })))
                })
                .into_any_element(),
        });
        let tray = self.settings.tray_while_playing;
        v.push(Entry {
            cat: Category::Behaviour,
            title: tr("Minimise to tray while playing").into(),
            desc: tr("Hide Kastrel in the system tray while the game runs and reopen it automatically when the game closes.").into(),
            control: Switch::new("tray-sw").checked(tray).on_click(cx.listener(|this, c: &bool, _, cx| {
                this.settings.tray_while_playing = *c;
                this.save_settings();
                cx.notify()
            })).into_any_element(),
        });
        v.extend(self.archipelago_entries(cx));
        let registered = self.proto_registered;
        v.push(Entry {
            cat: Category::Behaviour,
            title: "\"Install with Mod Manager\" links".into(),
            desc: if registered { "Kastrel handles ror2mm:// links from thunderstore.io.".into() } else { "Another app (e.g. r2modman) currently handles ror2mm:// links.".into() },
            control: Button::new("reg-proto").small().when(registered, |b| b.ghost()).when(!registered, |b| b.primary()).label(if registered { tr("Registered ✓") } else { tr("Make Kastrel the handler") }).on_click(cx.listener(|this, _, _, cx| {
                if let Ok(exe) = std::env::current_exe() {
                    match kastrel_core::protocol::register(&exe) {
                        Ok(()) => {
                            this.proto_registered = true;
                            this.toast(tr("Kastrel now handles Thunderstore install links"))
                        }
                        Err(e) => this.error(Error::new(tr("Failed to register the link handler"), e.to_string())),
                    }
                }
                cx.notify()
            })).into_any_element(),
        });
        // ---------------- Data
        let root = self.paths.root.clone();
        let r2 = kastrel_core::paths::Paths::r2modman_dir();
        let r2_exists = r2.exists();
        v.push(Entry {
            cat: Category::Data,
            title: tr("Data and profile folders").into(),
            desc: tr("Where mods, profiles and the download cache are stored. Changing the folder does not move existing profiles.").into(),
            control: div()
                .flex()
                .flex_col()
                .gap_2()
                .child(self.path_row(tr("Data folder"), Some(root.clone()), "br-data"))
                .when(has_game, |d| d.child(self.path_row(tr("Profile folder"), Some(self.profile_dir()), "br-prof")))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(Button::new("set-data").small().ghost().label(tr("Change…")).on_click(cx.listener(|this, _, _, cx| this.pick_data_folder(cx))))
                        .when(!self.settings.data_directory.is_empty(), |d| {
                            d.child(Button::new("def-data").small().ghost().label(tr("Use default")).on_click(cx.listener(|this, _, _, cx| {
                                let def = this.paths.app_dir.join("data");
                                this.set_data_folder(def, cx)
                            })))
                        }),
                )
                .into_any_element(),
        });
        if r2_exists {
            let using_r2 = root == r2;
            v.push(Entry {
                cat: Category::Data,
                title: tr("r2modman profiles").into(),
                desc: "Copy your existing r2modman profiles into Kastrel, or use r2modman's data folder directly (both apps then share profiles).".into(),
                control: div()
                    .flex()
                    .gap_2()
                    .child(Button::new("imp-r2").small().primary().icon(IconName::Import).label(tr("Copy r2modman profiles")).disabled(using_r2).on_click(cx.listener(|this, _, _, cx| this.import_r2modman(cx))))
                    .child(Button::new("use-r2").small().ghost().label(if using_r2 { tr("Using r2modman folder") } else { tr("Use r2modman folder") }).disabled(using_r2).on_click(cx.listener(move |this, _, _, cx| {
                        let r2 = kastrel_core::paths::Paths::r2modman_dir();
                        this.set_data_folder(r2, cx)
                    })))
                    .into_any_element(),
            });
        }
        // ---------------- Debugging
        if let Some(g) = self.game.clone() {
            v.push(Entry {
                cat: Category::Debugging,
                title: tr("Copy log to clipboard").into(),
                desc: tr("Copy the contents of the mod loader log file, formatted for Discord.").into(),
                control: Button::new("copy-log").small().ghost().icon(IconName::Copy).label(tr("Copy log")).on_click(cx.listener(move |this, _, _, cx| {
                    match misc::log_for_clipboard(&g.package_loader, &this.profile_dir()) {
                        Ok(t) => {
                            cx.write_to_clipboard(ClipboardItem::new_string(t));
                            this.toast(tr("Log copied to clipboard"))
                        }
                        Err(e) => this.error(e),
                    }
                    cx.notify()
                })).into_any_element(),
            });
            let g2 = self.game.clone().unwrap();
            v.push(Entry {
                cat: Category::Debugging,
                title: tr("Copy troubleshooting info").into(),
                desc: tr("Copy settings and other information to your clipboard, formatted for Discord. Share this when requesting support.").into(),
                control: Button::new("copy-ts").small().ghost().icon(IconName::Copy).label(tr("Copy troubleshooting info")).on_click(cx.listener(move |this, _, _, cx| {
                    let l = this.packages();
                    let t = misc::troubleshooting(
                        &g2,
                        &this.platform,
                        this.installed.steam_dir.as_deref(),
                        this.game_dir().as_deref(),
                        &this.profile_dir(),
                        &this.game_settings.launch_parameters,
                        l.as_ref().map(|l| l.len()).unwrap_or(0),
                        l.as_ref().and_then(|l| l.updated).map(|u| u.to_rfc2822()),
                    );
                    cx.write_to_clipboard(ClipboardItem::new_string(t));
                    this.toast(tr("Troubleshooting info copied"));
                    cx.notify()
                })).into_any_element(),
            });
            v.push(Entry {
                cat: Category::Debugging,
                title: tr("Show dependency strings").into(),
                desc: format!("List installed mods with their version strings, as used in a manifest.json. {} mod(s).", self.mods.len()),
                control: Button::new("dep-str").small().ghost().icon(IconName::ScrollText).label(tr("Show dependency strings")).on_click(cx.listener(|_, _, window, cx| crate::dialogs::dependency_strings(cx.entity(), window, cx))).into_any_element(),
            });
        }
        v.push(Entry {
            cat: Category::Debugging,
            title: tr("App folder").into(),
            desc: tr("Open Kastrel's own folder (settings, cached mod lists, images).").into(),
            control: Button::new("app-dir").small().ghost().icon(IconName::FolderOpen).label(tr("Open app folder")).on_click(cx.listener(|this, _, _, _| fsutil::open_path(&this.paths.app_dir))).into_any_element(),
        });
        v
    }

    pub fn render_settings(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.pal;
        let q = self.set.search.read(cx).value().to_string();
        let keys = thunderstore::search_keys(&q);
        let mut cat = self.set.category;
        if !GLOBAL.contains(&cat) {
            cat = Category::All;
        }
        let entries: Vec<Entry> = self
            .entries(cx)
            .into_iter()
            .filter(|e| GLOBAL.contains(&e.cat))
            .filter(|e| cat == Category::All || e.cat == cat)
            .filter(|e| {
                let hay = format!("{} {} {}", e.title, e.desc, e.cat.label()).to_lowercase();
                keys.iter().all(|k| hay.contains(k.as_str()))
            })
            .collect();
        let mut cards = entry_cards(&p, entries);
        if cat == Category::All && keys.is_empty() {
            cards.insert(0, banner(&p, p.info, IconName::Info).child(div().flex_1().child(tr("Game-specific settings (game folder, launch arguments, mod storage, profile export) are in the \"Game settings\" tab of each game."))).into_any_element());
        }
        div()
            .size_full()
            .flex()
            .child(
                div()
                    .w(px(200.))
                    .h_full()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .border_r_1()
                    .border_color(p.border)
                    .children(GLOBAL.iter().map(|c| {
                        let c = *c;
                        let active = c == cat;
                        div()
                            .id(SharedString::from(format!("cat-{}", c.label())))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .h(px(34.))
                            .rounded(px(8.))
                            .cursor_pointer()
                            .text_sm()
                            .when(active, |d| d.bg(p.accent_soft).font_weight(FontWeight::SEMIBOLD))
                            .when(!active, |d| d.text_color(p.muted).hover(|s| s.bg(p.surface_hover)))
                            .child(icon(c.icon()).size_4().text_color(if active { p.accent } else { p.muted }))
                            .child(c.label())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set.category = c;
                                cx.notify()
                            }))
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(div().px_8().pt_4().pb_2().child(div().w(px(380.)).child(Input::new(&self.set.search).cleanable(true).prefix(icon(IconName::Search).size_4().text_color(p.dim)))))
                    .child(
                        div()
                            .id("set-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px_8()
                            .pb_8()
                            .child(div().w_full().flex().flex_col().gap_2().children(if cards.is_empty() {
                                vec![empty_state(&p, IconName::SearchX, tr("No settings found"), tr("Try a different search term.")).into_any_element()]
                            } else {
                                cards
                            })),
                    ),
            )
    }
}

/// Categories shown on the global settings page (game ones live in the game's tab).
const GLOBAL: [Category; 7] = [Category::All, Category::Mods, Category::Appearance, Category::Behaviour, Category::Archipelago, Category::Data, Category::Debugging];

fn entry_cards(p: &crate::theme::Palette, entries: Vec<Entry>) -> Vec<AnyElement> {
    let mut cards: Vec<AnyElement> = vec![];
    let mut last: Option<Category> = None;
    let mut sorted = entries;
    sorted.sort_by_key(|e| Category::ALL.iter().position(|c| *c == e.cat).unwrap_or(0));
    for e in sorted {
        if last != Some(e.cat) {
            cards.push(div().pt_3().child(section_label(p, e.cat.label())).into_any_element());
            last = Some(e.cat);
        }
        cards.push(
            card(p)
                .p_4()
                .flex()
                .items_center()
                .gap_6()
                .child(div().flex_1().min_w_0().flex().flex_col().gap_1().child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(e.title)).child(div().text_xs().text_color(p.muted).child(e.desc)))
                .child(div().flex_shrink_0().max_w(px(460.)).child(e.control))
                .into_any_element(),
        );
    }
    cards
}

impl Workspace {
    /// The "Game settings" tab: storage, game folder/platform/launch, profile actions.
    pub fn render_game_settings(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.pal;
        let storage = self.render_storage_section(cx);
        let entries: Vec<Entry> = self.entries(cx).into_iter().filter(|e| matches!(e.cat, Category::Game | Category::Profile | Category::GameArchipelago)).collect();
        let cards = entry_cards(&p, entries);
        div().size_full().relative().child(div().id("gset-scroll").track_scroll(&self.hero_scroll).on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify())).size_full().overflow_y_scroll().child(
            div()
                .px_6()
                .py_6()
                .w_full()
                .flex()
                .flex_col()
                .gap_2()
                .child(section_label(&p, tr("Storage")))
                .child(storage)
                .children(cards),
        )
        ).child(vbar(&self.hero_scroll))
    }
}
