# Feature parity: Kastrel vs. r2modman 3.2.21

Reference: `docs/spec_ui.md` (UI inventory) and `docs/spec_core.md` (formats and logic).
Legend: ✅ done and tested · ✔️ done (implemented, not separately UI-tested) · ↔ deliberately different (with reason) · N/A not applicable on this platform.

## Data compatibility
| Feature | Status |
|---|---|
| Profile folders, `mods.yml` (field order, `enabled` semantics, unknown keys kept) | ✅ unit test with a real r2modman file, plus copied r2modman profiles open in the app |
| `_state/*.yml` and `installation_state.yml`, conflict resolution | ✔️ |
| Cache layout `cache/<Owner-Name>/<ver>`, online markers | ✅ |
| `.r2z` export (export.r2x + config/ + config-type files) and import (both `/` and `\` separators, executables blocked, zip-slip guard) | ✅ round-trip test |
| Profile codes (`legacyprofile/create` + `get`, `#r2modman` + base64, 20 MB limit, UUID check) | ✔️ implemented but **not live-tested**: uploading would publish a real profile on Thunderstore. Please test once yourself. |
| `ror2mm://` links, single instance with argv forwarding | ✅ second instance forwards, mod plus dependency installed |
| Ecosystem schema (bundled, plus remote update merged and cached) | ✅ |
| Data folder in r2modman's folder or a custom one (`.ddir.mm`) | ✔️ |
| Import r2modman profiles (first-start dialog and settings) | ✅ 6 Lethal Company profiles copied |

## Game selection → *Games* page and sidebar
| r2modman | Kastrel | Status |
|---|---|---|
| Choose a game from a list of 350+ games | Installed games are **detected automatically** (Steam libraries, Epic, Xbox on rescan). All other games can be searched and added. | ✅ (LC, PEAK, R.E.P.O., Machine Party detected) |
| Game/Server tabs | Servers appear in the search and are labelled "Dedicated server" | ↔ one list instead of tabs |
| Favourites (star) | Right-click → Add to favourites; favourites are listed first | ✔️ |
| List/card view | Sidebar = list, Games page = covers | ↔ both views shown at the same time |
| "New" badge | "New" tag for games that are not in the bundled schema | ✔️ |
| Platform selection modal | Platform is detected automatically and can be changed in Settings → Game | ↔ no dialog needed |
| Default game (skip the selection screen) | The last game opens automatically | ↔ |
| Request a new game link | "Request a new game" button on the Games page | ✔️ |
| Ecosystem update indicator | Updates in the background, silently | ↔ |

## Splash
Loading happens in the background. The status bar shows the same steps (Checking / Loading x% / Pruning / Processing). ↔ no blocking screen.

## Profiles
| Feature | Status |
|---|---|
| List, select, remember the last profile | ✅ |
| Create / rename with live validation (same regex, sanitize-filename) | ✔️ |
| Delete (moves to trash, **Ctrl+Z restores it**) | ✔️ |
| Duplicate profile | ✔️ (extra) |
| Import from file / code, review known and unknown packages, "I understand" checkbox, new or update existing (`_profile_update` swap) | ✅ file import via "Open with" tested (mods, configs, enabled state). Code import not live-tested. |
| Refresh the mod list when packages are unknown | ✔️ button in the dialog |
| Import progress | ✔️ via Downloads |
| Export as file (reveals the file) / as code (copied to clipboard, dialog) | ✔️ |

## Installed mods
| Feature | Status |
|---|---|
| Search (same key matching) | ✔️ |
| Sort Custom / Mod name / Author / Install date, Standard/Reverse, disabled None/Custom/First/Last (saved per game) | ✔️ |
| Update banner + "Update all" dialog | ✔️ |
| Unlinked ("concerning") banner, filter, review dialog (mark as safe / remove) | ✔️ |
| Card: icon, version and author, Disabled / Deprecated / Mod loader / Update / Dependency-issue tags, switch, expand | ✅ |
| Expanded: description, install and release date, missing / disabled dependencies, buttons (Uninstall, Enable/Disable, Associated, Website, Update, Download dependency, Enable dependency, Donate, Review) | ✔️ |
| Enable pulls in dependencies; disable or uninstall with a dependants dialog | ✅ verified on disk |
| Drag & drop load order (only when the sort allows it), saved to mods.yml | ✅ verified on disk |
| Associated mods dialog | ✔️ |
| Mod loaders cannot be disabled | ✅ |
| Undo after uninstall (reinstalls from the cache at the original position, including disabled state) | ✅ verified on disk |
| **Extras:** multi-select (Ctrl/Shift+click, Ctrl+A), Space/Delete/Esc, right-click menu, double-click toggles, **Ctrl+Z/Ctrl+Y** for toggle, order, uninstall and profile actions | ✅ |
| Expand cards by default, funky mode | ✔️ |

## Online / Browse
| Feature | Status |
|---|---|
| Search, Relevance bump, 5 sort orders, reverse | ✅ |
| Category filter Any / All / Exclude, NSFW, deprecated | ✔️ |
| Icons for deprecated, pinned, NSFW and installed | ✅ |
| Pagination with 40 per page | ↔ replaced by a virtualised list of all results (smooth scrolling through 50k mods) |
| Mod details | ↔ instead of the side panel: a **full-window popup** (Esc, X or a click outside closes it) with README / CHANGELOG / dependencies, Install/Update, Version…, Thunderstore and Donate | ✅ |
| Install directly from the list | **Install / Update button, or a check mark when installed**, plus a details button on every row | ✅ |
| Version-select dialog (installed → target, recommended / latest / outdated tag, size) | ✔️ |
| Dependency resolution (latest, modpacks exact, installed dependencies kept) | ✅ |
| Download progress | ↔ non-blocking: toast, status bar and Downloads page instead of a modal |
| Mod list from local cache plus a refresh every 5 minutes, F5 | ✔️ |
| Mod exclusion list, CDN check / toggle | ✔️ |

## Downloads page
Entries, progress, Retry, Remove, Clear finished ✅

## Config editor
| Feature | Status |
|---|---|
| File discovery (same rules), search, sort Name / Last updated, reverse | ✔️ |
| Edit, open with the default app, show in folder, delete (with confirmation) | ✔️ |
| Structured `.cfg` editor (Boolean switch, single select, multi-select chips, text input, comments, collapsible sections, section index) | ✔️ |
| Raw text editor with syntax highlighting for every file type | ✔️ |
| Save (Ctrl+S). **Non-destructive**: only changed lines are rewritten, comments and headers are kept | ↔ r2modman rewrites the whole file |

## Settings
Game folder (auto-detected, change, browse) · Store/platform · Steam folder (auto via registry) · Launch arguments dialog · Reset installation · Export profile · Enable / disable all · Update all · Import local mod · Mod cache switch + clean cache · Online mod list refresh / delete copy · CDN toggle · Theme light/dark · **Accent colour, transparency** · Expand cards · Funky mode · **Language (English/Deutsch)** · Tray while playing · ror2mm handler registration · Data folder (change / default / r2modman) · Copy log · Troubleshooting info · Dependency strings · Settings search and categories ✔️
- Linux/macOS launch behaviour (Proton/Native): N/A, Windows build.

## Launching
| Feature | Status |
|---|---|
| Arguments for all 15 loaders, doorstop v3/v4 (vanilla v4 fixed: `--doorstop-enabled false`) | ✅ live test (LC) |
| Steam `-applaunch`, direct exe, Xbox `gamelaunchhelper`, EGS URL + doorstop ini | ✔️ / ✅ direct |
| ModLinker (copy root files into the game folder) | ✔️ |
| Game-running modal | ↔ toast; **minimise to tray while playing, restore when the game exits** | ✅ tested with a fake game |

## Help
General / Game not starting / Mods not appearing, current launch arguments with copy button ✔️. "Updating" section N/A (see below).

## Navigation (Kastrel structure)
- Sidebar = app-wide only: All games, Downloads, the game list, Settings, Help.
- Inside a game: a header with cover, **profile dropdown** (switch, new, rename, duplicate, delete/clear with Ctrl+Z, export as code or file, open folder, import from file or code), storage indicator and Play button, plus tabs: Installed · Browse · Config editor · Game settings. There is no separate profiles page any more. Breadcrumb: Games › Game › Profile › Page.

## Hero header, sharing, profile extras (Kastrel extras)
- Game pages get a large **hero header** (Steam library hero art, or the profile banner) that collapses like a Flutter SliverAppBar while the list scrolls. It holds the avatar (icon, emoji or cover), title, profile dropdown, platform/loader tags, storage, **Share** and **Play**.
- The **Share** dialog offers: create a share code, save as `.r2z`, or copy the mod list as text.
- Profiles can have an **emoji** (picker when creating a profile and in "Customise"), an **icon** and a **banner**. Images are resized automatically. The emoji is shown in the profile dropdown.
- These extras are stored in `_state/kastrel/`. They travel inside the normal `.r2z` and the Thunderstore code, so one code works in r2modman (which ignores them) and in Kastrel (which restores them). The import dialog marks a Kastrel profile and shows the banner, emoji and an "imported too" hint. Tested end to end: export → import, with emoji, banner and 14 mods.

## Mod storage (Kastrel extra)
- Per-game storage drive and folder: drive cards show free and used space, and existing profiles and cache are **moved** (rename on the same volume, otherwise copy and delete, with progress). Tested C: → D: → C:.
- No bridge mod is needed, because the loader receives the profile path on launch; only the loader files go into the game folder.
- The game header shows how much space the game's mods use and how much is free on the drive.

## Archipelago (Kastrel extra)
- A profile can be an **Archipelago profile** (checkbox when creating it, or "Archipelago…" in the profile menu): server, slot name, password, and whether you host or join. "Check connection" tests the login and offers the room's slots to pick from. A room link of an Archipelago website works in place of the address.
- The data is stored in `_state/kastrel-local/`. **Sharing** an Archipelago profile asks what goes along: the connection (server and slot), optionally the password, and whether the receiver joins or hosts. The receiver's Kastrel takes it over on import, so a friend gets a profile that is ready to play. Shared without the connection, exports also blank the values that a recipe wrote into a mod's config file.
- Saving an Archipelago profile installs the game's Archipelago mod if it is missing. With nothing entered yet, the dialog starts from the connection the mod already has in its config, and the slot is picked from a dropdown once the room's players are known (room link, or a first successful login; the list is remembered).
- **Recipes** (`crates/core/src/archipelago/recipes.json`) say per game how the data reaches the game's own Archipelago mod: write its config file, call its connect function through the bridge plugin, or show the values for copying. A newer list is downloaded from the repository, so supporting another game needs no new Kastrel version.
- The **bridge** (`bridge/`, one BepInEx 5 plugin for all games) is placed into the profile by Kastrel when a recipe needs it. It only acts for the host; with "I join a friend" it is removed.
- The game connects **through Kastrel**: a local proxy (`127.0.0.1` and a port that stays the same per profile) logs in at the real server with the profile's slot and password, so what the game is told does not matter and the slot has a single connection. Kastrel has to be running while the game is played.
- The **companion window** reads along on that connection and shows what the multiworld means for the own slot: an overview (checks, hint budget, what I wait for, what others wait for), the received items as tiles with the item types still missing and a hint button, the own world with every item it still holds grouped by who gets it, the players with what lies here for each of them, and the live log with chat. What lies in other worlds is only known through hints, and which item unlocks what is the game's logic, which no client sees. It opens from the game header and, if wanted, when the game starts. While the window is open and the game is not connected, Kastrel logs in as a viewer of its own, and leaves again the moment the game connects, so the slot never has two connections at once. The same viewer login serves a player who only joins a friend's lobby.
- Everything in the companion window can be opened: the numbers at the top lead to their page, and an item, a place of the own world or a player opens a pop-up that says what it is, whose game it belongs to and where it lies.
- **Pictures** in the companion window: each game of the multiworld gets its cover from Thunderstore, or its picture from the Steam store, looked up by name once and remembered. Games that neither knows stay without a picture. Players get a drawn face from DiceBear: one of four styles (robot, pixel person, drawn person, line drawing) on one of eleven colours, both by slot, so the first 44 players of a room all look different and everyone in the room sees the same. Only a number computed from the name is sent there, not the name.
- Connections to the server are compressed, as Archipelago asks of clients.
- In the installed list the game's Archipelago mod, everything it needs and the bridge form their own locked group, apart from the mods added on top.
- Lethal Company keeps the connection inside the save. On a new save the bridge connects by itself; a normal save with progress is never turned into an Archipelago save. An existing Archipelago save of the same slot is pointed at Kastrel right before the mod loads it, so it keeps working when the address changes. R.E.P.O. keeps its Archipelago progress per slot and seed, independent of the save.
- Status: recipes exist for Lethal Company (APLC) and R.E.P.O. The client, the dialog and the companion window are tested against a stand-in server, the recipes against stand-ins of the mods' classes. Both games are confirmed end to end against a real Archipelago server: R.E.P.O. connects in the main menu, Lethal Company on hosting a new save and on loading an existing Archipelago save, each through the proxy with the companion window filling from the game's connection.

## Other
| Feature | Status |
|---|---|
| Local mod import (zip/dll, manifest prefill, filename inference, validation) via dialog, **drag & drop onto the window** or "Open with" | ✅ zip via "Open with" tested |
| `.r2z` drag & drop onto the window | ✔️ |
| Back/forward history, breadcrumb, Alt+←/→, mouse side buttons | ✅ |
| Window size and maximised state saved | ✔️ (not separately tested) |
| Window title with game and profile | ✔️ |
| i18n (r2modman: en/fr/ko/zh-CN) | ↔ en + de |
| Auto-update via electron-updater | N/A: no release server exists yet |
| Linux/macOS setup page, flatpak | N/A |

## Known limitations / next steps
- Memory: the full Thunderstore list for large communities (Lethal Company: 52k packages with every version) takes about 280 MB on disk and several hundred MB of RAM. Loading happens in the background (~1.5 s in the release build). A lazy version index would reduce this.
- The profile-code upload and download were not tested against the live API (see above).
- Translations cover the visible UI. A few composite texts and error messages from the core library are still in English.
