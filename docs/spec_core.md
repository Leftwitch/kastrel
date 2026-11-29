# r2modman (r2modmanPlus 3.2.21): Core Technical Specification

Reverse-engineered from the TypeScript/Vue source in `ref/r2modmanPlus/src` (+ `src-electron` where the
Electron main process does the real I/O). Version under study: `ManagerInformation.VERSION = 3.2.21`,
`APP_NAME = "r2modman"`.

Conventions used in this document

* `ROOT`, `APPDATA_DIR`, `MOD_ROOT`, `PROFILE`, `CACHE` are the path variables defined in §1.
* "**as implemented (likely bug)**" marks behaviour that looks wrong but is what the code does. If you want
  behaviour/byte compatibility, reproduce it (or consciously deviate).
* `path.join` is Node's platform path module. On Windows it produces **backslashes**. Several persisted
  values (state files, linked files, rule routes) therefore contain OS-specific separators.
* "Package full name" = `Owner-Name` (Thunderstore `full_name`). "Dependency string" =
  `Owner-Name-Major.Minor.Patch`.
* JS sorting / `localeCompare` semantics are noted where relevant.

---------------------------------------------------------------------------------------------------

## 0. Table of contents

1. Directory layout, on-disk files and settings storage
2. Thunderstore API usage, package list, caching, filtering, dependency resolution
3. Profile export / import (.r2z, .r2x, profile codes)
4. Mod installation pipeline (all installers, install rules, state tracking, enable/disable, uninstall, update)
5. Game launching (per platform, per loader arguments, directory detection, ModLinker)
6. ecosystem.json schema and the Game model
7. Config editor (discovery, parser, save format)
8. Everything else (cache clean, copy log, troubleshooting, dependency strings, protocol links, …)
9. Consolidated gotcha list

---------------------------------------------------------------------------------------------------

## 1. Directory layout, on-disk files, settings

### 1.1 Base directories

Set in `App.vue` `onMounted`:

```ts
PathResolver.APPDATA_DIR = path.join(appData, 'r2modmanPlus-local');   // appData = electron app.getPath('appData')
PathResolver.CONFIG_DIR  = path.join(PathResolver.APPDATA_DIR, "config"); // legacy, migration only
PathResolver.ROOT = settings.getContext().global.dataDirectory || PathResolver.APPDATA_DIR;
try { await FileUtils.ensureDirectory(PathResolver.ROOT); } catch (e) { PathResolver.ROOT = PathResolver.APPDATA_DIR; }
await FileUtils.ensureDirectory(PathResolver.APPDATA_DIR);
```

`appData` per OS (Electron): Windows `%APPDATA%` (Roaming), Linux `~/.config` (or `$XDG_CONFIG_HOME`),
macOS `~/Library/Application Support`.

| Variable | Value |
|---|---|
| `APPDATA_DIR` | `<appData>/r2modmanPlus-local` (fixed) |
| `ROOT` | `global.dataDirectory` setting if non-empty and creatable, else `APPDATA_DIR` |
| `MOD_ROOT` | `ROOT/<Game.internalFolderName>` (set by `GameManager.activate`, dir created) |
| `PROFILE` | `MOD_ROOT/profiles/<profileName>` |
| `CACHE` | `MOD_ROOT/cache` |

`MOD_ROOT` is keyed by **`internalFolderName`**, not by the ecosystem game identifier and not by
`settingsIdentifier`. Several ecosystem entries share one `internalFolderName` (e.g. "Risk of Rain 2" and
"Risk of Rain 2 Dedicated Server" are both `RiskOfRain2`, settingsIdentifiers `RiskOfRain2` /
`RiskOfRain2Server`). They therefore share profiles, cache and the package DB, but have separate
per-game settings (dexie `games` row keyed by settingsIdentifier).

### 1.2 Full tree

```
<appData>/r2modmanPlus-local/                 (APPDATA_DIR)
├── config/
│   ├── window-state.yml                      (Electron main process, see 1.6)
│   └── conf.yml                              (LEGACY v2 settings; migrated + deleted if NEEDS_MIGRATION, see 1.5.4)
├── image-cache/<iconUrl path parts>          (game-selection icons fetched from CDN, see 6.6)
└── (everything below too, if ROOT == APPDATA_DIR)

ROOT/                                         (data folder; may be a custom folder)
├── .ddir.mm                                  (empty marker file, only in custom data folders, see 1.4)
├── log.txt                                   (app log, full rewrite each line, see 8.10)
├── latest-ecosystem-schema.json              (merged ecosystem cache, see 6.2)
├── _import_cache/
│   └── import.r2z                            (downloaded profile code payload, fixed name)
├── mods/                                     (LEGACY pre-multi-game layout; migrated, see 1.5.5)
└── <internalFolderName>/                     (MOD_ROOT)
    ├── profiles/
    │   ├── Default/                          (always exists logically)
    │   ├── <ProfileName>/                    (PROFILE)
    │   │   ├── mods.yml
    │   │   ├── _state/
    │   │   │   ├── <Owner-Name>-state.yml
    │   │   │   └── installation_state.yml
    │   │   ├── .doorstop_version             (shipped by BepInExPack ≥ doorstop4; read, never written)
    │   │   ├── doorstop_config.ini, winhttp.dll, …  (mod-loader root files)
    │   │   ├── BepInEx/{core,plugins,patchers,monomod,config,…}
    │   │   └── … (loader specific, see §4)
    │   └── _profile_update/                  (temporary, during "update existing profile" import)
    ├── cache/
    │   ├── _state/online/<Owner-Name-x.y.z>  (empty marker files: version was downloaded from Thunderstore)
    │   └── <Owner-Name>/<x.y.z>/             (extracted package; the .zip is deleted after extraction)
    │       ├── manifest.json, icon.png, README.md, …
    │       └── mm_v2_manifest.json           (only for locally imported mods)
    ├── exports/
    │   ├── <ProfileName>.r2z                 (profile code export temp file)
    │   └── (default folder of the "export as file" dialog)
    ├── linux_wrapper.sh, steam_executable_launch.sh, web_start_wrapper.sh (Linux/macOS only, copied from app statics)
    └── wrapper_args.txt                      (Linux flatpak launch only)
```

Electron's own userData directory (`<appData>/r2modman/`: productName) holds Chromium storage:
IndexedDB (`settings` and `tsPackages` Dexie databases) and localStorage. These are LevelDB blobs; a
Rust implementation cannot realistically share them and should store the same fields in its own files.

### 1.3 Profiles

* A profile is just a directory `MOD_ROOT/profiles/<name>`.
* `ImmutableProfile(name)` constructor **creates the directory** if missing (`ProfileImpl.ensureProfileDirectory`).
* Profile list (`ProfilesModule.updateProfileList`): `readdir(profiles)`; keep entries that are
  directories and whose lower-cased name is not `default` and not `_profile_update`; then
  `["Default", ...rest].sort()` (JS default sort = UTF-16 code-unit order; uppercase sorts before lowercase).
* Name sanitisation for create/rename/import target: `sanitize-filename(name).trim()` (npm
  `sanitize-filename`: removes `/ ? < > \ : * | "`, control chars `\x00-\x1f\x80-\x9f`, reserved names
  `^\.+$`, Windows reserved `con|prn|aux|nul|com[0-9]|lpt[0-9]` (case-insensitive, optional extension),
  trailing `.` and spaces, truncates to 255 bytes; replacement is `""`). Empty result → action ignored.
* "Profile exists" check used by the UI (`doesProfileExist`): returns **true** (i.e. treated as invalid)
  if name does not match `^([a-zA-Z0-9])(\s|[a-zA-Z0-9]|_|-|[.])*$`; otherwise case-insensitive
  comparison of the sanitised name with the profile list.
* Delete: `emptyDirectory(path)` then `rmdir(path)`, then select `Default`.
* Rename: `fs.rename(profiles/old, profiles/new)`, then select new profile (no cache prewarm).
* Last selected profile is stored in per-game setting `lastSelectedProfile` (default `"Default"`).
  If the stored profile directory no longer exists → falls back to `Default` (`ensureProfileExists`).

### 1.4 Custom data folder (`.ddir.mm`)

Settings → "Change data folder":

1. Folder picker (`openDirectory`, `showHiddenFiles`), default path `ROOT`.
2. `throwForInvalidFolder(folder)`:
   * valid if `folder === APPDATA_DIR`;
   * valid if folder contains a file whose lower-cased name equals `.ddir.mm`;
   * valid if folder is empty;
   * otherwise error "Selected folder is not empty".
3. Write empty file `<folder>/.ddir.mm`.
4. `global.dataDirectory = folder`, save, restart the app.

No data is moved; the new folder simply becomes `ROOT`.

### 1.5 Settings storage (Dexie / IndexedDB)

#### 1.5.1 Database

* DB name `"settings"` (`SETTINGS_DB_NAME`).
* Dexie schema version 1: `value: '++id,settings'`.
* Dexie schema version 75: `value: '++id,settings'`, `games: 'identifier,settings'`.
  Upgrade migrates legacy per-game tables (table name = settingsIdentifier, first row's `settings`) into
  `games` and clears them.
* Table `value`: single row, `id = 1`, `{ id: 1, settings: "<JSON string of global settings>" }`.
  Created with defaults on first read.
* Table `games`: rows `{ identifier: <Game.settingsIdentifier>, settings: "<JSON string of game settings>" }`.
  Created with defaults on first read of a game.
* `getLatest()` reads both inside a `rw!` transaction. `save()` updates **every** row of `value`
  with the global JSON, and `put`s the active game's row.
* Corrupt-settings recovery UI (`SettingsLoader.vue`): `indexedDB.deleteDatabase("settings")`, reload
  with defaults.

#### 1.5.2 Global settings (`ManagerSettingsInterfaceGlobal_V2`): defaults

```ts
{
  darkTheme: true,
  dataDirectory: "",              // "" => APPDATA_DIR
  expandedCards: false,
  funkyModeEnabled: false,
  ignoreCache: false,             // true => always re-download, ignore CACHE
  steamDirectory: null,           // string|null; Steam install dir (folder containing Steam.exe/steam.sh)
  lastSelectedGame: null,         // Game.internalFolderName
  version: 2,
  favouriteGames: [],             // list of Game.settingsIdentifier
  defaultGame: undefined,         // Game.internalFolderName ("remember this game" -> skip selection screen)
  defaultStore: undefined,        // Platform VALUE, e.g. "steam"
  gameSelectionViewMode: "Card",  // "List" | "Card"
  previewPanelWidth: 450,
  locale: 'en',
}
```

Note: `defaultGame`/`defaultStore` are `undefined` → **omitted** from the JSON string.

#### 1.5.3 Per-game settings (`ManagerSettingsInterfaceGame_V2`): defaults

```ts
{
  version: 2,
  gameDirectory: null,                 // string|null; game install folder
  installedDisablePosition: "CUSTOM",  // enum KEY of SortLocalDisabledMods
  installedSortBy: "CUSTOM",           // enum KEY of SortNaming
  installedSortDirection: "STANDARD",  // enum KEY of SortDirection
  lastSelectedProfile: "Default",
  launchParameters: "",                // raw string appended to launch command
  linkedFiles: [],                     // absolute game-dir paths copied by ModLinker last time
  launchType: "Auto",                  // LaunchType VALUE: "Auto" | "Native" | "Proton"
  lastSelectedPlatform: null,          // Platform VALUE, e.g. "steam"
}
```

Enum key vs value storage (important):

| Field | Stored as | Values |
|---|---|---|
| `installedSortBy` | key (via `EnumResolver.from`) | `CUSTOM`="Custom", `MOD_NAME`="Mod name", `AUTHOR`="Author name", `INSTALL_DATE`="Install date" |
| `installedSortDirection` | key | `STANDARD`="Standard", `REVERSE`="Reverse" |
| `installedDisablePosition` | key | `NONE`="None", `CUSTOM`="Custom", `FIRST`="First", `LAST`="Last" |
| `launchType` | value | `"Auto"`, `"Native"`, `"Proton"` (invalid → treated as undefined → Auto) |
| `lastSelectedPlatform` | value (`"steam"`); read back via `EnumResolver.from(Platform, v)` = key `"STEAM"` | |
| `defaultStore` | value | |

`getLaunchType(game)` only honours the saved launch type when the active platform is `steam`; otherwise
`Auto`.

`ManagerSettings.getSingleton(game)` caches one settings object; it is reloaded when
`game.displayName` differs from the cached game's displayName.

#### 1.5.4 Legacy `conf.yml` (pre-v3)

`CONFIG_DIR/conf.yml` (`ManagerSettingsInterface_Legacy`): `riskOfRain2Directory, steamDirectory,
lastSelectedProfile, funkyModeEnabled, expandedCards, linkedFiles, darkTheme, launchParameters,
ignoreCache, dataDirectory, installedSortBy, installedSortDirection, installedDisablePosition`.
Migrated into dexie (riskOfRain2Directory → gameDirectory) and the file deleted. Only runs when
`ManagerSettings.NEEDS_MIGRATION` is true, which nothing in the current code sets: effectively dead.

#### 1.5.5 Legacy folder migration

`FolderMigration.runMigration()` (run once on game selection screen): if `ROOT/mods` exists:
delete `ROOT/RiskOfRain2` (if exists, emptied + rmdir) then `rename(ROOT/mods, ROOT/RiskOfRain2)`.

### 1.6 window-state.yml

Written by Electron main (`yaml` package), `APPDATA_DIR/config/window-state.yml` (always APPDATA, not ROOT):

```yaml
windowWidth: 1200
windowHeight: 700
maximized: false
```

Defaults 1200×700. On maximize the previous width/height are kept and `maximized: true`.

### 1.7 localStorage keys (UI only)

`EcosystemGameStatus.RegisteredGames` (JSON array of ecosystem identifiers),
`EcosystemGameStatus.Game.<identifier>` (ms timestamp first seen). A game is "newly added" if first seen
< 3 days ago **and** it is not in the bundled ecosystem.json with an `r2modman` entry.

---------------------------------------------------------------------------------------------------

## 1.8 `mods.yml` (per profile mod list)

### 1.8.1 Location and creation

`PROFILE/mods.yml`. `getModList(profile)`:

```ts
await FileUtils.ensureDirectory(profile.getProfilePath());
if (!await fs.exists(profile.joinToProfilePath('mods.yml'))) {
    await fs.writeFile(profile.joinToProfilePath('mods.yml'), JSON.stringify([]));   // literal "[]"
}
const parsedYaml: any = parseYaml(fileContent) || [];     // js-yaml load
for (let modIndex in parsedYaml) parsedYaml[modIndex] = new ManifestV2().fromJsObject(parsedYaml[modIndex]);
```

Parse failure → `YamlParseError("Failed to parse yaml file of profile: <name>/mods.yml")`.

### 1.8.2 Serialisation

`saveModList`: **js-yaml 4** `dump(modList, { replacer })` where the replacer drops key `icon`
(returning `undefined` omits the key). No other options → js-yaml defaults: indent 2, block style,
sequences inside mappings indented (`noArrayIndent: false`), `lineWidth: 80` (long plain strings are
emitted as folded `>-` blocks), single-quote style when quoting is needed, empty arrays as `[]`,
empty strings as `''`, `undefined` values omitted.

Each element is a `ManifestV2` instance; keys come out in **class field declaration order**
(`fromJsObject` mutates a fresh instance, so file order never matters):

| # | Key | Type | Notes |
|---|---|---|---|
| 1 | `manifestVersion` | number | 1 for Thunderstore installs; 2 for local imports whose manifest had an author field |
| 2 | `name` | string | **package full name `Owner-Name`**: the identity key everywhere |
| 3 | `authorName` | string | Owner |
| 4 | `websiteUrl` | string | Thunderstore `package_url` for online installs |
| 5 | `displayName` | string | package `name` (no owner) |
| 6 | `description` | string | version description |
| 7 | `gameVersion` | string | `'0'` for online installs (quoted because numeric-looking) |
| 8 | `networkMode` | string | `both` for online installs, `''` for local |
| 9 | `packageType` | string | `other` / `''` |
| 10 | `installMode` | string | `managed` / `''` |
| 11 | `installedAtTime` | number | epoch milliseconds |
| 12 | `loaders` | string[] | always `[]` from online installs |
| 13 | `dependencies` | string[] | dependency strings of the installed version |
| 14 | `incompatibilities` | string[] | `[]` |
| 15 | `optionalDependencies` | string[] | `[]` |
| 16 | `versionNumber` | map | `{major, minor, patch}` numbers |
| 17 | `enabled` | bool | |
|: | `icon` |: | never written (replacer) |
| 18 | `onlineSource` | bool | true if `cache/_state/online/<dep-string>` existed at install |
| 19 | `trustedPackage` | bool | user acknowledged "concerning package" warning |

Example (byte-accurate shape for js-yaml defaults):

```yaml
- manifestVersion: 1
  name: bbepis-BepInExPack
  authorName: bbepis
  websiteUrl: https://thunderstore.io/c/riskofrain2/p/bbepis/BepInExPack/
  displayName: BepInExPack
  description: Unified BepInEx all-in-one modding pack - plugin framework, detour library
  gameVersion: '0'
  networkMode: both
  packageType: other
  installMode: managed
  installedAtTime: 1732870000000
  loaders: []
  dependencies: []
  incompatibilities: []
  optionalDependencies: []
  versionNumber:
    major: 5
    minor: 4
    patch: 2117
  enabled: true
  onlineSource: true
  trustedPackage: false
- manifestVersion: 1
  name: RiskofThunder-HookGenPatcher
  ...
  dependencies:
    - bbepis-BepInExPack-5.4.2117
  ...
```

List order = user's custom order (drag & drop saves the whole list). New installs are appended; a
re-installed/updated mod keeps its previous index.

### 1.8.3 Deserialisation (`fromJsObject`): exact rules

```ts
this.setManifestVersion(o.manifestVersion);  this.setName(o.name);  this.setAuthorName(o.authorName);
this.setWebsiteUrl(o.websiteUrl);  this.setDisplayName(o.displayName);  this.setDescription(o.description);
this.setGameVersion(o.gameVersion);  this.setNetworkMode(o.networkMode);  this.setPackageType(o.packageType);
this.setInstallMode(o.installMode);  this.setLoaders(o.loaders);  this.setDependencies(o.dependencies);
this.setIncompatibilities(o.incompatibilities);  this.setOptionalDependencies(o.optionalDependencies);
this.setVersionNumber(new VersionNumber(`${v.major}.${v.minor}.${v.patch}`));
this.icon = path.join(MOD_ROOT, 'cache', name, version, 'icon.png');
this.setInstalledAtTime(o.installedAtTime || 0);
this.setOnlineSource(o.onlineSource || false);
this.setTrustedPackage(o.trustedPackage || false);
if (!o.enabled) this.disable();
```

* Missing keys become `undefined` and are then **dropped on the next save** (no defaulting except
  `installedAtTime`, `onlineSource`, `trustedPackage`).
* **Missing or falsy `enabled` ⇒ mod is disabled.**
* Missing `versionNumber` throws (crash on load).

### 1.8.4 `VersionNumber`

`new VersionNumber(s)`: `s.split('.')` must have exactly 3 parts, each `Number.isInteger(Number(part))`
(so `""` → 0 is accepted, `"1e3"` → 1000 accepted, `"01"` → 1); on any failure the result is **0.0.0**
(no error). `toString()` = `${major}.${minor}.${patch}`. Comparison is numeric lexicographic.

### 1.8.5 Dependency string helpers

* `ManifestV2.getDependencyString()` = `${name}-${version}`.
* Name from a dependency string: `dep.substring(0, dep.lastIndexOf('-'))`.
* `splitToNameAndVersion(dep)`: `parts = dep.split('-')`; if `parts.length < 3` throw; version =
  last part; fullName = rest joined by `-` (supports legacy owners with hyphens).

---------------------------------------------------------------------------------------------------

## 1.9 Per-profile state files (`_state/`)

Written with the **`yaml` npm package v1.x** (`yaml.stringify`), parsed with `yaml.parse`. Different
library from mods.yml (js-yaml). A reimplementation must *read* any valid YAML; byte-identical output is
not required by r2modman (it always parses).

### 1.9.1 `_state/<Owner-Name>-state.yml`: `ModFileTracker`

```yaml
modName: Owner-Name
files:
  - - C:\Users\u\AppData\Roaming\r2modmanPlus-local\RiskOfRain2\cache\Owner-Name\1.0.0\Sideloader\x.hotmod
    - BepInEx\Sideloader\x.hotmod
```

* `files`: array of `[sourceAbsolutePathInCache, destinationPathRelativeToProfile]`.
* Source paths are **absolute** paths into the cache of the version installed (they are used later to
  re-copy files on enable / conflict resolution: so moving ROOT breaks them).
* Destination relative paths use **OS separators** (built with `path.join(rule.route, …)`).
* `addToStateFile` merges with an existing file for the same mod (Map keyed by source path, new
  entries overwrite), rewrites the file, then calls `overrideInstalledState`.
* Written by: STATE tracking method (InstallRulePluginInstaller), LovelyInstaller, LovelyPluginInstaller.

### 1.9.2 `_state/installation_state.yml`: `StateTracker`

```yaml
currentState:
  - - BepInEx\Sideloader\x.hotmod
    - Owner-Name
  - - BepInEx\Sideloader\y.hotmod.manager.disabled
    - Other-Mod
```

* `currentState`: array of `[profileRelativePath, owningModName]`.
* Disabled mods' entries carry the suffix `.manager.disabled` on the path (only inside this file; no such
  file exists on disk).
* See §4.7 for the conflict algorithm.

---------------------------------------------------------------------------------------------------

## 1.10 Cache

* Package version extracted to `CACHE/<Owner-Name>/<x.y.z>/` (see §2.6). The downloaded zip
  `CACHE/<Owner-Name>/<x.y.z>.zip` is deleted after successful extraction.
* "Already downloaded" test: `readdir(CACHE/<full_name>/<version>)` succeeds ⇒ cached (no integrity
  check; an empty or partial directory counts as cached).
* `CACHE/_state/online/<Owner-Name-x.y.z>`: empty file written after a successful online download
  (`markAsDownloadedFromOnline`; errors swallowed). Used to set `onlineSource: true` at install time.
* Local imports create `CACHE/<Author-Name>/<x.y.z>/` too (directory is emptied first if it exists).
* Settings toggle `ignoreCache` (global) forces a fresh download (the existing version dir is overwritten
  by extraction; it is not deleted first).


---------------------------------------------------------------------------------------------------

## 2. Thunderstore API usage

### 2.1 Endpoint inventory

| Purpose | Method / URL | Notes |
|---|---|---|
| CDN health check | `GET https://<cdnHost>/healthz?disableCache=<Date.now()>` | headers `Cache-Control: no-cache`, `Pragma: no-cache`, `Expires: 0`; 5 s timeouts |
| Ecosystem schema | `GET https://thunderstore.io/api/experimental/schema/dev/latest/` | `If-Modified-Since: <saved lastModified>`; 304 accepted; see §6.2 |
| Package list index (per game) | `GET <Game.packageIndex>[?cdn=<host>]` e.g. `https://thunderstore.io/c/riskofrain2/api/v1/package-listing-index/` | gzip blob → JSON `string[]` of chunk URLs |
| Package list chunk | `GET <chunkUrl with host replaced by preferred CDN>` | gzip blob → JSON array of package objects |
| Mod exclusions | `GET https://raw.githubusercontent.com/ebkr/r2modmanPlus/master/modExclusions.md` | newline-separated full names |
| Package download | `GET <version.download_url>[?cdn=<host>]` | e.g. `https://thunderstore.io/package/download/<Owner>/<Name>/<ver>/`; arraybuffer zip |
| README / CHANGELOG (preview pane) | `GET https://thunderstore.io/api/cyberstorm/package/<owner>/<name>/v/<latestVersion>/readme/` (or `/changelog/`) | JSON; uses field `html` |
| Profile code upload | `POST https://thunderstore.io/api/experimental/legacyprofile/create/` | body text, `Content-Type: application/octet-stream`; response `{ "key": "<uuid>" }` |
| Profile code download | `GET https://thunderstore.io/api/experimental/legacyprofile/get/<code>/[?cdn=<host>]` | response = plain text `#r2modman\n<base64>` |
| Game icons | `GET https://gcdn.thunderstore.io/assets/<iconUrl>` (host replaced by preferred CDN) | see §6.6 |
| App update check | `GET https://api.github.com/repos/ebkr/r2modmanPlus/releases` | not core |

All thunderstore.io URLs above pass through `transformPackageUrl()` (a no-op chain of registered
transformers in vanilla r2modman; Thunderstore Mod Manager uses it to rewrite hosts).

HTTP client: axios 0.24 (renderer, `webSecurity: false`, so no CORS restriction). No auth headers, no
custom User-Agent beyond Electron's default.

### 2.2 CDN selection

```ts
CDNS = [
  { protocol: 'https', host: 'ccdn.thunderstore.io' },
  { protocol: 'https', host: 'gcdn.thunderstore.io' },
  { protocol: 'https', host: 'hcdn-1.hcdn.thunderstore.io' },
];
```

* At startup `checkCdnConnection()` tries each CDN in order; the first `GET …/healthz` with status 200
  becomes `preferredCdn`. If none responds → error banner "Can't reach content delivery networks"
  (`preferredCdn` stays undefined).
* `addCdnQueryParameter(url)`: if a preferred CDN is set, add/replace query param `cdn=<host>`
  (implemented with `URL` + `URLSearchParams`, so existing params are preserved and re-encoded).
  Applied to: package index URL, version download URL (`ThunderstoreVersion.getDownloadUrl()`),
  profile-code GET URL. **Not** applied to the profile-code POST.
* `replaceCdnHost(url)`: replace hostname, port (from `host.split(':')`) and protocol with the preferred
  CDN. Applied to: chunk URLs, game icon URLs.
* Settings "Toggle preferred CDN": `preferredCdn = cdns[currentIndex + 1] || cdns[0]` (index -1 treated
  as 0). Label: index 0 or none → "Main CDN", else `Mirror #<i>`.

### 2.3 Package list index + chunks (the online mod list)

`fetchAndProcessBlobFile(url)` = long-running GET (`responseType: 'arraybuffer'`; abort if no progress
within 30 s initially, 60 s between progress events, 5 min total), then **gunzip** (fflate) the body
and `JSON.parse` it as UTF-8. The index is a gzip file even though served from an API URL; the client
does *not* rely on `Content-Encoding` (if your HTTP client transparently decompresses, you will get
the raw gzip bytes anyway because the payload itself is gzip: disable auto-decompression only if the
server ever adds `Content-Encoding`).

Index hash = **lower-case hex SHA-256 of the compressed (gzip) bytes** of the index response.

`fetchPackageListIndex` (retry 5 attempts, 2 s interval):

```ts
const packageIndexUrl = transformPackageUrl(game.thunderstoreUrl);   // = ecosystem packageIndex
const indexUrl = CdnProvider.addCdnQueryParameter(packageIndexUrl);
const index = await retry(() => fetchAndProcessBlobFile(indexUrl, {computeHash: true}),
                          {attempts: 5, interval: 2000, throwLastErrorAsIs: true});
// content must be string[] and non-empty, else error
const isLatest = await PackageDb.isLatestPackageListIndex(community /* = internalFolderName */, index.hash);
```

`fetchAndCachePackageListChunks` (sequential, one chunk at a time; each chunk retry 3 attempts, 5 s):

* For each chunk URL: `replaceCdnHost(url)`, fetch+gunzip, validate it is an array whose first element
  has a string `full_name` (empty array OK), drop packages whose `full_name` is in the exclusion set,
  upsert into DB (`community` = `internalFolderName`).
* If **all** chunks succeeded: store `{community, hash, date_updated: new Date()}` in `indexHashes`
  and prune DB packages of that community whose `full_name` was not seen in any chunk.
* If any chunk failed: error "Failed to fully refresh the online mod list. Some mod versions might be
  unavailable." with message `Only N out of M parts of the list were updated successfully`; hash not
  stored (so the next sync retries), nothing pruned.

Chunk element = Thunderstore v1 package-listing object. Fields consumed (the whole object is stored):

```jsonc
{
  "name": "BepInExPack",
  "full_name": "bbepis-BepInExPack",
  "owner": "bbepis",
  "package_url": "https://thunderstore.io/c/riskofrain2/p/bbepis/BepInExPack/",
  "donation_link": null,
  "date_created": "2019-…Z",
  "date_updated": "2024-…Z",
  "uuid4": "…",
  "rating_score": 1234,
  "is_pinned": true,
  "is_deprecated": false,
  "has_nsfw_content": false,
  "categories": ["Libraries"],
  "versions": [            // versions[0] is treated as LATEST (API order, newest first; never re-sorted)
    {
      "name": "BepInExPack",
      "full_name": "bbepis-BepInExPack-5.4.2117",
      "description": "…",
      "icon": "https://gcdn.thunderstore.io/live/repository/icons/….png",
      "version_number": "5.4.2117",
      "dependencies": ["Owner-Name-1.0.0"],
      "download_url": "https://thunderstore.io/package/download/bbepis/BepInExPack/5.4.2117/",
      "downloads": 123,
      "date_created": "…",
      "website_url": "…",
      "is_active": true,
      "uuid4": "…",
      "file_size": 12345
    }
  ]
}
```

Derived ("summary") values per package: `total_downloads = Σ versions[].downloads`,
`latest_version_number = versions[0].version_number`, `latest_description = versions[0].description`,
`latest_icon = versions[0].icon`.

### 2.4 Local package DB (Dexie `tsPackages`)

| Table | Key | Content |
|---|---|---|
| `packages` | `[community+full_name]` | full API package object + `community` |
| `summaries` | `[community+full_name]` | flattened summary (fields above): rebuilt from `packages` if empty |
| `indexHashes` | `&community` (+ index `[community+hash]`) | `{community, hash, date_updated}` |

* "Game has local cache" = an `indexHashes` row exists for the community. "Last updated" = its
  `date_updated`.
* Settings "Clean online mod list cache" (`resetCommunity`): delete all packages, summaries and the
  indexHashes row of the community.

A Rust port can store `packages` as e.g. one JSON/SQLite DB per community; only the semantics matter.

### 2.5 Sync schedule

* Splash screen (`SplashModule.getThunderstoreMods`):
  * if no local cache: fetch index; if that fails skip chunks; else fetch chunks; then load list from DB;
  * if local cache: load from DB immediately, then `syncPackageList` in background.
* `syncPackageList`: skip if already running or any download is active. Fetch index; if the hash is
  latest only re-store the hash (updates `date_updated`); else fetch chunks. Reload the in-memory list
  from DB unless (hash was latest **and** the in-memory list is non-empty).
* Background refresh: every **5 minutes** (`setInterval`), skipped on routes `index` and `splash`.
* UI "outdated" banner: last successful update > 1 hour ago.

### 2.6 Download pipeline (`BetterThunderstoreDownloader.download`)

For each combo (mod + version) in the given order, sequentially:

1. If `!ignoreCache && isVersionAlreadyDownloaded(combo)` → report EXTRACTED, skip.
2. `axios.get(version.getDownloadUrl(), {responseType: 'arraybuffer', headers: {'Content-Type': 'application/zip', 'Access-Control-Allow-Origin': '*'}})`
  : whole file in memory, progress via `onDownloadProgress`. (The download URL redirects to a CDN.)
3. `mkdirs(CACHE/<mod.full_name>)`, write `CACHE/<full_name>/<x.y.z>.zip`.
4. Extract with adm-zip `extractAllTo(CACHE/<full_name>/<x.y.z>, overwrite=true)` (**no zip-slip check**
   on this path; adm-zip itself sanitises `..` entries in recent versions), then delete the zip. On
   extraction failure: empty+rmdir the target dir and delete the zip, then fail with "Failed to extract …".
5. `markAsDownloadedFromOnline(combo)` → empty file `CACHE/_state/online/<Owner-Name-x.y.z>`.

Any failure aborts the whole batch (`throw`). Progress percentage = downloaded bytes / Σ `file_size` of
not-cached combos (100 if nothing to download).

Download status enum: `DOWNLOADING=0, EXTRACTING=1, EXTRACTED=2, INSTALLING=3, INSTALLED=4, FAILED=5`.

After download: install (§4.3) under a global lock (`ProfileModList.requestLock`), then
`ConflictManagementProvider.resolveConflicts(fullModList, profile)`, then `syncProfileRootFiles(game, profile)`
(= ModLinker §5.6, errors only logged to console). Failed downloads can be retried (same initial combos).

### 2.7 Exclusions

1. Bundled `modExclusions.json` (`{"exclusions": [...]}`) applied first. Contents (27 entries):
   `ebkr-r2modman, ebkr-r2modman_dsp, ebkr-BT2TS, Harb-AttributeFinder, ethanbrews-RiskOfRainModManager,
   scottbot95-RoR2ModManager, HoodedDeath-RiskOfDeathModManager, Elaviers-GCManager,
   MythicManiac-MythicModManager, Higgs1-Lighthouse, ethanbrews-Forecast_Mod_Manager,
   3c079bcb4f34402f-BepInExPack, Dasvcx-Enforcer, SgtPopNFresh-BepInExPack, TheLamiaLover-MobileTurretFungus,
   Squidy-RogueWisp, TheLamiaLover-ItemStatsMod, Foldex-r2mod_cli, gnonme-CustomItemsSDK,
   gnonme-ModThatIsNotMod_Unity_Tools, L4rs-QuickFSR, MPModTeam-Boneworks_MP, MADH95Mods-JSONRenameUtility,
   GamefaceGamers-Mod_Sync, Pyoid-Hook_Line_and_Sinker, GardenGals-Hatchery, Stoat_Games-TS_Build`.
2. Then online `modExclusions.md` (20 s timeouts, 5 attempts, 1 s interval) **replaces** the set if the
   response is a string: `split('\n')`, `trim()` each, drop empty.

Exclusions are applied only when chunks are stored (excluded packages never enter the DB).

### 2.8 In-memory model (`ThunderstoreMod`, `ThunderstoreVersion`, `ThunderstoreCombo`)

* `ThunderstoreMod`: name, fullName, owner, dateCreated, dateUpdated, deprecated, pinned, rating,
  downloads (sum), packageUrl, categories, nsfw, donationLink (`|| null`), latestVersion (string),
  description/icon (from latest version).
* `ThunderstoreVersion`: name, full_name, dependencies, description, versionNumber, icon, downloads,
  downloadUrl, fileSize, dateCreated.
* `ThunderstoreCombo` = (mod, version); `getDependencyString()` = `${mod.full_name}-${version}`.
* Default list order (`defaultOrderComparer`): pinned first; then non-deprecated before deprecated; then
  `date_updated` descending (string comparison `a >= b ? -1 : 1`). `is_pinned` has no other effect.

### 2.9 Online list filtering and sorting (UI semantics)

Applied in this order (`ModFiltersComposable.runFilter`) on the sorted list:

1. Search (if non-blank): `keys = search.trim().toLowerCase().split(/ |_/g)`; keep a mod if **every** key
   is a substring of `full_name.replaceAll(/ |_/g, '').toLowerCase()` **or** of `description.toLowerCase()`.
2. NSFW: unless `allowNsfw` (default false), drop `has_nsfw_content` mods.
3. Deprecated: unless `showDeprecatedPackages` (default false), drop mods with `deprecated[full_name] === true`.
   The deprecation map is simply `is_deprecated` (dependency-chain propagation exists in code but is
   short-circuited: every non-deprecated package maps to `false`).
4. Categories:
   * exclude list: drop mod if it has **any** excluded category;
   * "compare one": keep mod if it has **any** of the selected;
   * "compare all": keep mod if it has **all** of the selected.
5. If sort = Relevance and query non-empty: stable bump of exact matches in buckets
   NAME (`name` or `full_name` lower == query) → AUTHOR (`owner` lower == query) → SOFT_NAME (same with
   spaces/underscores removed) → SOFT_AUTHOR, then the rest.

Sort options (`SortingStyle`): `Relevance` (keep default order), `Last updated` (date_updated),
`Alphabetical` (`name.localeCompare`), `Download count`, `Rating`: direction `Standard` = descending
(alphabetical: A→Z), `Reverse` flips. Category list = union of all packages' categories, sorted.

Local (installed) list sorting: `SortNaming` (Custom = file order, Mod name = `displayName.localeCompare`,
Author name = `authorName.localeCompare`, Install date = newest first), direction Reverse reverses,
disabled position `None` (hide disabled), `Custom`, `First`, `Last`. Drag & drop reorder is only allowed
when Custom/Standard/Custom and no search/filter are active; it saves the whole list to mods.yml.

### 2.10 Dependency strings and resolution

#### 2.10.1 Lookup

`getCombosByDependencyStrings(game, depStrings, useLatestVersion=false)`:

```ts
const split = depStrings.map(splitToNameAndVersion);           // throws on < 3 hyphen parts
const keys = split.map(d => [community, d[0]]);                // community = internalFolderName
const packages = db.packages.where('[community+full_name]').anyOf(keys);   // exact, case-sensitive
const versionMap = Object.fromEntries(split);                  // fullName -> version (last wins)
packages.map(p => {
   const v = useLatestVersion ? p.versions[0]
                              : p.versions.find(v => v.version_number === versionMap[p.full_name]);
   if (!v) return undefined;  /* ...combo */
}).filter(Boolean).sort((a,b) => (modOrderMap.get(a) || -1) - (modOrderMap.get(b) || -1));
```

* Unknown packages and unknown versions are **silently dropped**.
* Version match is exact string equality with `version_number` (no ranges, no semver).
* **as implemented (likely bug):** `modOrderMap.get(...) || -1` maps index 0 to -1, the same as
  "unknown"; the intended "preserve input order" is therefore off for the first element.

#### 2.10.2 `getFullDependencyList(combos, game, installedMods, installMode)`

```ts
const results = [...combos];
for (const combo of combos) {
    const isModpack = combo.getMod().getCategories().some(v => v === "Modpacks");
    const strategy = installMode === INSTALL_SPECIFIC && isModpack ? USE_EXACT_VERSION : USE_LATEST_VERSION;
    let dependencies = [];
    await buildDependencySet(combo.getVersion(), game, dependencies, strategy);
    if (installMode === INSTALL_SPECIFIC && !isModpack) {
        // do NOT touch already installed mods (any version)
        dependencies = dependencies.filter(d => !installedMods.some(i => i.getName() === d.getMod().getFullName()));
    }
    results.push(...dependencies.filter(d => !results.some(r => r.getMod().getFullName() === d.getMod().getFullName())));
}
sortDependencyOrder(results);
return results;
```

`InstallMode` (DependencyUtils): `INSTALL_SPECIFIC = 0`, `UPDATE_ALL = 1`.

`buildDependencySet(version, …, builder, strategy)`: look up `version.dependencies` (latest versions if
strategy = latest, exact otherwise), drop those already in `builder` by full name, append the rest,
recurse into each newly found one. First occurrence of a package wins.

| Use case | combos | mode | Result |
|---|---|---|---|
| Install one mod / one version | that combo | INSTALL_SPECIFIC | the combo + **latest** versions of transitive deps, minus deps already installed (by name, any version) |
| Install a modpack (category `Modpacks`) | that combo | INSTALL_SPECIFIC | the combo + **exact** versions from the dependency strings, transitively (recursion also uses exact); installed deps are **not** filtered → they are replaced by the pack's versions |
| Update all | latest combos of all outdated mods | UPDATE_ALL | the given combos + latest versions of their deps; installed deps not filtered (but anything already in `results` wins) |
| Update one mod | UI opens the version picker → INSTALL_SPECIFIC of the chosen version | | |

There is **no explicit version pinning feature**. The only "pinning-like" behaviour is: modpacks install
exact dependency versions, and INSTALL_SPECIFIC never upgrades an already-installed dependency.

`sortDependencyOrder(results)`:
`results.sort((a,b) => a.version.dependencies.find(d => d.startsWith(b.fullName + "-")) ? 1 : -1)`.
**as implemented (likely bug):** non-transitive comparator; the resulting order depends on V8's TimSort
and is not a guaranteed topological order. Install order hardly matters functionally (each package is
copied independently; conflicts are resolved afterwards), so a Rust port should use a real topological
sort (deps first) and accept the difference.

#### 2.10.3 Installed / outdated detection

* "Installed" = some entry in mods.yml with `name === full_name` (version-agnostic). Installing a combo
  whose exact dependency string is already in mods.yml is skipped.
* `isLatest(mod)` = installed `VersionNumber` ≥ `VersionNumber(tsMod.latestVersion)`; mods not found online
  count as latest. "Mods with updates" = installed mods found online and not latest. "Update all" uses
  `getCombosByDependencyStrings(outdated.map(m => m.latestDependencyString), useLatest=true)`.

#### 2.10.4 Missing / disabled dependency warnings (installed list)

For each installed mod and each dependency string `d`: name = `d.substring(0, d.lastIndexOf('-'))`;
if no installed mod has that name → "missing" (full string shown, with a button opening the version picker
for that package); if installed but disabled → "disabled dependency". Versions are ignored.

#### 2.10.5 Dependants (uninstall/disable prompts)

`Dependants.getDependantList(mod, list)`: recursively all installed mods having a dependency string that
`startsWith(mod.name + "-")`. `getDependencyList(mod, list)`: recursively all installed mods `m` such that
some of `mod.dependencies` `startsWith(m.name + "-")`. **as implemented (likely bug):** prefix matching, so
`Owner-Mod` also matches dependency strings of `Owner-Mod-Extra-1.0.0`.

* Uninstall: if dependants exist → modal offering "uninstall with dependants" or "only this one".
* Disable: if any dependant is enabled → modal offering "disable with dependants" or "only this one".
* Enable: enables `[...getDependencyList(mod), mod]` automatically (no prompt).

#### 2.10.6 Version select (single mod install/update)

List all `version_number`s from DB for the package; default selection = latest. If the game's
`MOD_LOADER_VARIANTS` entry has a `recommendedVersion` for that package (only override: BONEWORKS,
`LavaGang-MelonLoader` → `0.5.4`), it is preselected when available.

### 2.11 Protocol links (`ror2mm://`)

Registered via `app.setAsDefaultProtocolClient('ror2mm', process.execPath)`; any argv containing
`ror2mm://` (case-insensitive) is forwarded to the renderer (single-instance lock; second instance
forwards). Parsing:

```ts
const reduced = protocol
    .replace(new RegExp('ror2mm://v1/install/([a-zA-Z0-9]+\.)?thunderstore\.io/'), '')
    .replace(new RegExp('\/$'), '');
const dependencyString = reduced.split('/').join('-');   // "<Owner>/<Name>/<Version>" -> "Owner-Name-Version"
```

e.g. `ror2mm://v1/install/thunderstore.io/bbepis/BepInExPack/5.4.2117/`. (In the JS string literal `\.`
is just `.`, so the dots in the regex are actually "any char".) Lookup with exact version; not found →
error "Mod does not exist". Only accepted when a game+profile is selected (routes `manager`,
`manager.installed`, `manager.online`, `manager.settings`, `config-editor`, `help`, `downloads`).
Installs with `INSTALL_SPECIFIC` into the active profile.

---------------------------------------------------------------------------------------------------

## 3. Profile export / import

### 3.1 `.r2z` file format

A plain zip (written by adm-zip, deflate). Entries:

| Entry | Source | Condition |
|---|---|---|
| `export.r2x` | js-yaml `dump(new ExportFormat(profileName, mods))` as UTF-8 | always |
| `config/<…>` | the **entire** `PROFILE/BepInEx/config` folder (all files, any extension, recursively) via adm-zip `addLocalFolder(dir, "config")` (forward slashes) | if `PROFILE/BepInEx/config` exists |
| `<relative path>` | other profile files with a supported config extension (rules below) | |

`export.r2x` YAML (js-yaml dump, field order = class declaration order; `ExportMod` fields
`name, version{major,minor,patch}, enabled`):

```yaml
profileName: MyProfile
mods:
  - name: bbepis-BepInExPack
    version:
      major: 5
      minor: 4
      patch: 2117
    enabled: true
  - name: Owner-SomeMod
    version:
      major: 1
      minor: 0
      patch: 0
    enabled: false
```

`mods` follows mods.yml order and includes every installed mod (also local imports and mod loaders).

#### 3.1.1 Which other files are included (`createExport`)

```ts
const tree = await FileTree.buildFromLocation(profile.getProfilePath());   // recursive, lstat-based
tree.removeDirectories("dotnet");            // top-level dir names, case-insensitive
tree.removeDirectories("_state");
tree.navigateAndPerform(bepInExDir => {      // "BepInEx" (case-insensitive navigation)
    bepInExDir.removeDirectories("config");  // already added as config/ above
    bepInExDir.navigateAndPerform(pluginDir => {
        // remove BepInEx/plugins/<X>/manifest.json (direct child only, full-path compare, case-insensitive)
        pluginDir.getDirectories().forEach(value => value.removeFiles(profile.joinToProfilePath("BepInEx", "plugins", value.getDirectoryName(), "manifest.json")));
    }, "plugins");
}, "BepInEx");
tree.removeDirectories("MelonLoader");       // whole top-level MelonLoader/ dir excluded
tree.navigateAndPerform(gdWeaveDir => {
    gdWeaveDir.removeDirectories("core");
    gdWeaveDir.removeDirectories("mods");
    gdWeaveDir.removeFiles("GDWeave.log");   // compares with FULL paths -> never matches (harmless, .log not exported anyway)
}, "GDWeave");
for (const file of tree.getRecursiveFiles()) {
    const fileLower = file.toLowerCase();
    if (SUPPORTED_CONFIG_FILE_EXTENSIONS.some(ext => fileLower.endsWith(ext)) && !fileLower.endsWith('mods.yml')) {
        const content = await FsProvider.instance.readFile(file);           // returned as a UTF-8 decoded string over IPC
        await builder.addBuffer(path.relative(profile.getProfilePath(), file), Buffer.from(content, 'utf8'));
    }
}
```

* `SUPPORTED_CONFIG_FILE_EXTENSIONS = [".cfg", ".txt", ".json", ".yml", ".yaml", ".ini"]`.
* Profile-root files are included too (e.g. `doorstop_config.ini`, `changelog.txt`, BepInExPack's
  `.json` files), as are `.json`/`.txt` files inside plugin folders (except the top-level manifest.json of
  each `BepInEx/plugins/<X>/`), shimloader/ReturnOfModding/mods folders, etc.
* **as implemented:** entry names come from `path.relative`, so exports created on Windows contain
  **backslash** separators (e.g. `BepInEx\plugins\Foo\settings.json`), while `config/…` entries use
  forward slashes. A reader must accept both `/` and `\` as separators.
* **as implemented:** non-`config/` files are read as UTF-8 text and re-encoded, so non-UTF-8 bytes are
  replaced by U+FFFD. `config/` files are byte-exact.
* Files are matched by suffix, so e.g. `foo.json.old` (disabled) is *not* included but `x.cfg` in a
  disabled folder name is.

#### 3.1.2 Export as file

```ts
const exportDirectory = path.join(MOD_ROOT, 'exports');     // ensured; default folder of the picker
const dir = selectFolder(...);                               // user picks any folder
const exportPath = path.join(dir[0], `${profile.getProfileName()}_${new Date().getTime()}.r2z`);
await builder.createZip(exportPath);
LinkProvider.instance.selectFile(exportPath);                // reveals in file explorer
```

Requires at least one mod in the profile ("Profile is empty" error otherwise). This is the only "export
mod list as a file" feature; there is no plain-text mod list export besides the dependency-strings modal
(§8.4).

#### 3.1.3 Export as code (upload)

```ts
const exportPath = path.join(MOD_ROOT, 'exports', `${profile.getProfileName()}.r2z`);
await exportBuilder.createZip(exportPath);
if ((await fs.lstat(exportPath)).size > 20000000) -> error "The profile is too large to be exported as a code"
const profileBuffer = '#r2modman\n' + (await fs.base64FromZip(exportPath));   // standard base64 with padding, no line breaks
const storageResponse = await Axios.post(
    "https://thunderstore.io/api/experimental/legacyprofile/create/",
    profileBuffer,
    { headers: { 'Content-Type': 'application/octet-stream' } });
code = storageResponse.data.key;     // copied to clipboard and shown in a modal
```

* Limit `MAX_EXPORT_AS_CODE_SIZE = 20000000` bytes (zip size, before base64).
* Error mapping (`formatApiError`): HTTP 429 → "Too many attempts in a short period of time" (message =
  `response.data.detail` if present); 404 → `"404: Server responded with \"404: Not Found\"."`; other →
  `Failed with code: <status>.\n<message>`.

### 3.2 Import

#### 3.2.1 From code

1. Code must match `^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$` (case-insensitive) -
   UI only enables the button; the value is `.trim()`ed before use.
2. `GET https://thunderstore.io/api/experimental/legacyprofile/get/<code>/` + `?cdn=<host>`; retry 5
   attempts, 1 s interval, stop retrying after a 404.
3. Response body (text) must `startsWith("#r2modman")` else "Invalid profile data".
4. `b64 = body.substring("#r2modman".length).trim()`; `Buffer.from(b64, "base64")` (lenient decoder);
   written to **`ROOT/_import_cache/import.r2z`** (fixed name, overwritten each time).
5. Continue as file import with that path.

"Network Error" → R2Error "Failed to download the profile" with CDN-toggle hint.

#### 3.2.2 From file

* File picker filter: extension `r2z`.
* `readProfileFile(file)`: if name ends with `.r2x` → read as text; if ends with `.r2z` → read zip entry
  `export.r2x` (adm-zip `readFile`, exact entry name); empty/missing → error.
* `parseYamlToExportFormat(text)` uses the **`yaml` v1** parser:
  * falsy result → "Failed to parse yaml contents.";
  * `profileName` must be a string;
  * `mods` must be an array;
  * each mod → `new ExportMod(mod.name, new VersionNumber(`${mod.version.major}.${mod.version.minor}.${mod.version.patch}`), enabled)`
    where `enabled = mod.enabled === undefined || mod.enabled` (missing ⇒ enabled: **opposite of mods.yml**).
* `exportModsToCombos(mods)`: dependency strings `name-version` → DB lookup with exact versions;
  `known` combos, `unknown` = strings not found (sorted). If unknown non-empty: wait for active downloads,
  run `syncPackageList` once, wait for it, re-evaluate (the UI recomputes on mod list change). User reviews
  known/unknown; unknown mods are simply skipped (partial import).

#### 3.2.3 Target selection

* "Create new" → target name = `profileName` from the file (editable), sanitised (§1.3); profile created
  via `addProfile` (which selects it and creates the directory).
* "Update existing" → target = currently active profile.

#### 3.2.4 Populate (`populateImportedProfile`)

```ts
progress: download all known combos to cache (no dependency expansion! only the listed mods+versions)
const profile = new ImmutableProfile(isUpdate ? '_profile_update' : profileName);
if (isUpdate) await FileUtils.recursiveRemoveDirectoryIfExists(profile.getProfilePath());
try {
    const disabledMods = exportModList.filter(m => !m.isEnabled()).map(m => m.getName());
    await installModsToProfile(comboList, profile, disabledMods, progressCallback);   // §4.3
    await extractConfigsToImportedProfile(zipPath, profile.getProfileName(), progressCallback);
} catch (e) { await FileUtils.recursiveRemoveDirectoryIfExists(profile.getProfilePath()); throw e; }
if (isUpdate) {
    const targetProfile = new ImmutableProfile(profileName);
    await FileUtils.recursiveRemoveDirectoryIfExists(targetProfile.getProfilePath());
    await FsProvider.instance.rename(profile.getProfilePath(), targetProfile.getProfilePath());
}
```

Then the target profile is selected. Note: no `resolveConflicts` and no ModLinker run here.

`extractConfigsToImportedProfile(zip, profileName)`:

```ts
const excludedFiles = ["export.r2x", "mods.yml"];                  // exact match on entryName.toLowerCase()
const blockedExtensions = ['.dll', '.exe', '.scr', '.com', '.pif', '.bat', '.cmd', '.ps1', '.vbs', '.vbe',
    '.js', '.jse', '.wsf', '.wsh', '.hta', '.msi', '.msix', '.sys', '.drv', '.cpl', '.ocx', '.lnk', '.reg', '.inf'];
for (const entry of zipEntries) {                                 // includes directory entries
    if (!excludedFiles.includes(entry.entryName.toLowerCase())) {
        let outputPath = path.join(Profile.getRootDir(), profileName);
        if (entry.entryName.startsWith('config/') || entry.entryName.startsWith("config\\")) {
            outputPath = path.join(outputPath, 'BepInEx');            // config/x.cfg -> PROFILE/BepInEx/config/x.cfg
        }
        if (blockedExtensions.some(ext => entry.entryName.toLowerCase().endsWith(ext))) continue;  // skipped
        await ZipProvider.instance.extractEntryTo(file, entry.entryName, outputPath);  // keeps entry path, overwrite
    }
}
```

* `extractEntryTo` has a zip-slip guard: `posix.normalize(join(out, entry)).startsWith(out)` else throws
  ("Entry … would extract outside of expected folder").
* Every other entry (any extension not blocked) is extracted relative to the profile root: imports are
  not limited to the six config extensions.
* Configs are extracted *after* mods are installed, so they overwrite package defaults.

#### 3.2.5 Legacy formats

* `.r2x` files (bare YAML, same schema as `export.r2x`) are still accepted by `readProfileFile`, but the
  file picker only offers `*.r2z`.
* `model/legacy/LegacyModList.ts` (pre-v3 mod list `{FullName, Version:{Major,Minor,Patch}}`) and
  `ExportMod.fromFullString` (regex `(.+)-\d+\.\d+\.\d+$`) exist but are **unused** in this version.

---------------------------------------------------------------------------------------------------

## 4. Mod installation

### 4.1 Building blocks

* `packagePath` for a mod = `CACHE/<mod.name>/<x.y.z>` (`getInstallArgs`). Every installer copies **from
  the cache**; nothing is extracted directly into the profile.
* `FileTree.buildFromLocation(dir)`: recursive listing using `readdir` order + `lstat` (symlinks are files).
  Stores **absolute** file paths. Navigation and remove helpers compare names case-insensitively.
* `copyFolder(from, to)` (Electron main): recursive merge copy; creates dirs; overwrites files.
* `FileUtils.copyFileOrFolder(src, dst)`: `stat(src).isFile()` ? `copyFile` : `copyFolder`.
* `basePackageFiles = ["manifest.json", "readme.md", "icon.png"]`.
* Disable by renaming (`disableModByRenamingFiles(dir)`): every recursive file whose lower-cased path does
  not end with `.old` → rename to `<file>.old`. Enable: every file ending in `.old` (case-insensitive) →
  strip the last 4 chars. **as implemented:** files that genuinely ship with a `.old` suffix get renamed on
  enable.

### 4.2 Installer selection

```ts
// GenericProfileInstaller (re-created on every ProfileInstallerProvider.instance access)
modLoaderInstaller = PackageLoaderInstallers[activeGame.packageLoader];
pluginInstaller    = PluginInstallers[activeGame.packageLoader];
isModLoader(mod) = (MOD_LOADER_VARIANTS[activeGame.internalFolderName] ?? [])
                       .some(l => l.packageName.toLowerCase() === mod.getName().toLowerCase());
installer = isModLoader(mod) ? modLoaderInstaller : pluginInstaller;
```

`MOD_LOADER_VARIANTS[internalFolderName]` = **the entire ecosystem `modloaderPackages` list** for every
game (only exception: `BONEWORKS` → `[LavaGang-MelonLoader, rootFolder "", melonloader, recommended 0.5.4]`).
**as implemented:** loader detection is global, so e.g. `BepInEx-BepInExPack` in a MelonLoader game is
treated as a mod loader and installed with the MelonLoader loader installer. `MODLOADER_PACKAGES`
contains duplicates (e.g. `LavaGang-MelonLoader` for both `melonloader` and `recursive-melonloader`);
lookups use `find` = first match in ecosystem order.

Mod loaders cannot be enabled/disabled (silently ignored). Disabled UI toggle is hidden for them.

| `packageLoader` | Mod-loader installer | Plugin installer |
|---|---|---|
| `bepinex` | BepInExInstaller | InstallRulePluginInstaller |
| `bepisloader` | BepisLoaderInstaller | InstallRulePluginInstaller |
| `gdpatch` | GDPatchInstaller | GDPatchPluginInstaller |
| `gdweave` | GDWeaveInstaller | GDWeavePluginInstaller |
| `godotml` | GodotMLInstaller | InstallRulePluginInstaller |
| `lovely` | LovelyInstaller | LovelyPluginInstaller |
| `melonloader` | MelonLoaderInstaller | InstallRulePluginInstaller |
| `mio` | MioInstaller | MioPluginInstaller |
| `none` | NoOpInstaller | DirectCopyInstaller |
| `northstar` | NorthstarInstaller | InstallRulePluginInstaller |
| `recursive-melonloader` | RecursiveMelonLoaderInstaller | RecursiveMelonLoaderPluginInstaller |
| `return-of-modding` | ReturnOfModdingInstaller | ReturnOfModdingPluginInstaller |
| `rivet` | RivetInstaller | RivetPluginInstaller |
| `shimloader` | ShimloaderInstaller | InstallRulePluginInstaller |
| `umm` | UMMInstaller | InstallRulePluginInstaller |

### 4.3 Install pipeline (`installModsToProfile(comboList, profile, disabledModsOverride?)`)

```ts
const profileMods = getModList(profile);                     // throw on error
const installedVersions = profileMods.map(m => m.getDependencyString());
const disabledMods = disabledModsOverride || profileMods.filter(m => !m.isEnabled()).map(m => m.getName());
for (const comboMod of comboList) {
    const manifestMod = new ManifestV2().fromThunderstoreCombo(comboMod);
    if (await wasDownloadedFromOnline(comboMod)) manifestMod.setOnlineSource(true);   // CACHE/_state/online/<dep>
    if (installedVersions.includes(manifestMod.getDependencyString())) continue;     // exact version present
    const positionInProfile = profileMods.findIndex(m => m.getName() === manifestMod.getName());
    throwForR2Error(await ProfileInstaller.uninstallMod(manifestMod, profile));   // remove ANY installed version
    if (positionInProfile >= 0) profileMods.splice(positionInProfile, 1);
    throwForR2Error(await ProfileInstaller.installMod(manifestMod, profile));
    if (positionInProfile >= 0) profileMods.splice(positionInProfile, 0, manifestMod); else profileMods.push(manifestMod);
    if (disabledMods.includes(manifestMod.getName())) {
        throwForR2Error(await ProfileInstaller.disableMod(manifestMod, profile));
        manifestMod.disable();
    }
    manifestMod.setInstalledAtTime(Number(new Date()));
}
// errors are caught -> preDiskSaveError "Failed to install mod [<name>] to profile"
await ProfileModList.saveModList(profile, profileMods);       // ALWAYS saved, even after an error
```

`ManifestV2.fromThunderstoreCombo(combo)`:

```ts
manifestVersion = 1; authorName = mod.owner; displayName = mod.name; name = mod.full_name;
description = version.description; networkMode = 'both'; packageType = 'other'; installMode = 'managed';
dependencies = version.dependencies; versionNumber = version.version_number; websiteUrl = mod.package_url;
gameVersion = '0'; icon = path.join(MOD_ROOT, 'cache', name, version, 'icon.png');
// loaders/incompatibilities/optionalDependencies stay [] ; enabled = true ; onlineSource/trustedPackage false
```

Notes:

* Because `disableMod` is called while `manifestMod.isEnabled()` is still true, subdir disabling renames
  files to `.old` (see 4.6).
* An update = uninstall old version + install new version, keeping list position and disabled state.
* After the loop (download flow only): `resolveConflicts(fullList)` (4.7), then ModLinker sync (5.6).

### 4.4 InstallRulePluginInstaller (rule-driven plugin installs)

Rules come from the active game's ecosystem entry: `{ rules: installRules, relativeFileExclusions }`
(looked up by `settingsIdentifier`).

`InstallRule` = `{ route, trackingMethod, subRoutes: InstallRule[], defaultFileExtensions: string[], isDefaultLocation }`.

#### 4.4.1 Flattening (`getAllManagedPaths`)

Pre-order DFS. Top-level `route` used verbatim (contains `/` as written in the ecosystem, e.g.
`BepInEx/plugins`). Sub-route full route = `path.join(parentRoute, sub.route)` → **OS separators on
Windows** (`MelonLoader\Managed`). Each entry: `{route, trackingMethod, extensions: defaultFileExtensions, isDefaultLocation: isDefaultLocation || false, ref}`.

#### 4.4.2 Classification (`buildInstallForRuleSubtype(tree)`), recursive

Starting at the package root (`FileTree` of `CACHE/<name>/<ver>`):

**Files** directly in the current node, each:

```ts
matchingRule = flatRules
   .filter(r => r.extensions.find(ext => file.toLowerCase().endsWith(ext.toLowerCase())))
   .reduce((prev, cur) => {
       const extA = prev.extensions.find(ext => file.toLowerCase().endsWith(ext.toLowerCase()));
       const extB = cur.extensions.find(ext => file.toLowerCase().endsWith(ext.toLowerCase()));
       return extA.length > extB.length ? prev : cur;          // longest matching extension; ties -> later rule
   });
// reduce() on an empty array throws -> caught -> matchingRule = flatRules.find(r => r.isDefaultLocation)
// still undefined (no default rule) -> file is skipped
```

**Directories** directly in the current node, each:

* candidates = flat rules whose `basename(route).toLowerCase() === dirName.toLowerCase()`;
* one candidate → it; several → "best fit": split the directory's absolute path by `path.sep` and the
  rule route by `'/'`, both reversed, count positions `i` where parts are equal (stop at the shorter); max
  count wins, ties → first. (**as implemented:** nested routes contain OS separators so on Windows they
  never split into parts; only top-level routes can score beyond 1);
* no candidate → **recurse** into that directory (its files/dirs are classified with the same rules);
* candidate found → the **whole directory** is assigned to that rule (stored as a directory source).

Consequences (default BepInEx rule set: `BepInEx/plugins` [.dll, default], `BepInEx/core`, `BepInEx/patchers`,
`BepInEx/monomod` [.mm.dll], `BepInEx/config` [none]):

* Root `Foo.dll` → plugins. Root `Foo.mm.dll` → monomod (longer extension wins).
* Root `manifest.json`, `icon.png`, `README.md`, `CHANGELOG.md` → match no extension → **default rule**
  (plugins) → land in `BepInEx/plugins/<Owner-Name>/`. (This is why the export strips
  `BepInEx/plugins/<X>/manifest.json` and why icons are looked up there.)
* Folder `plugins/` (anywhere) → plugins rule, its contents copied into `BepInEx/plugins/<Owner-Name>/`.
* Folder `BepInEx/` → no rule named `BepInEx` → recurse → `BepInEx/plugins/` etc. matched.
* Folder `config/` → `BepInEx/config` (tracking `none`).
* Other folders (e.g. `assets/`) → recursed; their files go by extension/default (flattened, see below).

#### 4.4.3 Placement per tracking method

Let `ruleDir = PROFILE/<managedRule.route>`, `name = mod.getName()` (`Owner-Name`).

| `trackingMethod` | Destination | Algorithm |
|---|---|---|
| `subdir` | `ruleDir/<name>/` | file source → `ruleDir/<name>/<basename>`; directory source → each **child** (file → copyFile, dir → copyFolder) into `ruleDir/<name>/<child>` (one level flattened) |
| `none` (untracked) | `ruleDir/` | same as subdir but without the `<name>` folder; never removed on uninstall |
| `subdir-no-flatten` | `ruleDir/<name>/` | file source → `ruleDir/<name>/<path relative to package root>` (keeps nesting); directory source → children into `ruleDir/<name>/<child>` |
| `package-zip` | `ruleDir/<name>.ts.zip` | zip of the **entire** cache version directory (root-relative entries) |
| `state` | `PROFILE/<route>/…` | see below; recorded in `_state/<name>-state.yml` |

`state` algorithm:

```ts
for (const source of installSources) {
  if (!(relativeFileExclusions || []).find(v => v.toLowerCase() === path.basename(source.toLowerCase()))) {
    if (isFile(source)) relocations.set(source, path.join(rule.route, path.basename(source)));
    else for (const subFile of FileTree(source).getRecursiveFiles()) {
        // as implemented (likely bug): exclusion lower-cased, relative path NOT lower-cased, OS separators
        if (!(relativeFileExclusions || []).find(v => v.toLowerCase() === path.relative(source, subFile)))
            relocations.set(subFile, path.join(rule.route, path.relative(source, subFile)));
    }
  }
}
for (const [src, rel] of relocations) { ensureDir(PROFILE/dirname(rel)); copyFile(src, PROFILE/rel); }
await addToStateFile(mod, relocations, profile);   // merges into _state/<name>-state.yml, then overrideInstalledState
```

`relativeFileExclusions` is consulted **only** by the `state` method (e.g. MelonLoader games exclude
`manifest.json, icon.png, README.md, LICENCE`). For the other methods those files are copied.

Example (MelonLoader game BackpackHero rules: `Mods` [state, .dll], `UserData/ModManager`
[subdir-no-flatten, default], `UserLibs` [state, .lib.dll], `MelonLoader` [state] → `Managed` [state, .managed.dll],
`Libs` [state]): root `Foo.dll` → `Mods/Foo.dll` (state); root `manifest.json` → default rule →
`UserData/ModManager/<name>/manifest.json`; folder `Mods/` → `Mods` rule → each file under it relocated
`Mods/<relative>` except exclusions.

#### 4.4.4 Uninstall (`InstallRulePluginInstaller.uninstall`)

1. `uninstallState`: if `_state/<name>-state.yml` exists: for each `[_, rel]`: if `PROFILE/rel` exists →
   unlink, and if its parent dir is now empty → rmdir (one level only). Then delete the state file.
   (`installation_state.yml` is not touched here; it is rewritten by the following `resolveConflicts`.)
2. `uninstallSubDir`: for each of `PROFILE/BepInEx`, `PROFILE/shimloader`, `PROFILE/UMM` (if exists): for
   each subdirectory `X`, for each entry `Y` in `X`: if `Y === name` (case-sensitive) and is a directory →
   empty + rmdir.
   **as implemented (likely bug):** only these three roots and exactly two levels are searched. Subdir
   installs elsewhere are never removed by uninstall, e.g. `Renderer/BepInEx/plugins/<name>`
   (Resonite/bepisloader), `UserData/ModManager/<name>` (MelonLoader), any 3+-level route. Conversely a
   same-named folder in e.g. `BepInEx/config/<name>` **is** deleted.
3. `uninstallPackageZip`: for each `package-zip` rule: delete `PROFILE/<route>/<name>.ts.zip` if exists.

Errors → "Failed to remove files" / "Is the game still running? If so, close it and try again."

#### 4.4.5 Enable / disable

```ts
enable/disable(args) {
  applyModeSubDirs(mod, profile, mode, rule);   // subdir + subdir-no-flatten routes
  applyModeState(mod, profile, mode);           // state-tracked files
}
```

* `applyModeSubDirs`: for each managed route with tracking `subdir`/`subdir-no-flatten`, if
  `PROFILE/<route>` exists and has an entry exactly equal to `name`: for every recursive file in it:
  * DISABLE and `mod.isEnabled()` (state before the toggle) and not `.old` → rename `x` → `x.old`;
  * ENABLE and `!mod.isEnabled()` and ends with `.old` → strip `.old`.
* `applyModeState`: read `_state/<name>-state.yml`; for each `[src, rel]` where
  `isFileActive(mod, rel)` (installation_state says this mod currently owns `rel`): delete `PROFILE/rel`
  if it exists; on ENABLE copy `src` (cache) → `PROFILE/rel`. So disabling a state mod **deletes** its
  files, enabling **re-copies from the cache** (requires the cache to still exist).
* `none` and `package-zip` methods are not affected by enable/disable (`.ts.zip` stays active).
* After toggling, mods.yml is updated (`enabled`) and `resolveConflicts` runs.

ModMode enum: `DISABLED = 0, ENABLED = 1`.

### 4.5 Mod-loader installers (exact behaviour)

All copy from `packagePath = CACHE/<name>/<ver>`. "Loader root-file uninstall" (`uninstallModLoader`):
if the mod is a loader for this game, delete **every regular file directly in the profile root** except
`mods.yml` (directories untouched).

| Installer | Install | Uninstall |
|---|---|---|
| **BepInExInstaller** | `mapping = MODLOADER_PACKAGES.find(name, case-insens.)` (any loader); `root = packagePath/<rootFolder>` if rootFolder non-blank else packagePath (e.g. `BepInExPack/`); copy every item of `root` whose lower-cased name ∉ basePackageFiles to `PROFILE/<item>` (file copy / folder merge) | loader root-file uninstall |
| **BepisLoaderInstaller** | = BepInExInstaller | **no-op** (two Resonite loaders cannot be told apart) |
| **MelonLoaderInstaller** | copy all items of packagePath except basePackageFiles into the profile root (no rootFolder) | loader root-file uninstall |
| **NorthstarInstaller** | like BepInEx but mapping must have loader `northstar` (rootFolder `Northstar`) | loader root-file uninstall |
| **GodotMLInstaller** | for `x` in `['mod_loader', 'JSON_Schema_Validator']`: if `packagePath/addons/x` exists → `PROFILE/addons/x` | loader root-file uninstall (addons/ kept) |
| **ShimloaderInstaller** | copy `dwmapi.dll`→`dwmapi.dll`; `UE4SS/<ue4ss.dll (case-insens. lookup)>`→`ue4ss.dll`; `UE4SS/<UE4SS-settings.ini (case-insens.)>`→`UE4SS-settings.ini`; every file under `UE4SS/Mods/` → `shimloader/mod/<relative>`; mkdir `shimloader/cfg` | loader root-file uninstall |
| **LovelyInstaller** | copy `version.dll` and/or `winmm.dll` (if present) to root; every file under `packagePath/lovely/` → `PROFILE/mods/lovely/<relative>`; all recorded in the state file | `uninstallState` + delete root `version.dll`, `winmm.dll` |
| **ReturnOfModdingInstaller** | mapping must have loader `return-of-modding` (else throw); root = `packagePath/<rootFolder>` (`ReturnOfModdingPack`); copy all items whose name ∉ basePackageFiles (**case-sensitive** compare here) to profile root | delete all regular files in profile root except `mods.yml` (does not check loader) |
| **GDWeaveInstaller** | mapping must have loader `gdweave` (else throw); copy `<root>/winmm.dll` and `<root>/GDWeave` (folder) to profile | delete `winmm.dll` and `GDWeave/core` (keeps `GDWeave/mods`, configs, log) |
| **GDPatchInstaller** | copy `winmm.dll`, `libgdpatch_loader.so`, `libgdpatch_loader.dylib` (all must exist) to root | delete those three |
| **MioInstaller** | mapping by name (any loader); root = `packagePath/<rootFolder>` (`MioModLoader`); copy `winhttp.dll` → root, folder `mio-mod-loader` → `PROFILE/mio-mod-loader` | delete `winhttp.dll`, rm -r `mio-mod-loader` |
| **RecursiveMelonLoaderInstaller** | requires mod version ≥ 0.7.0 (error "MelonLoader v0.7.0 or above is required"); copy `MelonLoader` (dir), `version.dll`, `winhttp.dll` if present | remove those three (dir recursively) |
| **RivetInstaller** | copy `RivetPack/version.dll`, `RivetPack/Rivet.ini`, `RivetPack/Rivet` (all required) to root | delete `version.dll`, `Rivet.ini`; inside `Rivet/` delete everything except `Mods` (case-insens.) |
| **UMMInstaller** | for `x` in `['UMM/Core','doorstop_config.ini','winhttp.dll','.doorstop_version','doorstop_libs','run_umm.sh']`: if exists → mkdirs parent, copy to `PROFILE/x` | remove the same list |
| **NoOpInstaller** | nothing | nothing |

### 4.6 Plugin installers other than InstallRule

| Installer | Install target | Uninstall | Disable / Enable |
|---|---|---|---|
| **DirectCopyInstaller** (loader `none`) | every top-level item → `PROFILE/mods/<name>/<item>` | rm -r `mods/<name>` (**not awaited**) | `.old` rename in `mods/<name>` |
| **LovelyPluginInstaller** | every recursive file → `PROFILE/mods/<name>/<relative>`; state-tracked | `uninstallState` | `applyModeState` (delete / re-copy) |
| **ReturnOfModdingPluginInstaller** | InstallRulePluginInstaller with fixed rules: `ReturnOfModding<sep>plugins` (subdir-no-flatten, default), `ReturnOfModding<sep>plugins_data` (subdir-no-flatten), `ReturnOfModding<sep>config` (subdir-no-flatten) | rm -r `ReturnOfModding/plugins/<name>`; in `ReturnOfModding/plugins_data/<name>` delete everything except a directory named `cache` (case-insens.), remove the dir itself if no cache dir; config untouched | via the fixed-rule installer (`.old` rename) |
| **GDWeavePluginInstaller** | first directory below the top level (DFS in readdir order) containing `manifest.json` → copyFolder to `PROFILE/GDWeave/mods/<name>` (top-level manifest.json is Thunderstore's and ignored) | rm -r | `.old` rename |
| **GDPatchPluginInstaller** | first folder (package root first, then DFS) containing `gdpatch_mod.toml` → `PROFILE/GDPatch/mods/<name>` | rm -r | disable: write empty file `GDPatch/mods/<name>/gdpatch_disabled`; enable: delete it |
| **MioPluginInstaller** | first folder (root first, DFS) containing `mod.json` → `PROFILE/mods/<name>` | rm -r | `.old` rename |
| **RecursiveMelonLoaderPluginInstaller** | top-level item named exactly `UserData` → contents into `PROFILE/UserData/<name>/`; every other top-level item (incl. manifest.json, icon.png) → `PROFILE/Mods/<name>/<item>` | rm -r `Mods/<name>` and `UserData/<name>` | `.old` rename in `Mods/<name>` only |
| **RivetPluginInstaller** | every top-level item → `PROFILE/Rivet/Mods/<name>/<item>` | rm -r | `.old` rename |

### 4.7 Conflict management (`ConflictManagementProviderImpl`)

Only files tracked by state files participate (state tracking method, Lovely).

`overrideInstalledState(mod)` (after each `addToStateFile`): load `installation_state.yml` map
(`rel → owner`), set every `rel` of this mod's state file to `mod.name`, write back.

`resolveConflicts(mods, profile)` (after install batches, enable/disable, uninstall, drag & drop reorder):

```ts
overallState = new Map();                      // key -> modName
for (const mod of mods) {                      // mods.yml order; LATER mods win
  const state = read `_state/${mod.name}-state.yml` (skip if missing);
  for (const [src, rel] of state.files)
     overallState.set(mod.isEnabled() ? rel : rel + ".manager.disabled", mod.name);
}
stateMap = read installation_state.yml currentState;
for (const file of overallState.keys()) {
  copyAcross = !stateMap.has(file) || stateMap.get(file) !== overallState.get(file) || !exists(PROFILE/file);
  if (copyAcross) {
    const owner = modStates.get(overallState.get(file));
    for (const [src, rel] of owner.files) if (rel === file) {       // never matches ".manager.disabled" keys
        ensureDir(dirname(PROFILE/file)); if exists(PROFILE/file) unlink; copyFile(src, PROFILE/file); break;
    }
  }
}
write installation_state.yml = { currentState: [...overallState.entries()] };
```

Effect: for overlapping state-tracked files, the enabled mod that is **lowest in mods.yml** owns the file
and its version is (re)copied. `isFileActive(mod, rel)` = installation_state's owner of `rel` equals
`mod.name` (false if absent).

### 4.8 Uninstall (user action)

For each selected mod: `ProfileInstaller.uninstallMod(mod)` (loader or plugin installer as above) →
`ProfileModList.removeMod` (filter by `name`, save) → finally `resolveConflicts(remaining)`. Cache is kept.

### 4.9 Local mod install ("Import local mod")

UI picks any file (no filter).

**If the file name ends with `.zip`** and the zip has exactly one entry named exactly `manifest.json`
(root, case-sensitive):

```ts
const manifestJson = JSON.parse(zip.readFile("manifest.json").toString().trim());
const res = new ManifestV2().makeSafeFromPartial(manifestJson);
// makeSafeFromPartial: if (data.author !== data.AuthorName) { ... V2 path ... } else R2Error
```

* V2 path (manifest has `author` or `AuthorName`, and they differ): `manifestVersion=2`,
  `authorName = AuthorName || author || "Unknown"`, `name = Name || "<author>-<name>"`,
  `websiteUrl = WebsiteURL || website_url || ""`, `displayName = DisplayName || name`,
  `description = Description || description || ""`, `version = Version || version_number`,
  `dependencies = Dependencies || dependencies || []`. Fields prefilled from it.
* **Standard Thunderstore manifest** (`name, version_number, website_url, description, dependencies`, no
  author): `undefined !== undefined` is false → R2Error → "V1" fallback: name/description/version from the
  JSON, **author inferred from the file name** (see below), `dependencies` kept; `manifestVersion` stays 1;
  `networkMode/packageType/installMode/gameVersion` are `''`.

**Otherwise** (not zip, or no manifest): fields inferred from the file name:

```ts
fileName = basename without extension (after replacing "\" by "/")
hyphen = fileName.split("-"); underscore = fileName.split("_");
if (hyphen.length === 3)      author = hyphen[0], name = hyphen[1], version = sanitize(hyphen[2])
else if (hyphen.length === 2) name = hyphen[0], version = sanitize(hyphen[1])
else if (underscore.length === 3) author/name/version from underscore parts
else if (underscore.length === 2) name/version
else name = fileName                         // author default "Unknown", version 0.0.0
sanitize(v): each of the first 3 dot-parts -> first run of digits or "0"
```

User can edit name, author, description, version (must be integers ≥ 0; name/author non-empty). Then:

```ts
manifest.setName(`${author.trim()}-${name.trim()}`); manifest.setDisplayName(name.trim());
manifest.setVersionNumber(`${maj}.${min}.${pat}`); manifest.setDescription(desc.trim()); manifest.setAuthorName(author.trim());
```

* zip → `extractToCacheWithManifestData`: `cacheDir = CACHE/<Author-Name>/<ver>` (emptied if exists,
  else created); extract the whole zip there; write `manifest.json` **only if absent**:
  `JSON.stringify({name: displayName, description, version_number, dependencies, website_url: ''}, null, 4)`;
  write `mm_v2_manifest.json` = `JSON.stringify(manifestV2)` (all ManifestV2 fields incl. `icon`,
  `versionNumber` object; existing file deleted first); `uninstallMod`; `installMod`; `ProfileModList.addMod`
  (sets `installedAtTime = now`, keeps the old index if the name already existed).
* non-zip (e.g. a single `.dll`) → `placeFileInCache`: same cache dir; copy the file as
  `cacheDir/<basename>`; write manifest.json / mm_v2_manifest.json; uninstall/install/addMod.

No `resolveConflicts` and no online-source marker; `onlineSource` stays false (so local mods never show as
"concerning").

### 4.10 Icons

`getModIcon(mod)`: try `PROFILE/BepInEx/plugins/<name>/icon.png`, then `CACHE/<name>/<ver>/icon.png`;
read as base64 → `data:image/png;base64,…`; fallback `/unknown.png`. Cached per profile.
Online list uses the API `icon` URL.

---------------------------------------------------------------------------------------------------

## 5. Game launching

### 5.1 Provider selection (on game selection "proceed")

`ProviderUtils.setupGameProviders(game, platform)`: runner = `RUNNERS[platform][loader][process.platform]`,
resolver = `RESOLVERS[platform][process.platform]`; missing → "No suitable runner/resolver found". The
runner is the same for every loader; only the platform matters.

| Platform (`storePlatform`) | win32 runner | linux runner | darwin runner | win32 resolver | linux / darwin resolver |
|---|---|---|---|---|---|
| `steam` | SteamGameRunner_Windows | SteamGameRunner_Linux | SteamGameRunner_Darwin | Steam (win32) | Steam (linux) / Darwin |
| `steam-direct` | DirectGameRunner | Direct | Direct | Steam (win32) | Steam (linux) / Darwin |
| `epic-games-store` | EgsGameRunner | Egs | Egs | EGSDirectoryResolver | DRMFree |
| `oculus-store` | Direct | Direct | Direct | DRMFree | DRMFree |
| `origin` (EA app) | Direct | Direct | Direct | DRMFree | DRMFree |
| `xbox-game-pass` | XboxGamePassGameRunner |: (unsupported) |: | XboxGamePassDirectoryResolver |: |
| `other` | Direct | Direct | Direct | DRMFree | DRMFree |

`Game.isInstalledViaSteam` = platform ∈ {`steam`, `steam-direct`}. Display names (StorePlatform):
steam/steam-direct "Steam", epic "Epic Games Store", oculus "Oculus Store", origin "EA App",
xbox "Xbox Game Pass", other "Other".

On selection: `setLastSelectedGame(internalFolderName)`, `setLastSelectedPlatform(platform value)`,
`GameManager.activate` (sets MOD_ROOT), store active game, go to splash. If `global.defaultGame` +
`global.defaultStore` are set and valid, the selection screen auto-proceeds.

### 5.2 Launch flow (button "Start modded" / "Start vanilla")

```ts
await setGameDirIfUnset(game);      // if gameSpecific.gameDirectory === null: resolver.getDirectory(game) -> save; error -> throw
await throwIfNoGameDir(game);       // resolver.getDirectory OK AND fs.exists(gameSpecific.gameDirectory) else
                                    //   R2Error("Failed to start <game>", "The <game> folder does not exist", "Set the <game> folder in the Settings screen")
if (mode === MODDED) await linkProfileFiles(game, profile);   // ModLinker.link -> settings.setLinkedFiles(result)
store.commit("openGameRunningModal");
await launch(game, profile, mode);  // runner.startModded / startVanilla; R2Error -> thrown
// on error: close modal + show error. On success the modal stays until the user closes it.
```

* No game-process detection, no PID tracking, nothing happens when the game exits.
* Steam `-applaunch` returns almost immediately (Steam forwards to its running instance).
* Direct and Xbox runners use `child_process.exec`, whose callback fires **when the started process exits**;
  the awaited promise therefore stays pending for the game's lifetime (UI is not blocked).
* Vanilla launches do **not** run ModLinker and do **not** remove previously linked files; they rely on the
  loader's "disable" argument (e.g. `--doorstop-enable false`). Exception: EGS (5.5.4).

### 5.3 Argument generation per loader (`GameInstructions`)

Game-specific override first: `GAME_INSTRUCTIONS = { "AncientDungeonVR": ModsPathInstructions }`, keyed by
`internalFolderName`. Otherwise by `packageLoader`. `P` = profile path (absolute), `N` = profile name.

| Loader | Modded parameter list | Vanilla parameter list |
|---|---|---|
| `bepinex` (doorstop v3) | `--doorstop-enable` `true` `--doorstop-target` `@bepInExPreloaderPath` | `--doorstop-enable` `false` |
| `bepinex` (doorstop v4) | `--doorstop-enabled` `true` `--doorstop-target-assembly` `@bepInExPreloaderPath` | `--doorstop-enable` `false` **(as implemented (likely bug): no "d")** |
| `bepisloader` | `--hookfxr-enable` `--bepinex-target` `@profileDirectory<sep>BepInEx` `--doorstop-enabled` `true` `--doorstop-target-assembly` `@bepInExRendererPreloaderPath` | `--hookfxr-disable` `--doorstop-enabled` `false` |
| `melonloader`, `recursive-melonloader` | `--melonloader.basedir` `@profileDirectory` [+ `--melonloader.agfregenerate` if neither `P/MelonLoader/Managed/Assembly-CSharp.dll` nor `P/MelonLoader/Il2CppAssemblies/Assembly-CSharp.dll` exists] | `--no-mods` |
| `northstar` | `-northstar` `-profile=@northstarDirectory` | `-vanilla` |
| `godotml` | `--script` `res://addons/mod_loader/mod_loader_setup.gd` `--enable-mods` `--mods-path` `@profileDirectory<sep>mods` | (none) |
| `none` | (none) | (none) |
| AncientDungeonVR (override) | `--mods-path` `@profileDirectory<sep>mods` | (none) |
| `shimloader` | `--mod-dir` `P/shimloader/mod` `--pak-dir` `P/shimloader/pak` `--cfg-dir` `P/shimloader/cfg` `--overlay-dir` `P/shimloader/overlay` | (none) |
| `lovely` | `--mod-dir` `P/mods` | `--vanilla` |
| `return-of-modding` | `--rom_modding_root_folder` `P` | `--rom_enabled` `false` |
| `gdweave` | `--gdweave-folder-override=@gdweaveFolder` | `--gdweave-disable` |
| `gdpatch` | `--gdpatch-root-directory=@gdpatchFolder` | `--gdpatch-disable` |
| `umm` (doorstop v3) | `--doorstop-enable` `true` `--doorstop-target` `@ummPreloaderPath` | `--doorstop-enable` `false` |
| `umm` (doorstop v4) | `--doorstop-enabled` `true` `--doorstop-target-assembly` `@ummPreloaderPath` | `--doorstop-enabled` `false` |
| `rivet` | `-rivetEnable` `true` `-rivetTarget` `P/Rivet/Loader.dll` `-rivetDirectory` `P/Rivet/Mods` | `-rivetEnable` `false` |
| `mio` | `--mods-path` `P'/mods` `--mods-config-path` `P'/modconfig` (P' = `Z:` + realpath(P) on Linux, else P) | `--vanilla` |

Extra arguments **only on linux/darwin**:

* bepinex (v3 and v4) and bepisloader: append `--r2profile` `@profileName`; `--server` if
  `game.instanceType === "server"`; if `<active profile>/unstripped_corlib` exists: v3 →
  `--doorstop-dll-search-override @bepInExCorlibs`, v4/bepisloader → `--doorstop-mono-dll-search-path-override @bepInExCorlibs`.
* umm: append `--r2profile` `@profileName`.

Doorstop version (`getUnityDoorstopVersion`): if `P/.doorstop_version` exists, `major = Number(content.split(".")[0])`;
return `major` if truthy and `> 3`, else `3`. Only `4` selects the v4 branch; **5+ falls back to the v3
arguments** (as implemented).

#### 5.3.1 Placeholder resolution (`GameInstructionParser.parse`)

For each regex match `@[a-zA-Z0-9]+` in an argument that is a known key, the resolved value replaces all
occurrences (`String.replace(new RegExp(key, "g"), value)`: note JS replacement-pattern semantics: a `$`
in the value would be interpreted). Unknown `@tokens` stay literal.

| Token | Value |
|---|---|
| `@profileDirectory` | `P` |
| `@profileName` | `N` |
| `@northstarDirectory` | `P/R2Northstar` |
| `@gdweaveFolder` | `P/GDWeave` |
| `@gdpatchFolder` | `P/GDPatch` |
| `@bepInExCorlibs` | `realpath(P/unstripped_corlib)` (error if missing) |
| `@ummPreloaderPath` | `P/UMM/Core/UnityModManager.dll` (Linux: `realpath`, prefixed `Z:` if Proton) |
| `@bepInExPreloaderPath` | see below |
| `@bepInExRendererPreloaderPath` | see below |

`@bepInExPreloaderPath`: list `P/BepInEx/core` (Linux: realpath of it) in readdir order and take the **first**
entry whose name is exactly one of
`["BepInEx.Unity.Mono.Preloader.dll", "BepInEx.Unity.IL2CPP.dll", "BepInEx.Preloader.dll", "BepInEx.IL2CPP.dll", "BepInEx.NET.CoreCLR.dll"]`
(case-sensitive, readdir order: not list priority); result `core/<dll>`; on Linux prefix `Z:` when the
determined launch type is Proton. Missing → R2Error "Failed to find preloader dll".

`@bepInExRendererPreloaderPath`: same list without `BepInEx.NET.CoreCLR.dll`; Windows searches
`P/Renderer/BepInEx/core`, **Linux searches `P/BepInEx/core`** (as implemented); any error → `''`
(the argument becomes an empty quoted string).

### 5.4 Steam directory and game directory detection

#### 5.4.1 Windows Steam directory

1. `global.steamDirectory` if non-null and non-empty.
2. Else run `powershell.exe "Get-ItemProperty -Path HKLM:\SOFTWARE\WOW6432Node\Valve\Steam -Name "InstallPath""`
   (execSync), take the line starting with `InstallPath`, strip up to and including the `:` → value. Empty →
   error. Equivalent: registry `HKLM\SOFTWARE\WOW6432Node\Valve\Steam`, value `InstallPath` (HKCU
   `SteamPath` is **not** consulted).

Settings "Change Steam folder": user picks the executable; valid names (case-insens.): win32 `steam.exe`,
linux `steam.sh`, darwin `steam.app`; stored value = `dirname(realpath(file))`. Default picker path win32
`%ProgramFiles(x86)%\Steam`.

#### 5.4.2 Steam game directory (Windows; Linux equivalent noted)

1. `gameSpecific.gameDirectory` if non-null (returned even if it doesn't exist).
2. Else `steamapps = <steamDir>/steamapps` (Linux: first existing of `<s>/steamapps`, `<s>/steam/steamapps`,
   `<s>/root/steamapps`, realpath'd). `locations = [steamapps]`.
3. If `steamapps/libraryfolders.vdf` exists (case-insens. file name), parse with `@node-steam/vdf`:
   * new format: `libraryfolders` object → for each key that is numeric → push `path.join(entry.path, 'steamapps')`;
   * old format: `LibraryFolders` object → numeric keys → `path.join(value, 'steamapps')` (value is a string).
   Parse error → VdfParseError "Unable to parse libraryfolders.vdf".
4. For each location that exists: if it contains (case-insens.) `appmanifest_<storeIdentifier>.acf` →
   `manifestLocation = location` (**the last matching location wins**).
5. Parse the acf, `installdir = AppState.installdir`; `gamePath = <manifestLocation>/common/<installdir>`.
6. If `gamePath` exists:
   * Windows: if `activeGame.steamFolderName` contains `/` → `path.join(dirname(gamePath), ...steamFolderName.split('/'))`;
   * Linux: if `steamFolderName.startsWith(installdir + "/")` → `path.join(dirname(gamePath), steamFolderName)`;
   * else `gamePath`.
   Otherwise error "<game> does not exist in Steam's specified location".

`storeIdentifier` = the distribution's `identifier` (Steam app id string). Uses the active distribution
(first distribution by default, or the one chosen on game selection).

Settings "Change game folder": pick the executable; must match one of `exeNames` (case-insens. basename)
else "incorrect game directory" modal; Xbox: must be `gamelaunchhelper.exe`. Stored = `dirname(realpath(file))`.
Default picker path win32 `%ProgramFiles(x86)%\Steam\steamapps\common\<steamFolderName>`.

#### 5.4.3 Other resolvers

* **DRMFree** (oculus, origin, other; EGS on Linux/mac): only `gameSpecific.gameDirectory`, else error
  "Unable to resolve the <game> install folder".
* **EGS (Windows)**: setting if non-null; else read
  `C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat` (JSON), find
  `InstallationList[].AppName === storeIdentifier` (case-sensitive) whose `InstallLocation` exists.
  Entry fields: `InstallLocation, NamespaceId, ItemId, ArtifactId, AppVersion, AppName`.
* **Xbox Game Pass**: setting if non-null; else
  `powershell.exe "get-appxpackage -Name <storeIdentifier> | select -expand InstallLocation"` → trim →
  realpath → must exist.

### 5.5 Runners: exact commands

`args` = parsed parameter list; `mapped = args.map(v => `"${v}"`).join(' ')` (no escaping of embedded
quotes); `LP` = `gameSpecific.launchParameters` (raw, appended verbatim, may be empty → trailing space).

#### 5.5.1 Steam (Windows)

```ts
ChildProcess.exec(`"${steamDir}/Steam.exe" -applaunch ${storeIdentifier} ${mapped} ${LP}`)
```

Example: `"C:\Program Files (x86)\Steam/Steam.exe" -applaunch 632360 "--doorstop-enable" "true" "--doorstop-target" "C:\Users\u\AppData\Roaming\r2modmanPlus-local\RiskOfRain2\profiles\Default\BepInEx\core\BepInEx.Preloader.dll" `

Run through the shell (`exec` → `cmd.exe /d /s /c`). Error → "Error starting Steam".

#### 5.5.2 Direct (steam-direct, oculus, origin, other)

```ts
gameDir = realpath(resolver.getDirectory(game));
gameExecutable = readdir(gameDir).filter(x => game.exeName.includes(x))[0];   // exact, case-sensitive; may be undefined
ChildProcess.exec(`"${gameExecutable}" ${mapped} ${LP}`, { cwd: gameDir, windowsHide: false });
```

(Relative executable name resolved via cwd; with no match the command is `"undefined" …`.)

#### 5.5.3 Xbox Game Pass (Windows only)

```ts
gameDir = realpath(getDirectory(game));
exe = readdir(gameDir).find(x => x === "gamelaunchhelper.exe");
ChildProcess.exec(`"${path.join(gameDir, exe)}" ${mapped} ${LP}`, { cwd: gameDir, windowsHide: false });
```

#### 5.5.4 Epic Games Store

Arguments are generated but **not passed**. Instead:

* Modded: if loader is `bepinex`: `setDoorstopEnabled(profile, true)`; then `ModLinker.link` (again); open URL.
* Vanilla: if `bepinex`: `setDoorstopEnabled(profile, false)`; `ModLinker.link`; open URL.
* URL (via `shell.openExternal`), from `LauncherInstalled.dat` entry with
  `AppName.toLowerCase() === storeIdentifier.toLowerCase()`:
  `com.epicgames.launcher://apps/${NamespaceId}%3A${ItemId}%3A${ArtifactId}?action=launch&silent=true`.
  (The dat path is hard-coded `C:\ProgramData\…` even on Linux/mac.)
* `setDoorstopEnabled`: only if `P/doorstop_config.ini` exists; parse with the config parser (§7.2);
  doorstop v3: section `[UnityDoorstop]`, set `targetAssembly = <@bepInExPreloaderPath>`, `enabled = true|false`;
  v4: section `[General]`, `target_assembly`, `enabled`; others → error "Unsupported Doorstop version";
  save with `saveConfigurationFile` (normalised rewrite, §7.3). ModLinker then copies the ini into the game dir.

#### 5.5.5 Steam (macOS)

`"<Steam.app>/Contents/MacOS/steam_osx" -applaunch <id> <mapped> <LP>` where Steam.app is
`/Applications/Steam.app` (the `find(async …)` always returns the first candidate: as implemented).

#### 5.5.6 Steam (Linux): brief

* Launch type: setting `launchType` (Auto/Native/Proton; only for platform `steam`). Auto → Proton if
  (`<gameDir>/.forceproton` exists) or depot table says so (`src/depots/*.depot.json`, keyed by
  settingsIdentifier: Valheim, ValheimServer, Muck, LethalLeagueBlaze, CatsAreLiquidABP, BackpackHero; first
  `AppState.InstalledDepots` key or `default`) or, if no depot table, the game dir contains any `*.exe`.
* Proton modded: ensure `compatdata/<appid>/pfx/user.reg` has `"winhttp"="native,builtin"` (or `winmm` for
  gdweave/gdpatch) in section `[Software\\Wine\\DllOverrides]` (backup `user.reg.bak`). (A
  `WINEDLLOVERRIDES` value is computed but never actually passed: as implemented.)
* Native modded: `chmod 755` every `*.sh` in the profile root; the game must be started through the wrapper
  set in Steam launch options: `"<MOD_ROOT>/linux_wrapper.sh" %command%` (flatpak: `web_start_wrapper.sh`;
  macOS: `"<MOD_ROOT>/macos_proxy" %command%`). The wrapper consumes `--r2profile`, `--doorstop-*`, `--server`.
  The wrapper scripts are copied from app statics to MOD_ROOT on every splash (if content differs) and chmod 755.
* Non-flatpak: `execSync("\"<steamDir>/steam.sh\" -applaunch <id> <mapped> <LP>")`. Flatpak: write
  `MOD_ROOT/wrapper_args.txt` (`--` or `<MOD_ROOT>/linux_wrapper.sh`, then args, then shell-parsed LP,
  newline-joined) and `xdg-open steam://run/<id>/` (Steam Deck game mode: `steam_executable_launch.sh`).
* For bepinex/bepisloader with Native launch type, ModLinker copies nothing.

### 5.6 ModLinker (copy profile root files into the game directory)

Called before every modded launch (and after every install batch via `syncProfileRootFiles`, errors ignored).

```ts
if ([BEPINEX, BEPISLOADER].includes(loader) && ['linux','darwin'].includes(platform)
        && determinedLaunchType === NATIVE) return [];           // nothing linked
gameDir = resolver.getDirectory(game);
for (const entry of readdir(P)) {
  if (lstat(P/entry).isFile()) {
     target = rootFilesDestination(entry);                        // null -> skip
     if (!isFileIdentical(P/entry, target/entry)) { copyFile; utimes(target/entry, mtime(P/entry), mtime(P/entry)); }
     linked.push(target/entry);
  } else if (isDirectory && !EXCLUDED.includes(entry.toLowerCase())) {
     for (const f of FileTree(P/entry).getRecursiveFiles()) {    // recursive copy, same identical check
        dst = path.join(gameDir, path.relative(P, f)); ensureDir; copy if not identical; set mtime; linked.push(dst);
     }
  }
}
settings.linkedFiles = linked;
```

* `rootFilesDestination(file)`:
  * `mods.yml` (case-insens.) → skip;
  * loader `shimloader`: only `ue4ss.dll`, `dwmapi.dll`, `ue4ss-settings.ini` (case-insens.) →
    `<gameDir>/<dataFolderName>/Binaries/Win64`; all other root files skipped;
  * loader `rivet`: only `version.dll` → `<gameDir>/Release`; others skipped;
  * otherwise → `<gameDir>`.
* `EXCLUDED` directories (lower-case compare):
  `["bepinex", "bepinex_server", "mods", "melonloader", "plugins", "userdata", "_state", "userlibs", "qmods",
  "shimloader", "returnofmodding", "gdweave", "renderer", "umm", "rivet", "modconfig", "gdpatch"]`.
  Every other directory in the profile root is mirrored into the game dir, e.g. `doorstop_libs/`,
  `dotnet/` (BepInEx IL2CPP), `addons/` (GodotML), `mio-mod-loader/`, `R2Northstar/`, `UE4SS`-style
  extra folders. (The comparison is on the lower-cased name, so `Mods/` and `UserData/` of
  recursive-melonloader and `MelonLoader/` are excluded.)
* `isFileIdentical(a, b)` = both exist && `size` equal && `mtime.getUTCMilliseconds()` equal.
  **as implemented (likely bug):** compares only the millisecond *component* (0-999). Since copies get the
  source mtime set, comparing full mtime (+ size) is compatible and safer.
* Previously linked files are **never cleaned up** (`cleanupLinkedFiles` exists but is unused);
  `linkedFiles` is informational only.

---------------------------------------------------------------------------------------------------

## 6. ecosystem.json schema and the Game model

### 6.1 Schema (`ThunderstoreEcosystem`, schemaVersion `0.3.0` bundled)

```ts
interface ThunderstoreEcosystem {
  schemaVersion: string;
  communities: { [identifier: string]: Community };        // not used by core logic
  games: { [identifier: string]: EcosystemGame };           // identifier e.g. "riskofrain2" (= community slug)
  modloaderPackages: { loader: Loader; packageId: string; rootFolder: string }[];
  packageInstallers: { [key: string]: { name: string; description: string } };  // only "legacy"; unused
}
interface EcosystemGame {
  uuid: string; label: string;
  meta: { displayName: string; iconUrl: string | null };
  distributions: { platform: Platform; identifier?: any }[];
  r2modman: R2Modman[] | null;                              // one entry per selectable game (e.g. game + server)
  thunderstore?: Community; tcli?: object;
}
interface R2Modman {
  meta: { displayName: string; iconUrl: string | null };    // displayName shown in r2modman (may differ from game.meta)
  internalFolderName: string;          // data folder name under ROOT; also package-DB community key
  dataFolderName: string;              // e.g. "Risk of Rain 2_Data" (Unity) / UE project folder (shimloader)
  distributions: { platform: Platform; identifier?: any }[];  // identifier = Steam appid / EGS AppName / Xbox package name
  settingsIdentifier: string;          // key of per-game settings row; unique per entry
  packageIndex: string;                // https://thunderstore.io/c/<community>/api/v1/package-listing-index/
  steamFolderName: string;             // folder under steamapps/common (may contain "/" for nested)
  exeNames: string[];                  // candidate executables (direct launch, folder validation)
  gameInstanceType: "game" | "server";
  gameSelectionDisplayMode: "visible" | "hidden";
  additionalSearchStrings: string[];
  packageLoader: Loader;
  installRules: InstallRule[];
  relativeFileExclusions: string[] | null;
}
interface InstallRule {
  route: string;                       // relative to profile, "/" separated, e.g. "BepInEx/plugins"
  trackingMethod: "none" | "package-zip" | "state" | "subdir" | "subdir-no-flatten";
  subRoutes: InstallRule[];
  defaultFileExtensions: string[];     // e.g. [".dll"], [".mm.dll"], [] ; matched with endsWith, case-insens.
  isDefaultLocation: boolean;          // first default rule receives unmatched files
}
type Platform = "epic-games-store" | "oculus-store" | "origin" | "other" | "steam" | "steam-direct" | "xbox-game-pass";
type Loader = "bepinex" | "bepisloader" | "gdpatch" | "gdweave" | "godotml" | "lovely" | "melonloader" | "mio"
            | "none" | "northstar" | "recursive-melonloader" | "return-of-modding" | "rivet" | "shimloader" | "umm";
```

Bundled data (3.2.21): 394 games, 355 r2modman entries; loaders: bepinex 279, recursive-melonloader 39,
shimloader 12, melonloader 6, godotml 4, gdpatch 4, return-of-modding 2, umm 2, and 1 each of none
(AncientDungeonVR), lovely (Balatro), northstar (Titanfall2), gdweave (WEBFISHING), mio, bepisloader
(Resonite), rivet (ScrapMechanic). Tracking-method usage: subdir 1161, none 292, state 71,
subdir-no-flatten 4, package-zip 3. All `packageIndex` follow
`https://thunderstore.io/c/<slug>/api/v1/package-listing-index/`. No entry currently uses `hidden`.

Typical rule sets:

* BepInEx (RoR2): `BepInEx/plugins` [subdir, .dll, default], `BepInEx/core` [subdir], `BepInEx/patchers`
  [subdir], `BepInEx/monomod` [subdir, .mm.dll], `BepInEx/config` [none]; games add e.g.
  `BepInEx/GameData` [subdir], `BepInEx/Assets` [state], `BepInEx/Sideloader` [state, .hotmod/.h3mod], `QMods` [state].
* bepisloader (Resonite): BepInEx set + `Renderer/BepInEx/plugins` [subdir].
* melonloader (BackpackHero): `Mods` [state, .dll], `UserData/ModManager` [subdir-no-flatten, default],
  `UserLibs` [state, .lib.dll], `MelonLoader` [state] { `Managed` [state, .managed.dll], `Libs` [state] };
  relativeFileExclusions `manifest.json, icon.png, README.md, LICENCE`.
* shimloader (Palworld): `shimloader/mod` [subdir, default], `shimloader/pak` [subdir], `shimloader/cfg`
  [none], `shimloader/overlay` [subdir].
* northstar: `R2Northstar/mods` [state]; godotml: `mods` [package-zip, default]; umm: `UMM/Mods` [subdir, .dll, default].
* recursive-melonloader, return-of-modding, lovely, gdweave, gdpatch, mio, rivet, none: empty `installRules`
  (their plugin installers ignore rules).

`modloaderPackages` examples: `bbepis-BepInExPack` → `BepInExPack`, `denikson-BepInExPack_Valheim` →
`BepInExPack_Valheim`, `northstar-Northstar` → `Northstar`, `ReturnOfModding-ReturnOfModding` →
`ReturnOfModdingPack`, `Hell2Modding-Hell2Modding` → `ReturnOfModdingPack`, `LavaGang-MelonLoader` → ``
(twice: melonloader & recursive-melonloader), `Thunderstore-unreal_shimloader` → ``, `Thunderstore-lovely`,
`NotNet-GDWeave`, `GDPatch-GDPatch`, `MIO_Modding-MioModLoader` → `MioModLoader`,
`ResoniteModding-BepisLoader`/`ResoniteModding-BepInExRenderer` → `BepInExPack`, `UMM-UMM` → `UMM`,
`ReDoIngMods-Rivet` → `Rivet`, `GodotModding-GodotModLoader` → `` … (≈110 entries).

### 6.2 Loading, updating, caching

* Bundled copy: `src/assets/data/ecosystem.json`.
* Validation: AJV against `ecosystemValidationSchema.json` (loose: requires top-level `games`,
  `modloaderPackages`; each game requires `r2modman` (array or null)). Failure → R2Error "Schema validation error".
* `removeUnsupportedEntries`: drop r2modman entries whose `packageLoader` is unknown; drop unknown platforms
  from `distributions` (drop the entry if none remain; a game whose r2modman list becomes empty is dropped,
  unless it was empty to begin with); drop modloaderPackages with unknown loaders.
* Remote update (`updateLatestEcosystemSchema`, triggered when the game selection screen mounts, or by the
  UI indicator):
  * `GET https://thunderstore.io/api/experimental/schema/dev/latest/` with `If-Modified-Since` = saved
    `lastModified` (if any); timeouts 5 s response / 10 s total; retry 3 × 1 s; 304 → "not-modified".
  * fetched → validate → **merge** with bundled: `communities`, `games`, `packageInstallers` = shallow
    `{...bundled, ...latest}` (latest wins per key); `modloaderPackages` = union keyed by `packageId`
    (bundled first, latest overrides, Map insertion order); `schemaVersion` = latest's.
  * write `ROOT/latest-ecosystem-schema.json` = `JSON.stringify({...merged, version: "3.2.21", lastModified?})`
    (`lastModified` = response `Last-Modified` header string).
  * failed fetch → if no saved file: write the bundled schema; reactives from saved/bundled; error shown.
* Reading the saved file: must parse, validate (without `version`/`lastModified`), and `version` must equal
  the app version exactly (`VersionNumber.isEqualTo`), else bundled is used.
* At boot (`boot/ecosystem.ts`) the cached schema is loaded before `ROOT` is known (ROOT is `''` → path
  `latest-ecosystem-schema.json` relative to the CWD): effectively the bundled schema is used until the
  game selection screen refreshes it (as implemented).
* Reactive list: every `[identifier, r2modmanEntry]` pair (games in object order, entries in array order).

### 6.3 Mapping to `Game`

```ts
new Game(
  entry.meta.displayName,        // displayName
  entry.internalFolderName,
  entry.settingsIdentifier,
  entry.steamFolderName,
  entry.exeNames,                // exeName[]
  entry.dataFolderName,
  entry.packageIndex,            // thunderstoreUrl
  identifier,                    // thunderstoreIdentifier (key in games{})
  entry.distributions.map(x => new StorePlatformMetadata(x.platform, x.identifier || undefined)),
  entry.meta.iconUrl ?? "",
  entry.gameSelectionDisplayMode,
  entry.gameInstanceType,        // instanceType
  entry.packageLoader,
  entry.additionalSearchStrings,
)
```

* `activePlatform` defaults to `distributions[0]`; `setActivePlatformByStore(p)` picks the first distribution
  with that platform (a game may list the same platform twice; only the first is reachable).
* `GameManager.defaultGame` = first game with `internalFolderName === "RiskOfRain2"` (used to load settings
  before a game is chosen). `findByFolderName(name)` = first match (ambiguous for shared folder names).
* Game list UI: sorted favourites first (by `settingsIdentifier`), then `displayName` case-insensitive;
  tabs by `gameInstanceType`; search on displayName and `additionalSearchStrings` (substring, case-insens.);
  `hidden` entries in a separate collapsed list.
* `MOD_LOADER_VARIANTS` and `InstallationRules.RULES` are derived from the same reactive list (§4.2).

### 6.4 Install rules lookup

`InstallRulePluginInstaller.rule` = `getGameConfigBySettingsIdentifier(activeGame.settingsIdentifier)` →
`{gameName: internalFolderName, rules: installRules, relativeFileExclusions}`.

### 6.5 Depots (Linux only)

`src/depots/master.json` maps settingsIdentifier → depot file with `{depots: {"<depotId>"|"default": {use_proton: bool}}}`.

### 6.6 Game icons

`iconUrl` is a relative asset path (e.g. `riskofrain2/riskofrain2-cover-360x480.webp`). Resolution:
bundled `public://images/game_selection/<iconUrl>` → `APPDATA_DIR/image-cache/<iconUrl parts>` (rejects
`..`, leading `/`, `\`) → download `https://gcdn.thunderstore.io/assets/<iconUrl>` (CDN host replaced,
10 s timeout, circuit breaker after 3 consecutive failures; 404/403 don't count) and cache → placeholder
`placeholder.webp`. Non-bundled games' icons are prefetched after an ecosystem update.

---------------------------------------------------------------------------------------------------

## 7. Config editor

### 7.1 Discovery (`ConfigSelectionLayout`)

```ts
const configLocation = activeProfile.getProfilePath();
const tree = FileTree.buildFromLocation(configLocation);
tree.removeDirectories('dotnet');
tree.removeDirectories('_state');
tree.navigateAndPerform(plugins => {                       // BepInEx/plugins
    plugins.getDirectories().forEach(value => plugins.navigateAndPerform(sub => sub.removeFilesWithBasename('manifest.json'), value.getDirectoryName()));
}, 'BepInEx', 'plugins');
const files = tree.getDirectories().flatMap(d => d.getRecursiveFiles());   // NOTE: profile-root files excluded
for (const file of files)
    if ([".cfg", ".txt", ".json", ".yml", ".yaml", ".ini"].includes(path.extname(file).toLowerCase()))
        configFiles.push(new ConfigFile(file.substring(configLocation.length + 1), file, lstat(file).mtime));
// HACK: first profile-ROOT file whose lower-cased name ends with 'ue4ss-settings.ini' is added as "UE4SS-settings.ini"
```

* Display name = path relative to the profile (OS separators), e.g. `BepInEx\config\BepInEx.cfg`.
* Search: case-insensitive substring of the name. Sort: Name (`localeCompare`) or Last updated (newest
  first); Standard / Reverse.
* Actions per file: Edit, Open (OS default app), Delete (unlink).
* `ConfigEditLayout`: **structured editor iff `name.endsWith(".cfg")`** (case-sensitive), else raw text
  editor (read whole file, save writes the edited text verbatim).

### 7.2 Structured parser (`ConfigUtils.buildConfigurationFileFromPath`)

```ts
lines = text.split(/\r?\n/);
section = { sectionName: "", entries: [] };  sections = [section];  sectionLines = [];
for (const line of lines) {
  if (line.trim().startsWith("[")) {                          // any line starting with "[" (no "]" check)
     section.entries = buildEntries(sectionLines);
     section = { sectionName: line.trim().substring(1, line.trim().length - 1), entries: [] };
     sections.push(section); sectionLines = [];
  } else if (line.trim().length > 0) sectionLines.push(line.trim());   // blank lines dropped
}
section.entries = buildEntries(sectionLines);
return sections.filter(s => s.sectionName !== "");          // entries before the first [section] are DROPPED

buildEntries(lines):
  comments = [];
  for (line of lines) {
    if (line.startsWith("#")) comments.push(line);
    else if (line.indexOf("=") > 0) {                          // ';' comments / other lines without '=' are dropped
      const [name, ...rest] = line.split("=");
      entries.push({ entryName: name.trim(), value: rest.join("=").trim(), cachedValue: <same>,
                     commentLines: buildComments(comments), displayType: displayType(comments) });
      comments = [];
    }
  }

buildComments(comments) = comments
  .filter(c => c.trim().substring(1).length > 0)              // drops bare "#"
  .map(c => c.startsWith("##")
        ? { isDescription: true,  displayValue: c.substring(2).trim(), rawValue: c }
        : { isDescription: false, displayValue: c.substring(1).trim(), rawValue: c });

displayType(comments):
  any includes '# Setting type: Boolean'                                        -> 'boolean'
  any includes '# Multiple values can be set at the same time by separating them with' -> 'multi-select'
  any includes '# Acceptable values:'                                           -> 'single-select'
  else                                                                          -> 'input'
```

BepInEx 5 `.cfg` reference shape:

```ini
## Settings file was created by plugin X v1.0.0
## Plugin GUID: com.x

[General]

## Description of the setting
# Setting type: Boolean
# Default value: true
Enabled = true

## Pick one
# Setting type: Mode
# Default value: A
# Acceptable values: A, B, C
Mode = A

# Setting type: Int32
# Default value: 5
# Acceptable value range: From 1 to 10
Count = 5
```

Select options (`getSelectOptions`): boolean → `["true", "false"]`; single/multi → the comment containing
`# Acceptable values:` → `rawValue.substring("# Acceptable values: ".length).split(",").map(trim).sort()`
(sorted alphabetically). The current value is added as an extra option if not in the list. Multi-select
initial selection = `value.split(',')`; on change value = `selections.map(trim).join(', ')`. `input`
entries are free text. "Acceptable value range" has no special handling in the current editor (only the
dead `ConfigLine` class parsed it).

### 7.3 Save format (`saveConfigurationFile`)

```ts
let s = "";
for (const section of sections) {
  if (section.sectionName.trim().length > 0) s += `[${section.sectionName}]\n\n`;
  for (const entry of section.entries) {
     const comments = entry.commentLines.map(c => c.rawValue).join("\n");
     if (comments.length > 0) s += `${comments}\n`;
     s += `${entry.entryName} = ${entry.value}\n\n`;
  }
}
writeFile(path, s);
```

Normalised output (always `\n`): header comments before the first section, blank lines, bare `#` lines and
`;`/non-`=` lines are lost; comments/entries are trimmed. Example output for the file above:

```ini
[General]

## Description of the setting
# Setting type: Boolean
# Default value: true
Enabled = false

## Pick one
# Setting type: Mode
# Default value: A
# Acceptable values: A, B, C
Mode = B

# Setting type: Int32
# Default value: 5
# Acceptable value range: From 1 to 10
Count = 5

```

(The plugin header `## Settings file was created…` before `[General]` is dropped: as implemented.)

### 7.4 Dead code

`utils/BepInExConfigUtils.ts` + `model/file/ConfigLine.ts` (older parser that kept the original text and
replaced only `key = value` lines, root section `root`, `;` comments, range parsing from
`# Acceptable value range` via `/\d+/g`) are **unused**.

---------------------------------------------------------------------------------------------------

## 8. Other core features

### 8.1 Clean mod cache (Settings → "Clean mod cache")

```ts
profiles = readdir(MOD_ROOT/profiles).filter(isDirectory);
activeMods = union of getModList(profile) for every profile (errors skipped);
for (folder of readdir(CACHE)) {
  if (folder === '_state') continue;
  if (!isDirectory(CACHE/folder)) continue;
  if (no installed mod anywhere has name === folder)  -> remove online markers for every version folder, empty + rmdir CACHE/folder
  else for (versionFolder of readdir(CACHE/folder))
         if (no installed mod with that name has version.toString() === versionFolder)
             -> remove online marker CACHE/_state/online/<folder>-<versionFolder>, empty + rmdir (errors ignored)
}
```

Note: the cleanup runs in a detached promise chain (the settings button does not wait for it).
**Consequence**: state-tracked mods that are disabled still need their cache to re-enable: they are
installed, so their cache is kept.

### 8.2 Toggle download cache

`global.ignoreCache` (UI "Download cache: enabled/disabled"). When true every download ignores
`CACHE/<name>/<ver>` presence.

### 8.3 Copy log to clipboard

Per loader log path (relative to the profile):

| Loader | Log file |
|---|---|
| bepinex, bepisloader | `BepInEx/LogOutput.log` |
| melonloader | `MelonLoader/Latest.log` |
| return-of-modding | `ReturnOfModding/LogOutput.log` |
| gdweave | `GDWeave/GDWeave.log` |
| gdpatch | `GDPatch/output.log` |
| umm | `UMM/Core/Log.txt` |
| rivet | `Rivet/RivetLoader.log` |
| others (incl. recursive-melonloader, northstar, …) | `""` → read fails → error "Failed to copy the log to the clipboard" |

Clipboard text: if `text.length >= 1992` → raw text; else ``"```\n" + text + "\n```"`` (Discord code block
fits the 2000-char limit). (`LogOutput` existence poller uses the same paths, with northstar mapped to
`MelonLoader/Latest.log`.)

### 8.4 Show dependency strings

Modal listing every installed mod as `${mod.getName()}-${mod.getVersionNumber().toString()}` (one per line,
mods.yml order).

### 8.5 Copy troubleshooting info

```
App: r2modman v3.2.21
Game: <displayName> (<platform value>)
Steam path: <steam dir with Windows username masked, or ->
Game path: <game dir masked, or ->
Profile path: <profile path masked>
Custom launch arguments: <launchParameters or ->
Mod list in cache: <count> mods, hash updated <date or never>
Mod list in memory: <n> mods, updated <date or never>
```

Masking: `/([A-Za-z]:)[\\\/]Users[\\\/][^\\\/]+[\\\/]/` → `$1\Users\***\`.

### 8.6 Enable / disable all mods

Settings entries dispatch enable/disable for the whole mod list (loaders skipped), then navigate to the
installed list.

### 8.7 Reset game installation (Steam only)

Only if `isInstalledViaSteam`. Resolve game dir; sanity check that at least one `exeNames` file exists in it;
`emptyDirectory(gameDir)` (deletes everything inside!); open `steam://validate/<appid>`.

### 8.8 Launch parameters

Free text stored in `gameSpecific.launchParameters`; appended raw after the generated quoted args (Linux
flatpak: shell-parsed with `shell-quote`).

### 8.9 Concerning packages ("unlinked")

For installed mods with `onlineSource === true`: concerning if the package is no longer in the online list,
or its installed version is no longer among the package's versions in the DB. Shown unless
`trustedPackage` (user clicked "review/trust" → `trustedPackage: true` saved in mods.yml).

### 8.10 App log

`ROOT/log.txt`: full rewrite of all lines on every log call; line format
`${new Date().toLocaleTimeString()} [${severity}]: ${message}`; severities `ACTION_STOPPED, BREAKING, INFO,
ERROR, DEBUG`.

### 8.11 Features that do NOT exist in this version

* No "preloader fix" (removed in older versions).
* No explicit per-mod version pinning (see §2.10.2 for the pinning-like behaviour).
* No game process monitoring.
* No plain-text mod list export (only `.r2z` file / code, and the dependency-strings modal).
* No cleanup of files linked into the game directory.
* No integrity/hash verification of downloads.

---------------------------------------------------------------------------------------------------

## 9. Consolidated gotchas (checklist for a compatible Rust port)

1. **Identity is `Owner-Name`** (`ManifestV2.name`), compared case-sensitively almost everywhere (mods.yml,
   cache paths, state files, DB lookups), except mod-loader detection (case-insensitive).
2. **mods.yml** is js-yaml output with fixed key order, `icon` omitted, `versionNumber` nested; missing file
   is created as `[]`; **missing/falsy `enabled` = disabled**; missing fields vanish on next save.
3. **State files** (`yaml` v1) store **absolute cache paths** and OS-separator relative paths; disabled
   entries in `installation_state.yml` get `.manager.disabled`. Parse leniently; accept `/` and `\`.
4. **Mod-loader detection is global** across all games (whole `modloaderPackages` list, except BONEWORKS).
5. Unmatched package files go to the **default rule** (e.g. `BepInEx/plugins/<Name>/manifest.json`).
   `relativeFileExclusions` applies **only** to `state` tracking (with a lower-casing mismatch for nested files).
6. Nested rule routes use **OS separators** (path.join); top-level routes keep `/`.
7. **Uninstall of subdir installs only searches `BepInEx/*/`, `shimloader/*/`, `UMM/*/`** (two levels).
8. Mod loader uninstall deletes **all regular files in the profile root** except `mods.yml`; BepisLoader uninstall is a no-op.
9. Disable = rename to `.old` (subdir & most plugin installers), delete (state), marker file (GDPatch);
   enable re-copies state files from the cache.
10. Conflicts: last **enabled** mod in mods.yml order owns a state-tracked file.
11. Doorstop: v3 vs v4 by `.doorstop_version` major; **5+ uses v3 args**; **BepInEx v4 vanilla uses
    `--doorstop-enable false`**; UMM v4 vanilla uses `--doorstop-enabled false`.
12. Preloader DLL = first match in **readdir order** among 5 names; Renderer preloader on Linux looks in the
    wrong dir.
13. ModLinker copies root files + non-excluded dirs into the game dir before modded launches **and after every
    install**; identical check uses only `getUTCMilliseconds()`; nothing is ever unlinked.
14. Steam launch: `"<steam>/Steam.exe" -applaunch <appid> "a" "b" <raw params>`; EGS ignores args and edits
    `doorstop_config.ini` instead; Direct/Xbox promises resolve on game exit.
15. **Profile code**: POST body `"#r2modman\n" + base64(zip)` (no `cdn` param), response `key`; GET adds
    `?cdn=`; strip prefix, trim, base64-decode; 20 000 000-byte zip limit; UUID regex.
16. **.r2z**: `export.r2x` + `config/…` (whole BepInEx/config) + other `.cfg/.txt/.json/.yml/.yaml/.ini`
    files with **backslash entry names on Windows**; import maps `config/`/`config\` → `BepInEx/config`,
    blocks 24 executable extensions, extracts everything else relative to the profile; `enabled` missing in
    r2x ⇒ enabled.
17. Profile import installs **only the listed versions** (no dependency resolution) and does not run
    conflict resolution or ModLinker.
18. Package index hash = SHA-256 of **gzip bytes**; chunks fetched via the preferred CDN host; partial
    refresh never stores the hash and never prunes.
19. Dependency resolution: latest versions for normal installs (skip already-installed deps), exact
    versions for `Modpacks` category; ordering comparator is non-transitive.
20. Local import of a standard Thunderstore `manifest.json` takes the **V1 path** (author from file name);
    `manifest.json` is only (re)written if absent; `mm_v2_manifest.json` always written.
21. Config editor ignores profile-root files (except UE4SS-settings.ini), uses the structured editor only for
    names ending `.cfg`, and **save rewrites the whole file**, dropping everything before the first section.
22. Settings: global vs per-game (`settingsIdentifier`); data/profiles/cache/package DB per
    `internalFolderName` (RoR2 and RoR2 server share). Sort settings stored as enum **keys**, launch type /
    platform as **values**.
23. `latest-ecosystem-schema.json` lives in `ROOT`, `image-cache/` and `config/window-state.yml` in
    `APPDATA_DIR`; cached schema is discarded when its `version` ≠ app version.
24. `extractAllTo` (package downloads) has no explicit zip-slip guard; `extractEntryTo` (profile import) has one.
