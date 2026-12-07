# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.8.2] - 2026-12-07

### Fixed
- Mini apps installed as their own macOS apps no longer ask for their permissions again every time they are rebuilt (renamed, new icon, Nonla Desk updated). Each Mac now signs them with its own certificate, made the first time in a keychain of its own (`~/.nonla-desk/signing/`). Apps installed before this ask once more, after which permissions stick
- Nonla Desk itself keeps its permissions across updates: releases are signed with a stable certificate instead of an ad-hoc signature
- A wallpaper scene no longer shrinks into the top-left corner over a grey noise after the Mac wakes from sleep (the graphics process restarted); it redraws at full size on its own, on the desktop and in the menu bar panel

## [0.8.1] - 2026-12-03

### Fixed
- A mini app backend's message containing half an emoji (text cut in the middle of one) was thrown away whole; the broken character is now sent as U+FFFD and the rest arrives
- A backend message that cannot be parsed is reported as an error in the app's logs instead of showing up as ordinary output
- A backend sending a value JSON cannot hold (a BigInt, a circular object) no longer fails silently: `ctx.ipc.send` logs an error, and `ctx.storage` and `ctx.db` calls reject instead of never answering

## [0.8.0] - 2026-12-02

### Added
- Wallpapers: the desktop and the menu bar panel each draw one, or the built-in artwork. A wallpaper is a scene (a canvas script that draws and may animate the background) or an image (png, jpg, webp, gif)
- `nonladesk wallpaper`: `list`, `add <file> [--use]`, `use <id>|default [--panel]`, `remove`; for scenes `code <id>` and `edit-code <id>`, which replaces the whole code or, with `--old`/`--new`, one exact match. The guide is `nonladesk guide wallpaper`
- A Wallpapers window with previews, a Desktop and a Menu bar panel tab, and Add…: open it from its desktop icon, the desktop's right-click menu or View → Wallpapers…
- The menu bar panel can use its own wallpaper; by default it follows the desktop
- A scene runs in a worker, away from the desktop: if it throws or stops responding, the built-in artwork is shown instead. Images are recognised by their content, not their file name

### Changed
- The menu bar panel sits on native glass with the system shadow, and its scrollbar is a thin overlay that shows on hover

### Fixed
- The menu bar panel's scrollbar no longer sits on the wallpaper beside a mini app's panel

## [0.7.0] - 2026-12-01

### Added
- Install a mini app from a git repo: one repo is one app, with the zip layout at its root. The repo's name must start with `nonladesk-` (`me/nonladesk-color-picker`); the app's id does not change. `nonladesk show <user/repo>` fetches it for review without installing, `nonladesk import <user/repo> --commit <sha>` installs exactly the reviewed commit, and refuses if the repo has moved on
- Updates from the same repo: `nonladesk outdated` lists apps with a newer version, `nonladesk diff <app>` shows the new CHANGELOG entries and the code diff, `nonladesk import <app>` updates one app
- Optional `README.md` and `CHANGELOG.md` in an app: shown before installing, in new README and Changelog tabs of the app's details, and only the new entries when updating. Zip export carries them
- `nonladesk validate [folder]` checks an app repo before it is pushed: repo name, manifest, sizes, icon, JSX syntax, README and CHANGELOG, files outside the layout, unpinned imports, and things that look like secrets
- The app's details show the repo and commit it was installed from

### Changed
- Import's second tab is "From git repo": one field, check, install
- The `nonla-market` skill is now `nonla-share`, with the git repo flow and publishing steps

### Removed
- Marketplaces (`nonladesk market *`, `marketplace.json`). Apps installed from one stay installed as local apps; the old clones in `~/.nonla-desk/markets` are deleted

## [0.6.1] - 2026-11-27

### Fixed
- Removing a native app also removes its menu bar icon

## [0.6.0] - 2026-11-27

### Added
- Marketplaces: install mini apps from someone's git repo with a `marketplace.json`, like Claude Code plugin marketplaces. `nonladesk market add <user/repo>`, `market apps` (with install and update state), `market show`, `market install`, `market update`. `market outdated` lists installed apps with a newer version and `market diff` shows what changed, so each app is reviewed and updated on its own. The official one: `nonladesk market add devnonla/nonladesk-apps`
- Every mini app has a unique id (`color-picker`), kept in `manifest.json`; commands accept it. Existing apps get one from their name
- Import on the desktop (also ⌘O, or drop a zip): install a mini app from a zip or from a marketplace (`user/repo`). It checks the package first (format, files, and whether the code runs commands, uses the network, reads files or loads libraries), then installs it turned off
- Right-clicking an app shows where it came from: "Local app" or "From <marketplace>", with its version
- `nonla-market` skill: marketplaces and zips, and a full code review of someone else's app (every file, reported to the user) before installing it
- `nonladesk guide [develop|icon|share|review]`

### Changed
- Zip export and import use the marketplace layout (`manifest.json`, `frontend/index.jsx`, `backend/index.js`, `panel/index.jsx`, `icon.svg`); older zips still import
- `import` checks the manifest (`version` is required), size limits and extra files, refuses to overwrite an app with the same id without `--force`, and lists the files to review
- The `nonla-desk` skill is split into short install, develop and icon guides; `ctx.ui` is no longer documented
- Windows have a liquid glass frame: the title bar is frosted glass over the wallpaper, with no line under it, 12px corners and refined close and zoom lights
- Nonla Desk and Import sit in their own column on the right edge of the desktop; mini apps stay on the left
- The Nonla Desk and Import pages are wider

### Fixed
- Remove Native App quits the standalone app and hands its background process back to the desktop, which reloads open windows of that app
- The installer prints the right CLI path (`~/.local/bin/nonladesk`)

## [0.5.5] - 2026-11-26

### Changed
- Updates are checked every 10 minutes (was every 6 hours), plus once 15 seconds after launch

## [0.5.4] - 2026-11-26

### Changed
- The top bar shows only the name, lined up with the window buttons
- App names on the desktop are at most twice the icon wide and go to a second line when longer (cut after two lines), and the icons sit closer to the left edge

### Fixed
- The window buttons sat at a different height in a running app than in a fresh one, because macOS reset their custom position after the window was hidden and shown. They now use the default position

## [0.5.3] - 2026-11-26

### Changed
- New app icon: the brand orange with a white hat and infinity sign, raised like other macOS icons (margin, soft shadow, gloss)

## [0.5.2] - 2026-11-26

### Added
- A "Nonla Desk" icon on the desktop (and Nonla Desk ▸ About Nonla Desk) opens a page with the version, update check, how to build mini apps with your agent and the shortcuts. A red dot on the icon means an update is available
- File ▸ Import Mini App… (⌘O) in the menu bar

### Changed
- The top bar has no background, search input or import button: ⌘K still searches, import moved to the File menu
- Menu bar panel: the desktop wallpaper edge to edge with desktop-style icons and a glass edge, panels of mini apps fill it without padding, and an empty panel shows the clock
- New logo (hat with an infinity sign) and menu bar icon
- When the window is closed the Dock icon goes away and only the menu bar icon stays, like Apple Passwords. Opening the window brings it back

### Fixed
- 0.5.0 did not open (the app mistook itself for the CLI) and was withdrawn; the app binary is `nonla-desk` again and `nonladesk` is only the CLI link
- Debug builds no longer defer to an installed Nonla Desk, so `bun dev` runs next to it

## [0.5.1] - 2026-11-26

### Fixed
- 0.5.0 did not open: the app binary was renamed to `nonladesk` too, so it mistook itself for the CLI and exited. The app binary is `nonla-desk` again; `nonladesk` is only the CLI link

## [0.5.0] - 2026-11-26

### Added
- The top bar shows the running version. It turns into "Update to vX" when a newer release is found; click it (or the version) to check for updates and install

### Changed
- **Breaking:** the CLI is now `nonladesk` instead of `nonla`, and so are the binary and the socket (`~/.nonla-desk/nonladesk.sock`, `NONLADESK_SOCKET`). `~/.local/bin/nonladesk` replaces the old link and `nonla` is removed on launch. Update any agent instructions or scripts that call `nonla`; the plugin is updated to match
- The CLI is now `nonladesk` instead of `nonla` (`~/.local/bin/nonladesk`; the old `nonla` link is removed on launch). Update any agent instructions or scripts that call `nonla`

## [0.4.1] - 2026-11-26

### Changed
- Like Apple Passwords, Nonla Desk and native apps with a menu bar panel drop their Dock icon while their window is closed and only keep the menu bar icon; opening the window from the menu bar brings the Dock icon back

## [0.4.0] - 2026-11-25

### Added
- Install a mini app as its own macOS app: right-click its icon → Install as Native App, or `nonla install <app>` (`~/Applications/Nonla Apps`). It has its own Dock icon, window and menu bar icon with the app's panel, and runs without the desktop open
- Native apps show a badge on the desktop and open from there (icon, ⌘K, `nonla open`); Remove Native App or `nonla uninstall` takes them back into the desktop
- Mini app frontends and panels can `import` any npm package or https URL (antd, dayjs, …) and CSS files; React is shared with the desktop and the first run pins the version it resolved so later runs use the cache. See "Libraries" in `nonla guide`
- `export default function` is accepted next to `module.exports`

### Changed
- `ctx.ui` (devnonla-ui) is optional: it still works for existing apps, but the guide and the `nonla create` starter no longer use it
- Requires Rust 1.89 or newer to build

## [0.3.0] - 2026-11-24

### Changed
- Rebuilt on Tauri 2 with a Rust core instead of Electron: a smaller, faster app with the same mini apps
- Agents manage mini apps with the `nonla` CLI instead of MCP (`nonla guide`, `create`, `check`, `reload`, `enable`, `logs`, `open`, …); nothing to sign in to
- Mini app backends run on Bun, or Node.js when Bun is missing; the installer sets up Bun and links `~/.local/bin/nonla`
- Data moved to `~/.nonla-desk/` (the Electron database is migrated on first launch)
- New desktop: rice-field sunset wallpaper, a clock, macOS-style icons and labels, and a top bar with search (⌘K) and import
- Several mini apps can be open at once: macOS-style windows you can move, resize and zoom, which reopen where you left them
- Details window (right-click → Details) is read-only: code with highlighting, live logs, and the app's settings
- Mini app icons are agent-drawn SVGs (`--icon-file icon.svg`); the existing apps got a matching set
- System Monitor redesign: gauges, activity chart, per-core load, and correct memory and disk numbers on macOS
- Faster start and app opening: lazy-loaded chunks (initial JS down from 1.8 MB to 0.37 MB) and one shared event bus

### Added
- In-app updates from GitHub releases (signed), with Check for Updates… in the menu bar
- `nonla-desk` Claude Code plugin skill (`/plugin marketplace add devnonla/nonla-desk`)
- `ctx.ui.Icon` for mini apps (devnonla-ui glyphs)

### Removed
- MCP server, the in-app Agent chat with LLM providers, the Settings window, and the in-app code editor
- `ctx.icons` (the lucide icon pack): use `ctx.ui.Icon` or draw an inline SVG; `nonla check` flags old usage
- Screen capture sources for mini apps (`ctx.media.getDesktopSources` returns `[]`)

## [0.2.2] - 2026-09-09

### Added
- Mini apps reload live when MCP or the editor creates, updates, deletes, or disables them
- “Updating app” overlay (and a dock spinner) while an open app is disabled during those changes

### Changed
- App logo and menu-bar tray icon: nón lá plus a terminal prompt mark
- Tray Quick Tools list is denser: icon and name only, no description rows

## [0.2.1] - 2026-09-08

### Added
- MCP connect card on an empty desktop, with steps for Cursor, Claude Code, or Antigravity
- `scripts/install.sh` so the README curl installer works

### Changed
- Sample Quick Note is no longer seeded on first launch; the connect card stays until a mini app exists

### Fixed
- GitHub Actions `nullglob` so macOS release assets are uploaded correctly

### Upgrade notes
- Fresh installs show the connect card instead of Quick Note. Existing mini apps are unchanged.

[0.2.2]: https://github.com/devnonla/nonla-desk/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/devnonla/nonla-desk/compare/v0.2.0...v0.2.1
