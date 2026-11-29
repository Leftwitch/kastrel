//! Live tests against Thunderstore (network). Run with `cargo test -p kastrel-core --test live -- --ignored --nocapture`.
use kastrel_core::deps::{full_dependency_list, Combo, InstallMode};
use kastrel_core::ecosystem::Ecosystem;
use kastrel_core::install::{install_combos, Ctx};
use kastrel_core::paths::Paths;
use kastrel_core::*;
use std::sync::atomic::AtomicBool;

#[test]
#[ignore]
fn sync_download_install_export() {
    let tmp = std::env::temp_dir().join(format!("kastrel-live-{}", std::process::id()));
    let paths = Paths::new(tmp.join("root"), tmp.join("app"));
    let eco = Ecosystem::bundled();
    let game = eco.games.iter().find(|g| g.internal_folder_name == "LethalCompany").unwrap().clone();
    let _ = thunderstore::check_cdn();
    let t = std::time::Instant::now();
    let list = thunderstore::sync(&paths.package_db_dir(), &game.settings_identifier, &game.package_index, true, &|p| {
        eprintln!("{}", p.label())
    })
    .unwrap()
    .unwrap();
    eprintln!("synced {} packages in {:?}", list.len(), t.elapsed());
    let t = std::time::Instant::now();
    let reloaded = thunderstore::load_local(&paths.package_db_dir(), &game.settings_identifier).unwrap();
    eprintln!("reload from disk {} in {:?}", reloaded.len(), t.elapsed());

    let pkg = list.get("Sligili-More_Emotes").or_else(|| list.get("notnotnotswipez-MoreCompany")).unwrap().clone();
    let combos = full_dependency_list(&list, &[Combo::latest(&pkg)], &[], InstallMode::Specific);
    eprintln!("install list: {:?}", combos.iter().map(|c| c.dependency_string()).collect::<Vec<_>>());
    let cancel = AtomicBool::new(false);
    download::download_all(&paths, &game.internal_folder_name, &combos, false, &cancel, &|p| {
        eprintln!("dl {} {:.0}%", p.current, p.percent())
    })
    .unwrap();
    profile::create(&paths.profiles_dir(&game.internal_folder_name), "Live").unwrap();
    let ctx = Ctx::new(&paths, &eco, &game, "Live");
    let mods = install_combos(&ctx, &combos, None, &|_, _, _| {}).unwrap();
    assert_eq!(mods.len(), combos.len());
    assert!(ctx.profile.join("winhttp.dll").exists() || ctx.profile.join("BepInEx").exists());
    let args = launch::launch_args(&game, &ctx.profile, "Live", launch::Mode::Modded).unwrap();
    eprintln!("args: {}", launch::quote_args(&args));
    let r2z = tmp.join("out.r2z");
    export::build_r2z(&ctx.profile, "Live", &r2z).unwrap();
    let fmt = export::read_profile_file(&r2z).unwrap();
    assert_eq!(fmt.mods.len(), mods.len());
    eprintln!("ok, data at {}", tmp.display());
}

#[test]
#[ignore]
fn list_other_platform_games() {
    let eco = Ecosystem::bundled();
    for g in &eco.games {
        if g.platforms().iter().any(|p| p == "other") && ["melonloader", "lovely", "none", "godotml", "recursive-melonloader"].contains(&g.package_loader.as_str()) {
            println!("{} | {} | {:?} | {:?}", g.settings_identifier, g.package_loader, g.exe_names, g.platforms());
        }
    }
}

/// Export a profile of the running app's data dir to an .r2z (for UI import tests).
#[test]
#[ignore]
fn export_default_profile() {
    let name = std::env::var("KASTREL_PROFILE").unwrap_or_else(|_| "Default".into());
    let src = dirs::config_dir().unwrap().join("Kastrel/data/LethalCompany/profiles").join(&name);
    let out = std::env::var("KASTREL_OUT").expect("KASTREL_OUT");
    let size = export::build_r2z(&src, "Imported Default", std::path::Path::new(&out)).unwrap();
    eprintln!("wrote {out} ({size} bytes)");
}
