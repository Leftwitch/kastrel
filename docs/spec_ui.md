# r2modman UI / Feature Parity Spec (reference: r2modmanPlus v3.2.21, Vue 3 + Quasar + Electron)

Source of truth: `src/pages`, `src/components/**`, `src/router`, `src/i18n/en`, plus the store/utils/electron code those call.
Strings in "double quotes" are the exact English UI strings from `src/i18n/en` (placeholders in `{braces}`).

Legend: every feature line is `- [ ] [core]` (must ship for a usable product / commonly used) or `- [ ] [minor]` (polish, edge-case, cosmetic, rarely used). Parity requires both.

---

## 0. Navigation model / routes

Routes (memory history, no URL bar). Window title = `"{APP_NAME} ({VERSION})"`; on manager-side routes `"{APP_NAME} ({VERSION}) - {profileName}"`.

| Route name | Path | Screen |
|---|---|---|
| `index` | `/` | Game selection |
| `splash` | `/splash/` | Splash / mod-list loading |
| `linux` | `/linux-native-game-setup/` | Linux/macOS launch-option setup |
| `profiles` | `/profiles/` | Profile selection |
| `manager` / `manager.installed` | `/manager/` and `/manager/installed/` | Manager - Installed mods (default subview) |
| `manager.online` | `/manager/online/` | Manager - Online (Thunderstore browse) |
| `manager.settings` | `/manager/settings/` | Manager - Settings |
| `config-editor` | `/config-editor/` | Config editor |
| `help` | `/help/` | Help |
| `downloads` | `/downloads/` | Download monitor |

- [ ] [core] Flow: Game selection -> (select game + platform) -> Splash (loads mod list) -> [Linux/macOS setup if required] -> Profile selection -> Manager (Installed).
- [ ] [core] Manager-side routes (manager.*, config-editor, help, downloads) share a layout: left navigation column + content column + GameRunning modal.
- [ ] [core] Window title updates on every route change (app name + version, plus active profile name on manager-side routes).
- [ ] [minor] Route breadcrumbs metadata exists ("Games" / "Profiles" / {profileName}) but `BreadcrumbNavigator` is NOT mounted anywhere (dead code - see section 19).

---

## 1. Global application shell (all screens)

### 1.1 Activity bar (bottom/side status strip present on every screen)
- [ ] [core] Activity bar with a left slot (`#activity-bar__left`) and right slot (`#activity-bar__right`); pages teleport content into it.
- [ ] [core] Language selector button (right slot, always visible): globe icon + current locale code (e.g. `en`). Hover opens dropdown (popper, 200ms hide delay); clicking the button focuses the dropdown's search input.
- [ ] [core] Language dropdown: search input (placeholder "Language...") filtering by locale code or the language's own name (`metadata.name`), case-insensitive; list entries "`{code} ({Language name})`"; "No languages found" if empty; a warning tag shown for locales flagged `metadata.wip`. Clicking an entry saves locale to global settings and applies immediately; unknown locale falls back to `en`.
- [ ] [core] Available locales in source: `en` (English, en-US), `fr`, `ko`, `zh-CN`.
- [ ] [core] Ecosystem (game list) update indicator - shown on Game selection screen in the right slot (see 3.6).
- [ ] [core] Manager-side activity bar content (left slot): game switch button (game icon + game display name) -> navigates to Game selection; "/" divider; profile button (layers icon + profile name) -> navigates to Profile selection; "Export profile" hover dropdown with "Export to code" and "Export to file" (see 6.2).
- [ ] [core] Manager-side activity bar (right slot): when background mod-list refresh is running shows spinner + "Refreshing mod list: {progress}%"; tooltip = current mod-list status text (section 14 strings).

### 1.2 Error modal (global)
- [ ] [core] Single global error modal (red notification): title "Error", error name (h5), message, optional "Suggestion" heading + solution text, optional action button (e.g. "Retry" for failed downloads) that runs the action then closes. Close via background click or X ("Close").
- [ ] [core] All R2Error throws in the app surface here (name/message/solution). Severity "ACTION_STOPPED" used for user-action failures.

### 1.3 Settings loader / boot guard (wraps whole app)
- [ ] [core] Before the app renders, load settings for the default game; on failure show a blocking red modal: "Error" + error name/message + "Suggestion".
- [ ] [minor] Game definitions failed: "This is a problem with the mod manager itself. If there's a newer version of the manager available, try installing it."
- [ ] [core] Settings failed: "Loading of local user settings failed. You can use the button below to reset the settings, but note that all settings for all games will be lost and this can't be undone." + button "Reset settings" (deletes the settings DB, reloads; button disabled while resetting).
- [ ] [minor] Reset failed: "Resetting of the settings failed. You can still try to reset the settings manually by following these {instructionsLink}." link text "instructions" -> `https://github.com/ebkr/r2modmanPlus/wiki/Error:-White-or-blank-game-select-screen-on-startup#corrupted-settings-on-update`.
- [ ] [minor] Retry after reset failed: "Locally stored settings were reset, but that didn't solve the issue with loading the settings. If there's a newer version of the manager available, try installing it."

### 1.4 App boot behaviour
- [ ] [core] On boot: resolve active game, apply saved locale, apply saved theme (dark default = true), start background mod-list refresh timer, hook protocol handler, check CDN connectivity, apply installation rules, resolve data directory (`appData/r2modmanPlus-local` unless overridden; falls back to default if custom data dir no longer exists e.g. drive disconnected), run legacy settings migration if needed, detect portable mode, update mod-loader package names, load mod exclusions.
- [ ] [minor] Middle-click (auxclick) on any `<a>` opens its `href` externally (system browser) and prevents default.
- [ ] [core] External links everywhere (`ExternalLink`) open in the system browser, never inside the app.
- [ ] [minor] Window size and maximized state persisted between runs (default 1200x700).
- [ ] [minor] Menu bar auto-hidden in production builds.

---

## 2. Splash screen (`/splash/`)

Purpose: shown after a game is chosen while the Thunderstore package list is loaded/processed.
- [ ] [core] Hero title "Starting {appName}", subtitle = current loading step text.
- [ ] [core] Loading steps (subtitle text): "Preparing", "Checking for updates", "Checking for mod list in local cache", "Checking for mod list updates from Thunderstore", "Loading latest mod list from Thunderstore", "Pruning removed mods from local cache", "Processing the mod list".
- [ ] [core] Warning notification: "Game updates may break mods. If a new update has been released, please be patient."
- [ ] [core] Progress bar aggregating request items (UpdateCheck, PackageListIndex, PackageListChunks, Vuex), indeterminate until progress > 0.
- [ ] [core] Behaviour: if a local cached mod list exists for the game, use it immediately and trigger a background sync; otherwise fetch the package-list index then chunks from Thunderstore (with progress); on fetch failure continue with whatever is cached (effectively offline mode) - errors are only logged.
- [ ] [minor] Left menu "Help" with items "About" and "FAQ", plus GitHub icon link -> `https://github.com/ebkr/r2modmanPlus`.
- [ ] [minor] Main view "Did you know?" bullets: "You can use the "Install with Mod Manager" button on Thunderstore to install mods using {appName}." and "You can export the selected profile from the settings screen as either a file, or a code. This makes it easy to share your mod list with friends!"; link "Go to Thunderstore" -> `https://thunderstore.io`.
- [ ] [minor] "Having trouble?" / "Send a screenshot of the error in the support channel of the {appName} Discord server." / link "Join the {appName} Discord server" -> `https://discord.gg/p4yW4bxfSa`.
- [ ] [minor] About view: "About {appName}", "It's created by Ebkr.", "The application has been built using Quasar, which provides the following tech stack:" Electron / NodeJS / Vue 3 / TypeScript. "Go back" link returns to main view.
- [ ] [minor] FAQ view: "How do I get started?" / "Head on over to the Online tab and download your favourite mods. Click "Start modded" and enjoy."; "Starting the game with mods" / "You have to start the game from within the manager. Starting through Steam will not work without manual changes."
- [ ] [core] After loading: on Linux, write/refresh wrapper scripts (`linux_wrapper.sh`, `steam_executable_launch.sh`, `web_start_wrapper.sh`) into the mod root (chmod 755, replaced if content differs); if game is not Proton (or manager runs in Flatpak) and the Steam launch options don't contain the wrapper -> go to Linux setup; on macOS always ensure `linux_wrapper.sh` and go to Linux setup; otherwise -> Profile selection.

---

## 3. Game selection screen (`/`)

Purpose: choose which game (or dedicated server) to manage.
- [ ] [core] Loading state: spinner + "Preparing games" until initialized (runs settings migrations first).
- [ ] [core] Migration notice (warning) while migrations run: "An update to the manager has occurred and needs to do background work." / "The options to select a game are disabled until the work has completed." Select/Set-as-default buttons disabled meanwhile.
- [ ] [core] Hero: Game tab -> "Game selection" / "Which game are you managing your mods for?" (primary colour); Server tab -> "Server selection" / "Which dedicated server are you managing your mods for?" (warning colour).
- [ ] [core] Tabs: "Game" and "Server" (filter games by instance type GAME / SERVER).
- [ ] [core] Search input (placeholder "Search for a game" / "Search for a server"), 100ms debounce; matches case-insensitive substring of display name OR any of the game's additional search strings (aliases).
- [ ] [core] View-mode toggle button (icon grid/list) switching LIST <-> CARD; persisted globally (`gameSelectionViewMode`, default CARD).
- [ ] [core] Sorting: favourites first, then alphabetical (case-insensitive) by display name.
- [ ] [core] On mount also triggers app auto-update check (section 15) and ecosystem schema update.

### 3.1 List mode
- [ ] [core] Rows: star toggle (favourite) + game display name; click row = select (highlighted). Order: favourites, non-favourites, then hidden games (eye-slash icon).
- [ ] [core] Toolbar buttons (list mode only): "Select game"/"Select server" and "Set as default" - disabled when nothing selected or migration running.
- [ ] [core] Last selected game is pre-selected (global `lastSelectedGame`).

### 3.2 Card mode
- [ ] [core] Collapsible sections (`<details>`, header with count tag + chevron, open by default): "Favourites", "New games"/"New servers", "Games"/"Servers"; when search text present a single "Search results" section (favourites + others merged); "Hidden games" section (also open by default) with warning "These games are no longer supported.". Note: games in "New games" also appear again in their Favourites/Games section (shown twice).
- [ ] [core] Card: game cover image (server tab shows a text placeholder with the game name instead of image), "New" badge (bolt icon) for newly added games, hover overlay with buttons "Select game"/"Select server" and "Set as default"; footer with game name and star toggle.
- [ ] [minor] "New" game = game not in the bundled ecosystem schema that was first seen (via runtime ecosystem update, stored in localStorage) less than 3 days ago.

### 3.3 Favourites
- [ ] [core] Star toggle on any game (list or card) adds/removes from favourites; persisted globally (`favouriteGames`); favourites sort first.

### 3.4 Platform selection modal
- [ ] [core] When a game has >1 store platform, Select / Set as default opens modal "Which store manages your game?" with radio buttons per platform and button "Select platform". When selecting (not default), the game's last-used platform is pre-selected. Single-platform games skip the modal.
- [ ] [core] Platform labels: Steam ("Steam"), Steam direct ("Steam"), "Epic Games Store", "Oculus / Meta Store", "Origin / EA App", "Xbox Game Pass", "Other".
- [ ] [core] Proceed: set up game providers for game+platform (error -> error modal), persist `lastSelectedGame` and per-game `lastSelectedPlatform`, activate game, go to Splash.

### 3.5 Default game
- [ ] [core] "Set as default" stores `defaultGame` + `defaultStore` globally then proceeds as Select.
- [ ] [core] On startup, if a valid default game + platform is stored, the game selection screen auto-proceeds (skips selection).
- [ ] [core] Default is cleared when the user clicks "Back to game selection" on the Profile screen (resetDefaults), so the user can pick another game.

### 3.6 No results / request game / ecosystem update
- [ ] [core] Empty state: gamepad icon, "No games found matching "{filterText}"" / "No servers found matching "{filterText}"", "Try a different game title or keyword. We may not support this game yet.", button "Request a new game"/"Request a new server" -> `https://wiki.thunderstore.io/ecosystem/adding-a-new-game`.
- [ ] [minor] Footer when results exist: "Can't find what you're looking for?" + same request button.
- [ ] [core] Ecosystem update indicator (activity bar): spinner "Updating game list"; check "You have the latest game list"; error (red, clickable, tooltip "Retry game list update") showing concise error or "Failed to update game list" - click retries.

---

## 4. Linux / macOS native setup (`/linux-native-game-setup/`)

- [ ] [core] Hero "Getting started on {platformName}" (platformName = "macOS" on darwin, otherwise the raw platform id e.g. "linux") / "Let's configure the game properly".
- [ ] [core] Text: "To be able to launch {gameName} on Linux, you must first setup your Steam launch options correctly." / "This needs to be done because of how the BepInEx injection works on Unix systems." / "Please copy and paste the following to your {gameName} launch options:" + code block with args: `WINEDLLOVERRIDES="winhttp,version=n,b" "<modroot>/<wrapper>" %command%` (wrapper: `web_start_wrapper.sh` on Flatpak, `macos_proxy` on macOS, else `linux_wrapper.sh`).
- [ ] [core] Button "Copy to clipboard" (selects text + copies; label becomes "Copied!" for 2s) and "Continue" -> Profile selection.
- [ ] [minor] Flatpak warning when arguments were previously set: "It looks like you've previously set launch arguments." / "The Flatpak version of {appName} now uses a different wrapper script." / "You must update your launch arguments to support this."

---

## 5. Profile selection (`/profiles/`)

Purpose: pick/create/manage profiles (isolated mod sets) for the active game.
- [ ] [core] Hero "Profile selection" / "Profiles help to organise mods easily".
- [ ] [core] Link "Back to game selection" (clears default game, returns to `/`).
- [ ] [core] Profile list: "Default" first then other profile folders sorted (folders `default` and `_profile_update` excluded); active profile highlighted; clicking a row makes it the active profile (persisted per game as `lastSelectedProfile`).
- [ ] [core] Last selected profile restored on entry.
- [ ] [core] Sticky action bar: "Select" (primary; loads mod list and goes to Manager > Installed), "Rename" (disabled for "Default"), "Create new", "Import / Update", "Delete" (danger).
- [ ] [core] Errors: "Error whilst selecting profile" / "Error whilst updating profile list" (error modal).

### 5.1 Create profile modal
- [ ] [core] Title "Create a profile", text "This profile will store its own mods independently from other profiles.", text input autofocused.
- [ ] [core] Live validation tags: empty -> "You must enter a profile name"; valid -> ""{profileName}" is a valid profile name"; invalid/taken -> ""{profileName}" is either already in use or contains invalid characters". Shown name is the sanitized name.
- [ ] [core] Validation rule: must match `^([a-zA-Z0-9])(\s|[a-zA-Z0-9]|_|-|[.])*$`; then sanitized (filename-safe, trimmed); duplicate check case-insensitive against existing profiles.
- [ ] [core] Button "Create" (danger + disabled when invalid; disabled while creating). Enter key submits when valid. Creates folder, selects the new profile, refreshes list.

### 5.2 Rename profile modal
- [ ] [core] Title "Rename a profile", text "This profile will store its own mods independently from other profiles.", input prefilled with current name and autofocused; same validation tags and rule; button "Rename"; Enter submits. Renames profile folder on disk and selects it. Not available for "Default".

### 5.3 Delete profile modal
- [ ] [core] Title "Delete profile"; "This will remove all mods, and their config files, installed within this profile." / "If this was an accident, click either the darkened area, or the cross inside located in the top right." / "Are you sure you'd like to delete this profile?"; button "Delete profile" (danger). Deletes the folder from disk, removes from list, selects "Default". (Deleting "Default" is allowed - it empties it; it stays in list.)

### 5.4 Import / Update profile modal (multi-step wizard)
- [ ] [core] Step 1 "How are you importing a profile?" buttons "From file" / "From code".
- [ ] [core] From file: modal "Loading file" / "A file selection window will appear. Once a profile has been selected it may take a few moments."; OS file dialog title "Import profile", button "Import", filter `*.r2z`. Cancel closes wizard. (`.r2x` raw YAML is also readable by the reader.)
- [ ] [core] From code: "Enter the profile code" input (placeholder "Enter the profile code", autofocused); validation: UUID regex `^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$` (case-insensitive), else tag "Invalid code, check for typos"; button "Continue" (shows "Loading" while fetching; modal not closable while loading); Enter submits.
- [ ] [core] Code download: GET `https://thunderstore.io/api/experimental/legacyprofile/get/{code}/` (CDN query param applied), retried up to 5x at 1s unless 404; payload must start with `#r2modman`, rest is base64 of the .r2z, saved to `<data>/_import_cache/import.r2z`. Network error -> "Failed to download the profile" with suggestion to check network or toggle CDN.
- [ ] [core] Parse `export.r2x` (YAML: profileName + mods list with name/version/enabled); errors: invalid YAML, missing profileName, invalid mods list -> error modal, wizard closes.
- [ ] [core] If any mods are unknown to the current mod list: step "Refreshing online mod list" with "Some of the packages in the profile are not recognized by the mod manager. Refreshing the online mod list might fix the problem. Please wait." and either "Waiting for mod downloads to finish before refreshing the online mod list" or live mod-list status; not closable; waits for active downloads, then syncs mod list.
- [ ] [core] Review step "Packages to be installed": warning listing unknown mods ("These packages in the profile were not found on Thunderstore and will not be installed:" + comma list; if none known: "Ensure the profile is intended for the currently selected game."); "These packages will be installed:" + read-only mod card list of known mods; checkbox "I understand that some of the mods won't be imported" required when some are unknown; button "Import" (disabled if no known mods, or unknown exist and not acknowledged; autofocused).
- [ ] [core] Step "Are you going to be updating an existing profile or creating a new one?" buttons "Import new profile" / "Update existing profile".
- [ ] [core] Create branch: "Import a profile" + description, name input prefilled with profile name from file, same validation tags; button "Create" (danger when invalid); Enter submits.
- [ ] [core] Update branch: warning "All contents of the profile will be overwritten with the contents of the code/file." + "Select a profile below:" dropdown of existing profiles (default = active); button "Update profile: {profileName}".
- [ ] [core] Import in progress (not closable): title shows phase: "Downloading mods: {progress}%", "Downloading mods: {progress}% of {totalSize}", "Cleaning up", "Applying changes to updated profile", "Copying mods to profile: {progress}%", "Copying configs to profile: {progress}%"; body "This may take a while, as files are being downloaded, extracted, and copied." / "Please do not close {appName}."
- [ ] [core] Import behaviour: download known mods (exact versions from file) to cache, install into profile (mods disabled in file are installed disabled), extract `config/` from zip into profile; Update is done into a temp `_profile_update` profile and only swapped over the target on success; on failure temp is removed and error shown. On success the imported profile becomes selected.

---

## 6. Manager layout (left navigation menu)

- [ ] [core] Nav header label = active game display name.
- [ ] [core] Split launch button: main part shows play icon + "Start modded" or "Start vanilla" (currently selected mode, default Modded, not persisted); caret part opens click-dropdown with the other mode to switch; clicking main part launches in the selected mode.
- [ ] [core] Launch flow: if game directory unset, auto-detect it and save; if not resolvable / folder missing -> error "Failed to start {game}" / "The {game} folder does not exist" / "Set the {game} folder in the Settings screen". Modded: link profile files into game dir (tracked as `linkedFiles`) then start modded with loader args; Vanilla: start with vanilla args. Opens GameRunning modal; on error closes it and shows error.
- [ ] [core] Section "Mods": "Installed" (folder icon + count tag of installed mods) and "Online" (globe icon + count tag of currently filtered online mods + small download icon linking to Downloads page). Active route's tag highlighted; Online item also highlighted on Downloads page.
- [ ] [core] Section "Other": "Config editor" (edit icon), "Settings" (cog), "Help" (question).
- [ ] [core] The Manager component wraps only Installed / Online / Settings; Config editor, Help and Downloads are siblings. Every (re)entry into the Manager (e.g. Online -> Help -> Online) loads installed-list ordering settings and resets online mod filters (NSFW off, all category buckets cleared, sort Relevance/Standard); leaving it clears the online search text. "Show deprecated mods" is NOT reset (survives for the session).

### 6.1 GameRunning modal
- [ ] [core] Steam: "{gameName} is launching via Steam" + "Close this message to continue modding." + "If this is taking a while, it's likely due to Steam starting." + "Please be patient, and have fun!". Non-Steam: "{gameName} is starting" + "Close this message to continue modding.". Close via X/background.

### 6.2 Export profile (activity bar dropdown + Settings entry)
- [ ] [core] "Export to file": error "Profile is empty" / "The profile must contain at least one mod to export it as a file." if no mods; folder dialog (title "Select the folder to export your profile to", button "Select export folder", default `<modroot>/exports`); writes `{profileName}_{unixMillis}.r2z` and reveals the file in the OS file manager. Cancel -> error "Failed to export profile" / "No export folder was selected".
- [ ] [core] "Export to code": same empty-profile check; builds `<modroot>/exports/{profileName}.r2z`; if > 20 MB -> error "The profile is too large to be exported as a code" (lists size, max, included file types, config folder; suggestion "You can still try exporting the profile as a file from the settings view."); uploads `"#r2modman\n" + base64(zip)` to `POST https://thunderstore.io/api/experimental/legacyprofile/create/`; returned key copied to clipboard and shown in "Profile exported" modal.
- [ ] [core] Export zip contents: `export.r2x` (YAML: profileName, mods [name, version major/minor/patch, enabled]), `config/` = profile `BepInEx/config`, plus other config-type files (.cfg .txt .json .yml .yaml .ini, excluding mods.yml) from the profile.
- [ ] [core] "Profile exported" modal: "Your code has been copied to your clipboard but may also be copied manually below:" + code with copy icon (code text replaced by "Copied to clipboard" for 1s) + "Done".

---

## 7. Manager - Installed mods (`/manager/installed/`)

### 7.1 Empty state
- [ ] [core] Icon + "Looks like you don't have any mods installed" / "You can click the Online tab on the left to browse all available mods."

### 7.2 Search & sort bar (sticky)
- [ ] [core] "Search" input (placeholder "Search for an installed mod"), 250ms debounce, trimmed; search keys = query lowercased split on space/underscore; a mod matches if EVERY key is a substring of (name with spaces/underscores removed) or of description.
- [ ] [core] "Sort" dropdown 1 (order): "Custom", "Mod name" (display name), "Author name", "Install date" (newest first). Persisted per game (`installedSortBy`, default Custom).
- [ ] [core] "Sort" dropdown 2 (direction): "Standard", "Reverse". Persisted per game (`installedSortDirection`, default Standard).
- [ ] [core] "Disabled" dropdown (disabled-mod position): "None" (HIDES disabled mods), "Custom" (no special placement), "First", "Last". Persisted per game (`installedDisablePosition`, default Custom).

### 7.3 Banners above the list
- [ ] [core] Update-available banner: "You have {n} mod with an update available." / "You have {n} mods with updates available." + link "Update all?" (opens Update-all modal) + X to dismiss (session-only dismissal, not persisted; reset when manager state resets).
- [ ] [minor] Portable-build manager-update banner: if running portable and GitHub releases API (`https://api.github.com/repos/ebkr/r2modmanPlus/releases`) shows a newer non-draft release: "An {appName} update is available." + link "Click here to go to the release page." -> `https://github.com/ebkr/r2modmanPlus/releases/latest`. Silent if offline.
- [ ] [core] Concerning-package banner: "You have mods that can no longer be found on Thunderstore." + link "Click here to review packages." -> applies "Unlinked" filter.
- [ ] [core] Active filter chips (currently only "Unlinked"): chip with delete X removes the filter; "Unlinked" filter shows only concerning packages and auto-removes when none remain.

### 7.4 Installed mod card (expandable)
- [ ] [core] Header: mod icon 48x48 (from profile/cache; `/unknown.png` fallback), title = display name + byline "v{version} by {author}"; disabled mods shown struck-through with warning tag "Disabled" (tooltip "This mod will not be used in-game"); deprecated mods show danger tag "Deprecated" (tooltip "This mod is potentially broken"). Concerning cards get a highlighted "concern" style.
- [ ] [core] Header icon row (always visible): unlink icon if package was ever "concerning" incl. trusted ones (tooltip "This package can no longer be found on Thunderstore"); heart donate icon if Thunderstore donation link (tooltip "Donate to the mod author"); cloud-upload icon if not latest version (tooltip "An update is available", click = update); exclamation icon if dependencies missing or disabled (tooltip "There is an issue with the dependencies for this mod"); enable/disable switch (tooltip "Disable"/"Enable") - hidden for mod-loader packages.
- [ ] [core] Drag handle (grip icon, tooltip "Drag to reorder") shown ONLY when reordering allowed (see 7.6).
- [ ] [core] Expand/collapse chevron (tooltips "Expand"/"Collapse"); clicking header toggles; initial state follows "Expand cards by default" setting.
- [ ] [core] Expanded body: description; "Installed on: {formattedDate}" (long date format, if known); "Released on: {formattedDate}" (Thunderstore version creation date, if known); concerning-package warning box: "This mod was originally downloaded from Thunderstore, but can no longer be found on the site." + bold "It is recommended that you remove this mod." + button "Review mod".
- [ ] [core] Expanded footer buttons: "Uninstall"; "Disable"/"Enable" (not for mod loaders); "Associated"; "Website" (external link icon); "Update" (only if outdated); "Download dependency" (only if missing deps - opens version-select for the FIRST missing dependency; if not in mod list -> error "{dep} could not be found" / "You may be offline, or the mod was removed from Thunderstore." / "The dependency may not yet be published to Thunderstore and may be available elsewhere."); "Enable {dependencyName}" (only if a dependency is disabled - enables the first disabled dependency plus its deps); "Donate" (heart) if donation link.
- [ ] [minor] Funky mode: overlays `funky_mode.png` on every mod icon (installed + online lists).
- [ ] [minor] Skeleton cards (name, "v{version}", "By {author}", Disabled tag) shown while the draggable list lazy-loads.

### 7.5 Enable / disable / uninstall behaviour
- [ ] [core] Enable: enables the mod AND all its (transitive, installed) dependencies, silently. Updates `mods.yml` and files on disk, then resolves file conflicts.
- [ ] [core] Disable: if any ENABLED dependant exists -> opens "Disabling {modName}" modal; else disables immediately. Concurrent toggles ignored while one is pending.
- [ ] [core] Disable modal: warning "Other mods depend on this mod. Select **Disable all** to disable dependent mods, otherwise they may cause errors."; "Mods to be disabled" list (mod + dependants); buttons "Disable all (recommended)" and "Disable {modName} only"; while running shows "Disabling {current}" + progress bar, buttons disabled and modal not closable.
- [ ] [core] Uninstall: if ANY dependant exists (enabled or not) -> "Uninstalling {modName}" modal; else uninstall immediately (no confirmation). Modal: warning "Other mods depend on this mod. Select **Uninstall all** to uninstall dependent mods, otherwise they may cause errors."; "Mods to be uninstalled" list; buttons "Uninstall all (recommended)" / "Uninstall {modName} only"; progress "Uninstalling {current}"; locked while running.
- [ ] [core] Mod loader packages cannot be disabled (switch and button hidden), but can be uninstalled.
- [ ] [core] Errors from enable/disable/uninstall -> error modal (ACTION_STOPPED); partial progress is still saved.

### 7.6 Drag-and-drop reorder (load order)
- [ ] [core] Reorder by dragging the grip handle; new order saved to `mods.yml` (under a file lock) and conflicts re-resolved.
- [ ] [core] Reordering allowed only when: order = Custom AND direction = Standard AND disabled position = Custom AND search empty AND "Unlinked" filter off. Save is also rejected otherwise (race guard).
- [ ] [minor] Auto-scroll while dragging near edges (sensitivity 100px), forced-fallback drag rendering.

### 7.7 Associated mods modal
- [ ] [core] Title "Mods associated with {modName}"; "Dependencies" list and "Dependants" list (installed mods, transitive); "This mod has no dependencies or dependants." if both empty; button "Done".

### 7.8 Concerning ("unlinked") package review modal
- [ ] [core] Concerning package = mod installed from Thunderstore (online source) whose package or exact installed version is no longer in the online list, and not marked trusted. Local imports are never concerning.
- [ ] [core] Modal "Review {modName}": warning "It is generally recommended to remove mods that have been removed from Thunderstore."; "This mod was originally downloaded from Thunderstore, but can no longer be found on the site." / "Mods may be removed at the author's request, for rule violations, or while undergoing verification by moderators." / "Other people will be unable to import this mod from exported profiles."; buttons "Mark version as safe" (sets trusted flag in mods.yml -> hides warning/banner, keeps unlink icon) and "Remove mod" (danger; uninstall flow incl. dependants modal).

### 7.9 Update single / update all
- [ ] [core] Update (card icon or button) opens the Download version-select modal for that mod (acts as installing a specific version).
- [ ] [core] Update-all modal: if none -> "No mods to update" / "Either all installed mods are up to date, or there are no installed mods." / "Close". Else "Update all installed mods" / "All installed mods will be updated to their latest versions." / "Any missing dependencies will be installed." / "The following mods will be downloaded and installed:" + list "{modName} will be updated to: {version}" + button "Update all" (UPDATE_ALL mode: latest version of every outdated mod + latest of any new deps).

---

## 8. Manager - Online / Thunderstore browse (`/manager/online/`)

### 8.1 Top bar
- [ ] [core] "Search" input (placeholder "Search for a mod"), 250ms debounce; same key-matching as installed search, against full name (`Owner-Name`) and description. Changing search resets to page 1.
- [ ] [core] "Sort" button -> Sort modal; "Filter" button -> Category filter modal.

### 8.2 Sort modal ("Change the ordering of mods")
- [ ] [core] "Sort behaviour" select: "Relevance" (default), "Last updated", "Alphabetical", "Download count", "Rating". "Sort direction" select: "Standard" (default), "Reverse". Button "Close" (also X/background). Applies live. Not persisted (reset each time Manager is entered).
- [ ] [core] Semantics: Standard = newest/most first for Last updated / Download count / Rating, A->Z by package name for Alphabetical; Reverse inverts. Relevance keeps Thunderstore API order and, when searching, bumps exact matches to top in this order: exact name/full-name, exact author, soft (space/underscore-insensitive) name, soft author.

### 8.3 Category filter modal ("Filter mod categories")
- [ ] [core] Three category pickers (dropdown "Select a category" + removable chips, or tag "No categories selected"): "Mods must contain at least one of these categories" (OR), "Mods must contain all of these categories" (AND), "Mods cannot contain any of these categories" (exclude). A category can be in only one bucket (dropdowns list only unselected categories). Categories come from the loaded package list.
- [ ] [core] Checkbox "Allow NSFW (potentially explicit) mods" (default off -> NSFW hidden).
- [ ] [core] Checkbox "Show deprecated mods" (default off -> deprecated hidden). Deprecated = package flagged deprecated on Thunderstore (dependency-chain propagation is present but disabled in source).
- [ ] [minor] Non-English locale shows note "Categories are provided Thunderstore and are unable to be translated."
- [ ] [core] Only closable via "Apply filters" (no X / background close). Filters apply live; not persisted.
- [ ] [core] Filter pipeline order: sort -> search -> NSFW -> deprecated -> exclude -> at-least-one -> all -> relevance bump.

### 8.4 Mod list (row cards) + pagination
- [ ] [core] Page size 40. Row card: icon (CDN-host substituted, funky overlay), package name, owner below; right icons: warning triangle if deprecated (tooltip "This mod is potentially broken"), map-pin if pinned (tooltip "Pinned on Thunderstore"), heart donate link (tooltip "Donate to the mod author"), check if installed (tooltip "Mod already installed"), pause-circle if NSFW (tooltip "Mod marked as NSFW").
- [ ] [core] Click a row toggles the preview panel for that mod (click again closes); selected row highlighted.
- [ ] [core] Pagination: numbered buttons for current page +/- 3, plus "1" and last-page buttons when outside the window, with "..." buttons (jump to the page just outside the window) when there is a gap; clicking scrolls to top. Always rendered: 1 page -> a lone "1" button; 0 results -> no buttons. Info notes: >1 page "Use the numbers below to change page"; 0 results "No mods matching search found" (if any mods exist) or "No mods available".
- [ ] [core] Mod-list-not-loaded banner (only if the list was never loaded this session): in-progress status text; or "Error refreshing the mod list." + "View error details" link (opens error modal) + "The manager will keep trying to refresh the mod list in the background."; or (downloads active) "An error occurred when refreshing the mod list from Thunderstore." / "However, the mod list can't be refreshed while there are mod downloads in progress." / "Please wait for the downloads to finish before continuing."; else "An error occurred when refreshing the mod list from Thunderstore. Would you like to try again now?" ("try again now" is a link that triggers sync).
- [ ] [core] Online mods count shown in nav = filtered count.

### 8.5 Preview panel (mod detail view, right split pane)
- [ ] [core] Resizable via vertical drag handle (grip); width persisted globally (`previewPanelWidth`, default 450px), max = window width minus nav width.
- [ ] [core] Close button (X). Header: package name, "By {author}".
- [ ] [core] Collapsible "Package information" (open by default, re-opens when switching mod): NSFW warning "This mod may contain potentially explicit material" (if NSFW); description; "Downloads: {downloads}"; "Likes: {likes}" (rating score); "Last updated: {date}" (long format, locale-aware); "Categories: {categories}" (comma list or "None").
- [ ] [core] Sticky button group: "Download" (primary -> version-select modal), "View online" (package URL), "Donate" (only if donation link).
- [ ] [core] Tabs: "README", "CHANGELOG", "Dependencies ({dependencyCount})". README/CHANGELOG fetched as HTML from `https://thunderstore.io/api/cyberstorm/package/{owner}/{name}/v/{latestVersion}/{readme|changelog}/` (URL transformed for CDN), rendered as HTML with markdown styling; links inside open externally (`#` anchors stay internal). "Fetching data" while loading README; errors "Unable to fetch README" / "Unable to fetch CHANGELOG" + message.
- [ ] [core] Dependencies tab: full transitive dependency list of the latest version (sorted by name, excluding the mod itself) as read-only expandable cards; "This mod has no dependencies" if empty.
- [ ] [core] Read-only online card (used in Dependencies tab and profile-import review): name (+ "Pinned" info tag or "Deprecated" danger tag with struck-through name), "By {owner}", expandable description, "Last updated: ...", "Categories: ...", buttons "Website" and disabled stat buttons (download icon + count, thumbs-up + rating). (Non-read-only variant would add "Download", "Donate", installed check, donate icon.)
- [ ] [minor] Switching mod while panel open resets to README tab and reloads; stale responses for the previous mod are discarded.

### 8.6 Download version-select modal ("Select a version of {modName} to download")
- [ ] [core] Text "It's recommended to select the latest version of all mods." / "Using outdated versions may cause problems."
- [ ] [core] If installed: disabled select showing current version + arrow -> target version select. Version select lists all versions (newest first), default = latest, or the game's recommended mod-loader version if defined (auto-selected).
- [ ] [core] Tag next to select: "You must select a version" / "{version} is the recommended version" (green) / "{version} is the latest version" (green) / "{version} is an outdated version" (red).
- [ ] [core] Button "Download with dependencies": closes modal, downloads + installs selected version and dependencies (INSTALL_SPECIFIC: for normal mods, latest versions of dependencies NOT already installed - installed deps are not touched; for packages in category "Modpacks", exact pinned dependency versions, including already-installed ones).
- [ ] [core] Download cache: if enabled, already-cached versions are not re-downloaded; total size computed accordingly.
- [ ] [core] After install, mod-loader root files are synced into the game folder (non-fatal).

### 8.7 Download progress modal
- [ ] [core] Opens automatically on any install (except retries from Downloads page); closable (X/background) without cancelling - download continues in background.
- [ ] [core] Shows latest download: title "Downloading {modName}" or "Installing {modName}"; "Downloading: {progress}% of {totalSize}" / "Extracting: {progress}% of {totalSize}" / "Download complete"; progress bar; "Installing: {progress}%" or "Installing: waiting for download to finish"; second progress bar.
- [ ] [core] On failure: modal closes, download marked failed, error modal with suggestions and (if same profile) a "Retry" action button.
- [ ] [minor] There is no cancel-download control.

---

## 9. Download monitor (`/downloads/`)

- [ ] [core] Hero "Downloads" / "Monitor progress of downloads". Accessed via the download icon next to "Online" in nav.
- [ ] [core] Empty: "You don't have anything downloading" + link "Click here to download something" -> Online.
- [ ] [core] "Clear finished" button (X icon) removes all non-active (installed/failed) entries.
- [ ] [core] Entries for current profile only, newest first; title = comma-joined user-friendly names of the initially requested mods.
- [ ] [core] States: failed ("Download failed", red bar); installed ("Download complete", green bar); downloading/extracting ("Downloading: {modName}" or "Extracting: {modName}", "{progress}% of {totalSize}" + bar, alongside "Installing: {modName}" / "Waiting for download to finish" with empty bar); installing ("Download complete" + "{100}% of {totalSize}" + full bar, alongside "Installing: {modName}" / "{progress}% complete" + bar).
- [ ] [core] Per-entry buttons: Retry (failed only; tooltip "Retry"; re-runs without opening progress modal) and Remove (failed or installed; tooltip "Remove").
- [ ] [minor] Download list is in-memory only (lost on restart).

---

## 10. Config editor (`/config-editor/`)

### 10.1 File list
- [ ] [core] Hero "Config editor" / "Select a configuration file to edit"; warning "Configuration files are generated after launching the game, with the mod installed, at least once."
- [ ] [core] Loading: spinner + "Looking for config files".
- [ ] [core] Files found: recursively in active profile folder, extensions .cfg .txt .json .yml .yaml .ini; excluded dirs `dotnet`, `_state`; excluded `manifest.json` in each `BepInEx/plugins/<mod>/` root; special-case `UE4SS-settings.ini` always added. Display name = path relative to profile.
- [ ] [core] "Search" input (placeholder "Search for a config file"), case-insensitive substring on name (instant, no debounce).
- [ ] [core] "Sort" selects: "Name" / "Last updated" (file mtime) and "Standard" / "Reverse".
- [ ] [core] Each file is an expandable card with buttons "Edit config", "Open file" (opens with OS default app), "Delete" (trash icon; deletes immediately WITHOUT confirmation; error "Failed to delete config file" / "Try running {appName} as an administrator.").

### 10.2 Editor
- [ ] [core] Hero = file name, subtitle "Editing config file". Buttons "Save" and "Cancel" (both return to list; Save writes first).
- [ ] [core] `.cfg` files -> structured (BepInEx) editor; all other types -> raw text editor (plain-text editor, no formatting; Save writes the full text).
- [ ] [core] Structured editor: left "Sections" index (anchor links to sections); each section title clickable to collapse/expand; collapsed shows "(1 hidden)" / "({count} hidden)".
- [ ] [core] Parsing: lines `[Section]` start sections; `#` lines are comments attached to the next `key = value`; `##` = description (normal text), single `#` = metadata (small text); value = everything after first `=` (trimmed). Entries before the first section are dropped.
- [ ] [core] Per entry: bold name, comment lines (first 5, each truncated at 200 chars + "..."), "Show more"/"Show less" toggle when longer.
- [ ] [core] Widget by metadata: comment contains "# Setting type: Boolean" -> select true/false; contains "# Multiple values can be set at the same time by separating them with" -> multi-select (dropdown "Select an option" + removable chips; saved joined with ", "); contains "# Acceptable values:" -> single select (options from that line, comma-split, trimmed, sorted; current value kept as extra option if not listed); else text input.
- [ ] [core] Save format: `[Section]` + blank line, then per entry its raw comment lines, `key = value`, blank line (original spacing normalized).

---

## 11. Settings (`/manager/settings/`)

### 11.1 Layout
- [ ] [core] Hero "Settings" / "Advanced options for {appName}: {version}".
- [ ] [core] Left "Sections" menu with categories (exact order): "All" (default), "Directories", "Profile", "Appearance", "Debugging", "Modpacks", "Other". Selecting one shows only that category's entries; "All" shows all grouped in that order.
- [ ] [core] Sticky "Search" input (placeholder "Search for a setting"), 250ms debounce. An entry is visible if every search key (split on space/underscore) is found in the entry's localized `searchTerms` list (with `{gameName}` substituted) plus entry-specific dynamic values (listed per entry below). Search combines with category selection.
- [ ] [core] Each entry rendered as: small category caption, title, description, control area.

### 11.2 Directories
- [ ] [core] **"Data and profile folders"** - "The folder where mods are stored for all games and profiles." / "Changing the data folder does not move or delete existing profiles. They will however remain in the old folder." Rows: "Data folder" (read-only path or "Not set") + "Change" (folder dialog title "Select a new folder to store {appName} data", button "Select data folder"; validates folder, writes an override file, saves `dataDirectory`, then RESTARTS the app) + "Browse" (opens folder in OS); "Profile folder" (read-only active profile path) + "Browse". Search extras: both paths. Search terms: Data and profile directories, Change, Browse, Folder, Directory.
- [ ] [core] **"{gameName} folder"** - "The game directory is required to place the appropriate files correctly." + (Steam only) "{gameName} will launch without mods if this is not set appropriately." Read-only path or "Not set"; "Change" opens file dialog "Locate {gameName} executable" (button "Select executable", filters = game exe names, default path = current dir or default Steam library path per OS); selected file must match one of the game's exe names (case-insensitive) else Incorrect-game-directory modal; saves dirname of realpath. Xbox Game Pass: dialog "Locate gamelaunchhelper executable", must be `gamelaunchhelper.exe` else error. "Browse" opens folder. Link "I'm not sure what this should be" -> `https://github.com/ebkr/r2modmanPlus/wiki/Why-aren't-my-mods-working%3F#games-via-steam`. Search extras: path.
- [ ] [core] **"Steam folder"** (only for games installed via Steam) - "The Steam folder containing the Steam executable." / "This is how {appName} will launch the game." Read-only path; "Change" -> dialog "Locate Steam executable" (button "Select executable", filter exe/sh/app, default per-OS Steam path); must be `steam.exe` (Windows) / `steam.sh` (Linux) / `steam.app` (macOS) else Incorrect-Steam-directory modal; saves dirname (global `steamDirectory`). "Browse" opens it. Search extras: path.

### 11.3 Profile
- [ ] [core] **"Export profile"** - "Export your mod list and configs to share with friends and get an identical profile quickly and easily." Buttons "As a file" / "As a code" (spinner on active one, both disabled while exporting). Behaviour = section 6.2.
- [ ] [core] **"Change mod state"** - "Enable / disable all of the mods in your profile." + status "All of your mods are currently enabled." / "All of your mods are currently disabled." / "You have 1 mod disabled." / "You have {count} mods disabled."; buttons "Enable all mods" / "Disable all mods" (spinners; both disabled during either); after completion navigates to Installed. (Disable-all does not show dependants modal.)
- [ ] [core] **"Update all mods"** - "Quickly update every installed mod to their latest versions. {status}" where status = "1 mod has an update available." / "{count} mods have an update available."; button "Update all mods" (disabled when 0) opens Update-all modal.
- [ ] [core] **"Import local mod"** - "Install a mod offline from your files. Not all mods can be installed locally." Button "Import local mod" opens Local file import modal (section 12.10).

### 11.4 Appearance
- [ ] [core] **"Theme"** - "Choose between a light or dark appearance for the manager." Select "Light" / "Dark" (default Dark); applied immediately; persisted globally (`darkTheme`).
- [ ] [core] **"Expand cards by default"** - "Show mod cards fully expanded rather than collapsed when opening a mod list." Switch labelled "Expanded" / "Collapsed" (default Collapsed); persisted globally (`expandedCards`).
- [ ] [minor] **"Enable funky mode"** - "It's funky mode." Switch "Enabled" / "Disabled" (default off); persisted globally (`funkyModeEnabled`); overlays funky image on mod icons.

### 11.5 Debugging
- [ ] [core] **"Launch arguments"** - "Provide custom arguments that are added when starting the game." Button "Set launch arguments" opens Launch arguments modal (12.6).
- [ ] [core] **"Reset {gameName} installation"** (only for Steam games) - "Fix problems caused by corrupted files or files left over from manual modding attempts. This will delete all contents of the {folderName} folder and will verify files through Steam." (folderName = Steam folder name, code-styled). Button "Reset installation" opens Steam installation validation modal (12.8).
- [ ] [core] **"Change launch behaviour"** (only Linux/macOS AND Steam game) - "Select a specific launch behaviour. You can tell the manager that a game is explicitly using either Native or Proton." / "The current launch behaviour is set to: **{Auto|Native|Proton}**." Button "Change launch behaviour" opens Launch type modal (12.7). Search extras: current launch type. Search terms include Proton, Native, Auto.
- [ ] [core] **"Copy log to clipboard"** - "Copy the contents of the log file to your clipboard, formatted for Discord." Button same label (spinner). Log path by loader: BepInEx/BepisLoader `BepInEx/LogOutput.log`; MelonLoader `MelonLoader/Latest.log`; ReturnOfModding `ReturnOfModding/LogOutput.log`; GDWeave `GDWeave/GDWeave.log`; GDPatch `GDPatch/output.log`; UMM `UMM/Core/Log.txt`; Rivet `Rivet/RivetLoader.log` (relative to profile). If text < 1992 chars wrapped in ``` code fence, else copied raw. Error "Failed to copy the log to the clipboard".
- [ ] [core] **"Copy troubleshooting info to clipboard"** - "Copy settings and other information to your clipboard, formatted for Discord. Share this when requesting support." Copies, inside ``` fences: `App: {APP_NAME} v{VERSION}`, `Game: {displayName} ({storePlatform})`, `Steam path`, `Game path`, `Profile path` (Windows usernames masked; "-" if unresolvable), `Custom launch arguments` ("-" if none), `Mod list in cache: {n} mods, hash updated {date|never}`, `Mod list in memory: {n} mods, updated {date|never}`. Error "Failed to copy troubleshooting information".
- [ ] [core] **"Mod cache"** - "Downloaded mods are kept in a cache so that they don't need to be downloaded again." Switch "Enabled" (hint "Reusing cached downloads (recommended)") / "Disabled" (hint "Ignores the cache when downloading mods. Re-downloads each time." + "Mods will still be written to the cache and will continue to use disk space."); persisted globally (`ignoreCache`). Button "Clean cache" (spinner) + hint "Removes cached mods that aren't in any profile to free up storage space." - deletes every `<modroot>/cache/<mod>/<version>` not referenced by any profile's mods.yml (keeps `_state`), removing online state files too. No confirmation.
- [ ] [minor] **"Toggle preferred Thunderstore CDN"** - "Switch the CDN until the app is restarted. This might bypass issues with downloading mods." / "Current: {label} ({host})." where label "Main CDN" or "Mirror #{i}". Button "Toggle preferred CDN" cycles to the next CDN (wraps). Not persisted. Search extras: label + host.

### 11.6 Modpacks
- [ ] [minor] **"Show dependency strings"** - "View a list of installed mods with their version strings, as used inside the dependencies array of a manifest.json file. Shows dependency strings for {modCount} mod(s)." Button "Show dependency strings" opens Dependency string list modal (12.5).

### 11.7 Other
- [ ] [core] **"Online mod list"** - "Check for new mod releases, or clear the local copy." + status: during refresh the live mod-list status (or "Refreshing..."); "Error refreshing the mod list: {message}"; "Refreshing the mod list is disabled while there are active downloads."; "Last updated on: {date}" (long format); "No API information available". Buttons "Refresh" (disabled while refreshing or downloads active; triggers sync) and "Delete copy" (disabled while refreshing; wipes this game's cached package DB, status "Resetting mod list cache"; error "Failed to clean the online mod list"). No confirmation.

---

## 12. Modal catalogue (every modal and where it's opened)

- [ ] [core] 12.1 **Platform selection** - "Which store manages your game?" / radio per platform / "Select platform" (Game selection).
- [ ] [core] 12.2 **Create profile**, **Rename profile**, **Delete profile**, **Import profile wizard** (8 steps) - section 5.
- [ ] [core] 12.3 **Error modal** (global) - section 1.2. **Settings-loader error** - section 1.3.
- [ ] [core] 12.4 **Game running** - section 6.1.
- [ ] [minor] 12.5 **Dependency string list** - title "Dependency string list", list of `{name}-{version}` for every installed mod (name = `Owner-Name`), button "Close"; closable via X/background.
- [ ] [core] 12.6 **Set custom launch arguments** - "Some arguments are provided by default:"; "Modded:" + quoted loader argument list (or "These arguments will be available after installing a mod loader."); "Vanilla:" + quoted vanilla args; bold "Please note that these are called against the Steam executable. Be careful when entering custom launch arguments."; text input (placeholder "Enter arguments") prefilled with saved per-game `launchParameters`; button "Update launch arguments" saves and closes. Closing without button discards edits.
- [ ] [core] 12.7 **Set launch behaviour** (Linux/macOS only; mounted only on those platforms) - radios "Auto" / "Native" / "Proton" (current preselected); when Auto shows determined result "Your game will be started using the "Native" option" / "...the "Proton" option" (Proton = Linux + Steam/Steam-direct + game detected as Proton); if determined Native and wrapper args not detected in Steam launch options: "We were unable to determine if the required wrapper arguments have been set." / "If you have not yet done this manually, please add the following launch arguments to the game's properties on Steam:" + code `"<modroot>/linux_wrapper.sh" %command%` (macOS: `macos_proxy`) + "Copy launch arguments" button (brief loading state); button "Update" saves per-game `launchType` and closes.
- [ ] [core] 12.8 **Clear the {gameName} installation directory** - danger note "This will delete all files in the game directory."; "This will delete the game directory and will prompt Steam to verify the integrity of {gameName}."; "Please check the Steam window for validation progress. If the window has not yet appeared, please be patient."; danger button "I understand" (loading/disabled while running) -> deletes game folder contents and triggers Steam verify; errors -> error modal.
- [ ] [core] 12.9 **Failed to set the {gameName} folder** - "The selected executable must be any of the following:" + bold list of exe names + "If this error has appeared but the executable is correct, please run as administrator." + "I understand". **Failed to set the Steam folder** - "The steam executable was not selected." / "If this error has appeared but the executable is correct, please run as administrator." / "I understand".
- [ ] [core] 12.10 **Import mod from file** (local mod import) - step 1: "Please select a zip or DLL to be imported." / "Zip files that contain a manifest file will have some information pre-filled. If a manifest is not available, this will have to be entered manually." + "Select file" (OS dialog "Import local mod from file", no filter); while dialog open "Waiting for file. This may take a minute.". (These step-1 strings are defined but most likely NOT displayed in the current build because the template uses legacy Vue 2 `slot="body"` syntax; recommend showing them.) Step 2 form: "Mod name" (placeholder "Enter the name of the mod"), "Author" (placeholder "Enter the author name", default "Unknown"), "Description (optional)" (placeholder "Enter a description"), "Version" with numeric "Major"/"Minor"/"Patch" (min 0); button "Import local mod".
- [ ] [core] 12.10a Local import prefill: if .zip with root `manifest.json` -> valid Thunderstore manifest fills name/author/description/version (dependencies kept); invalid manifest -> name/description/version from JSON, author inferred from filename, dependencies kept; otherwise infer from filename: `Author-Name-Version` (3 hyphen parts), `Name-Version` (2), same with underscores, else whole filename as name; version parts sanitized to leading digits.
- [ ] [core] 12.10b Local import validation messages (warning box): "The mod name must not be empty." / "The mod author must not be empty." / "Major, minor, and patch must all be numbers." / "Major, minor, and patch must be whole numbers greater than 0." (shown for negatives) / "Profile is not selected.". Import: manifest name = `{Author}-{Name}`, display name = Name; .zip extracted to cache with manifest, other files (e.g. .dll) placed in cache; then installed into the active profile; mod list refreshed and modal closes. Closing resets the form.
- [ ] [core] 12.11 **Mods associated with {modName}**, **Disabling {modName}**, **Uninstalling {modName}**, **Review {modName}** (concerning) - section 7.
- [ ] [core] 12.12 **Update all installed mods** / **No mods to update** - section 7.9.
- [ ] [core] 12.13 **Change the ordering of mods** (sort), **Filter mod categories** - section 8.
- [ ] [core] 12.14 **Select a version of {modName} to download**, **Download progress** - section 8.
- [ ] [core] 12.15 **Profile exported** (code) - section 6.2.
- [ ] [minor] Generic modal behaviour: background click and top-right X close it unless `canClose=false` (category filter, import refresh/in-progress, import-code while loading, disable/uninstall while running).

---

## 13. Help (`/help/`)

- [ ] [core] Hero "Help" / "Common problems and their potential solutions". Sticky tabs: "General", "Game not starting", "Mods not appearing", "Updating".
- [ ] [core] General: "Get started by installing mods" (Online tab instruction; "Once you've installed the mods you'd like to use, just click **Start modded** in the top left."); "Slow game with mods / stuttering?" (bisect advice + optimization mods note); "Dedicated servers" (copy profile folder into server folder); "Launching the game from outside the mod manager" ("By design your experience by starting the game through Steam will be vanilla (un-modded).", "You will need to place the corresponding argument in your platform's relevant launch parameter area.", "For Steam, this would be located in the game's properties.", "Your current argument would be:" + code of the actual modded launch args (Windows: quoted loader args; Linux/macOS Native: wrapper args + loader args; Proton: `%command% ` + loader args) or "These parameters will be available once a mod loader has been installed.").
- [ ] [core] Button "Copy launch arguments" (only when args exist) copies them (400ms loading state).
- [ ] [minor] Game not starting: "A red box appears when I try to start the game" / "There is usually a suggestion at the bottom of the red box. It may resolve the issue."; "I'm taken to the Steam store page" / "You must have a legal copy of the game when using {appName}. You can purchase it from the store page."; "A text window appears and closes immediately" / "Try running "Reset {gameName} installation" on the Settings screen." / "If it persists, force exit Steam and start modded with Steam closed."
- [ ] [minor] Mods not appearing: "Potential solutions" / "The most common issues are solved by following the instructions exactly as listed on the wiki." + link "Go to the wiki" -> `https://github.com/ebkr/r2modmanPlus/wiki/Why-aren't-my-mods-working%3F`.
- [ ] [minor] Updating: "Automatic updates" ("The manager updates automatically on close assuming an update is available.", "Updates are downloaded in the background.", "You may receive a prompt to run "old_uninstaller" as an admin. This is the updater.", "If a problem occurs with an update, download and run the latest installer."); "I don't want updates" / "On GitHub there is a portable version that doesn't auto update. You are however prompted that an update is available."

---

## 14. Background processes

- [ ] [core] Background Thunderstore mod-list refresh every 5 minutes (not on Game selection or Splash routes; skipped if a refresh is already running or any download is active). Fetches package-list index (5 retries, 2s); if hash unchanged only updates timestamp, else downloads chunks (progress shown in activity bar) into the local package DB, reloads in-memory list and reloads profile mod list. Errors stored and surfaced in Online banner/Settings; first consecutive failure ignored silently, second consecutive failure is thrown.
- [ ] [core] Mod list status strings: "Checking for mod list updates from Thunderstore", "Loading latest mod list from Thunderstore: {progress}%", "Pruning removed mods from local cache", "Processing the mod list", "Almost done", "Resetting mod list cache".
- [ ] [core] Mod exclusion list: bundled `modExclusions.json`, then updated from `https://raw.githubusercontent.com/ebkr/r2modmanPlus/master/modExclusions.md` (newline-separated full names); excluded packages are dropped from the package list.
- [ ] [core] CDN connectivity check at boot: probes each Thunderstore CDN `/healthz` (5s timeout); first healthy becomes preferred (icon/download URLs rewritten to it, `cdn=` query param added to API calls); if none reachable -> error "Can't reach content delivery networks" (with VPN/hotspot suggestion); app still usable.
- [ ] [core] Ecosystem (supported games) schema update fetched on Game selection mount; status indicator + retry (section 3.6).
- [ ] [core] Concerning-package detection recomputed whenever game, installed list or online list changes (section 7.8).
- [ ] [core] "Is latest version" / updates available computed by comparing installed version with the cached Thunderstore latest version.

---

## 15. External integration: protocol handler, CLI, single instance, auto-update

- [ ] [core] Registers the app as OS default handler for the `ror2mm://` URL scheme (Thunderstore "Install with Mod Manager" button).
- [ ] [core] URL format: `ror2mm://v1/install/thunderstore.io/{Owner}/{PackageName}/{Version}/` (optional subdomain allowed: regex `ror2mm://v1/install/([a-zA-Z0-9]+\.)?thunderstore\.io/` stripped, trailing `/` stripped, remaining `/` replaced with `-` -> dependency string `Owner-PackageName-Version`), looked up in the active game's package DB.
- [ ] [core] Protocol install only allowed while on a manager route (manager, installed, online, settings, config-editor, help, downloads); otherwise error "Unable to install mod(s)" / "Mod installation via a link is not possible when a game and a profile are not selected" / "Please select a game and a profile before attempting to install a mod via a link."
- [ ] [core] Not found -> error "Mod does not exist" / "Unable to resolve {dep} to a suitable Thunderstore mod or version" / "Relaunch the manager to update the mod list. Ensure the correct game and profile is selected before opening the link."
- [ ] [core] Found -> install that exact version with dependencies (INSTALL_SPECIFIC, progress modal shown) into the active profile, then reload mod list.
- [ ] [core] Single-instance lock: a second launch quits and forwards its argv to the running instance, which restores/focuses its window and processes any `ror2mm://` URL in argv. The first instance also processes a `ror2mm://` URL from its own argv once the window has loaded.
- [ ] [core] No other CLI arguments are parsed by the UI.
- [ ] [core] Auto-update (installer builds): on every Game selection mount the app calls electron-updater "check for updates and notify" (downloads in background, installs on quit). Disabled under Flatpak.
- [ ] [minor] Portable builds (Windows: exe running from temp dir; Linux: not an AppImage) don't auto-update; instead show the GitHub-release banner (7.3).
- [ ] [core] App restart capability (used after changing data folder).

---

## 16. Persisted settings (for parity of state)

Global: `darkTheme` (true), `dataDirectory` (""), `expandedCards` (false), `funkyModeEnabled` (false), `ignoreCache` (false), `steamDirectory` (null), `lastSelectedGame`, `favouriteGames` ([]), `defaultGame`, `defaultStore`, `gameSelectionViewMode` (CARD), `previewPanelWidth` (450), `locale` ("en").
Per game: `gameDirectory` (null -> auto-detect on launch), `lastSelectedProfile` ("Default"), `linkedFiles`, `launchParameters` (""), `installedSortBy` (Custom), `installedSortDirection` (Standard), `installedDisablePosition` (Custom), `launchType` (AUTO), `lastSelectedPlatform`.
- [ ] [core] All of the above persisted and restored with the listed defaults.
- [ ] [minor] Legacy (v1, Risk of Rain 2 only) settings migrated on first run.
- [ ] [minor] Not persisted (session only): online sort/filters/search, launch mode (modded/vanilla) selection, update-all banner dismissal, preferred CDN, download history.
- [ ] [core] Profile data on disk: `<root>/<game>/profiles/<profile>/mods.yml` (mod list incl. enabled flag, order, install time, trusted flag); exports in `<modroot>/exports`; cache in `<modroot>/cache`.

---

## 17. Internationalisation
- [ ] [core] All UI strings come from a locale catalogue (keys as used in this spec); plural forms for counts ("1 mod ... | {count} mods ..."); date formats `short` (y, short month, day) and `long` (y, long month, day, short weekday, hour, minute) formatted with the locale's `metadata.locale`.
- [ ] [minor] Locale metadata: `name`, `locale`, optional `wip` tag text.

---

## 18. Features the request mentioned that do NOT exist in this r2modman version (do not invent; confirm with user)

- Online/Offline mode toggle: none. Offline behaviour is implicit: cached package list used when Thunderstore is unreachable; CDN-unreachable error shown at boot; Online banner/Settings show refresh errors.
- Drag-and-drop of .zip/.r2z files onto the window: none (no drop handlers anywhere). Local mods only via "Import local mod" file dialog; profiles only via Import wizard dialog/code.
- Keyboard shortcuts: none, except Enter-to-submit in Create profile, Rename profile, Import (code input and new-profile-name input) modals.
- CLI args: only a `ror2mm://` URL in argv (section 15).
- "Browse data folder": exists as "Browse" buttons in Settings > Data and profile folders (data folder + profile folder). There is no separate "browse data folder" menu action.
- "Clean mod cache": exists as "Clean cache" inside Settings > Mod cache.
- "Change game"/"Change profile": activity-bar game/profile buttons and "Back to game selection" link.
- Mod detail view: README/CHANGELOG/Dependencies tabs in the Online preview panel; no detail view for installed mods beyond the expandable card.
- Version picker on cards: no; version is chosen in the Download version-select modal.
- Downloads cancel / pause: not present.

---

## 19. Present in source but NOT reachable in the UI (do not ship as separate settings unless desired)

- `settings-components/entries/CleanOnlineModListCache.vue` ("Clean online mod list cache" / "Deletes the local copy of the mod list and retrieves a new one." / "Clean online mod list") - superseded by "Online mod list" > "Delete copy".
- `settings-components/entries/DownloadCache.vue` ("Download cache" / "When enabled, downloads will be skipped if an existing copy is already cached." / "Enabled (recommended)" / "Disabled") - superseded by "Mod cache" switch.
- `settings-components/entries/RefreshOnlineModList.vue` ("Refresh online mod list" / "Check for any new mod releases. {status}" / "Cache date: {date}") - superseded by "Online mod list" > "Refresh".
- `pages/Error404.vue` (sad image, "Sorry, nothing here... {code}" with "(404)", button "Go back" -> `/`) - no catch-all route references it.
- `breadcrumbs/BreadcrumbNavigator.vue` - route breadcrumbs (Games / Profiles / {profile}) defined but never mounted.
- `OnlineModList.vue` non-read-only mode (expandable online cards with Download/Donate/installed check) - only used read-only now; main browse uses row cards + preview panel.
- `DownloadMonitor` "conciseDownloadStatus" getter ("Downloading mods ({p}%)", "Installing mods ({p}%)", "Downloading and installing {n} mods...") - not displayed anywhere.
