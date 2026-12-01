# Sharing mini apps

Nonla Desk only installs. Two sources: a **zip** someone sends once, or a **git repo** (one repo is one app) that gets updates. Whatever the source, review before installing (review guide).

## Id and version

Every app has a unique **id** (lowercase letters, digits, single hyphens, e.g. `color-picker`), made from its name on `create` or set with `--id`. It never changes; the name can. `version` must look like `1.2.3`; raise it when the code changes (`nonladesk update <app> --version 1.1.0`), since a higher version is how an update is recognised.

## The app's files

A zip, a folder and a repo all hold the same layout (a zip may put it inside one top folder):

```
manifest.json         {"id","name","version","description","icon","category","config"?}
frontend/index.jsx    backend/index.js    panel/index.jsx    icon.svg
README.md             CHANGELOG.md        (optional, recommended)
```

- `version` is required. Limits: each file 2 MB, all of them together 10 MB.
- A zip holds only these files: anything else is rejected. In a repo other files (`.git`, `LICENSE`, screenshots) are ignored and never installed.
- `README.md`: what the app does, what it needs (config keys, permissions, network hosts), how to use it. Shown before installing and in the app's details.
- `CHANGELOG.md`: one `## 1.2.0` heading per version, newest first (`## [1.2.0] - 2026-11-02` works too). When someone updates, they see the entries newer than the version they have.
- Both are text people read; they never run. To add them to an app you made, write them into its folder (`nonladesk path <app>`).

## Zip

```bash
nonladesk export color-picker              # writes color-picker.zip (or -o path), README and CHANGELOG included
nonladesk import color-picker.zip          # after the review; installs disabled
```

`import` creates the app **disabled**. An app with the same id is never overwritten unless you pass `--force`. A zip has no source, so there are no updates.

## Git repo

One repo is one app, with the layout above at its root. To publish an app: export it, unzip it into the repo, run `nonladesk validate`, commit, push. For every update, raise `version`, add a `CHANGELOG.md` entry, validate, push.

`nonladesk validate [folder]` (default: the current folder) checks a repo before you push it. Exit code 0 means ready, 2 means something must be fixed.

- **Errors (✗):** the repo name (from `origin`) does not start with `nonladesk-`, the manifest is invalid or has no `id`, a file is too large, the icon is unsafe, or the JSX does not compile. The JSX check needs Nonla Desk running; without it that step is skipped and said so.
- **Warnings (!):** no `README.md`, no `CHANGELOG.md` entry for the manifest's version, code files outside the layout (they are not installed), unpinned `import`s, things that look like tokens, keys or paths in a home folder, and uncommitted changes.

The **GitHub repo's name** must start with `nonladesk-` (e.g. `me/nonladesk-color-picker`); Nonla Desk refuses any other repo before cloning it. This is about the repo name only: the app's id in `manifest.json` stays as it is, without the prefix (`color-picker`). Add the GitHub topic `nonladesk-app` so people can find it.

| Do | Command |
|---|---|
| Check your own repo before pushing it | `nonladesk validate [folder]` |
| Fetch and check without installing (prints a folder to review) | `nonladesk show <user/nonladesk-app>` |
| Install, after the review | `nonladesk import <user/nonladesk-app> --commit <commit from show>` |
| Which installed apps have a newer version | `nonladesk outdated` |
| What changed in one app (new CHANGELOG entries and the diff) | `nonladesk diff <app>` |
| Update one app, after reviewing the diff | `nonladesk import <app> --commit <commit from diff>` |

`<user/nonladesk-app>` is GitHub; any git URL works (`https://gitlab.com/me/nonladesk-app.git`, `git@github.com:me/nonladesk-app.git`). Nonla Desk clones it into a temporary folder and keeps nothing but the app. `--commit` makes sure what gets installed is what you reviewed: if the repo has moved on, `import` refuses.

An installed app remembers its repo and commit, so `outdated`, `diff` and `import <app>` find it. It only updates from that same repo; an app with the same id from elsewhere needs `--force`. Importing a zip or a folder over it makes it a local app again.

Before publishing: no secrets (keys, tokens, personal paths) in the code or config defaults, and pinned `import` versions (`antd@5.12.0`).
