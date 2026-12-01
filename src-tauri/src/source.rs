//! Installing mini apps from git: one repo is one app. The repo root holds the
//! zip layout (`manifest.json`, `frontend/index.jsx`, `backend/index.js`,
//! `panel/index.jsx`, `icon.svg`) plus an optional `README.md` and
//! `CHANGELOG.md`; any other file (`.git`, `LICENSE`, screenshots) is ignored.
//!
//! Clones are temporary. An installed app remembers its repo and commit
//! (`mini_apps.source`, `source_commit`) so `outdated`, `diff` and
//! `import <app>` find newer versions. Pure data layer: git and files, no events.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{json, Value};

use crate::miniapp::{self, Bundle, ImportResult, MiniApp};

fn git(dir: Option<&Path>, args: &[&str]) -> Result<String, String> {
    let bin = if Path::new("/usr/bin/git").exists() {
        "/usr/bin/git"
    } else {
        "git"
    };
    let mut cmd = Command::new(bin);
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    // Never wait for a password prompt: the app has no terminal.
    let out = cmd
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(format!(
            "git {} failed: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// The clone URL when `s` names a git repo: `user/repo` (GitHub),
/// `github.com/user/repo`, or a URL (`https://`, `git@`, `ssh://`, `file://`).
/// None for anything else, such as an app id.
pub fn git_url(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('/');
    if ["https://", "http://", "ssh://", "git://", "file://", "git@"]
        .iter()
        .any(|p| s.starts_with(p))
    {
        return Some(s.to_string());
    }
    let part = |p: &str| {
        !p.is_empty()
            && !p.starts_with('.')
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    let segs: Vec<&str> = s.split('/').collect();
    match segs.as_slice() {
        [user, repo] if part(user) && part(repo) => {
            Some(format!("https://github.com/{user}/{repo}.git"))
        }
        [host, user, repo] if host.contains('.') && part(user) && part(repo) => {
            Some(format!("https://{host}/{user}/{repo}.git"))
        }
        _ => None,
    }
}

/// A URL without its scheme, `git@` or `.git`: `git@github.com:Me/App.git` → `github.com/Me/App`.
fn bare(url: &str) -> String {
    let s = url.trim();
    let s = ["https://", "http://", "ssh://", "git://"]
        .iter()
        .find_map(|p| s.strip_prefix(p))
        .unwrap_or(s);
    let s = match s.strip_prefix("git@") {
        Some(rest) if !rest.contains('/') || rest.find(':') < rest.find('/') => {
            rest.replacen(':', "/", 1)
        }
        Some(rest) => rest.to_string(),
        None => s.to_string(),
    };
    s.trim_end_matches('/').trim_end_matches(".git").to_string()
}

/// One spelling per repo, to tell whether two URLs are the same:
/// `https://github.com/u/r.git` and `git@github.com:u/r` both give `github.com/u/r`.
pub fn canonical(url: &str) -> String {
    bare(url).to_lowercase()
}

/// `github.com/user/repo` → `user/repo`, for labels.
pub fn short(url: &str) -> String {
    let b = bare(url);
    match b.get(..11) {
        Some(host) if host.eq_ignore_ascii_case("github.com/") => b[11..].to_string(),
        _ => b,
    }
}

/// Every mini app repo is named `nonladesk-<something>`, so a repo can be told
/// apart from any other at a glance and nothing else gets cloned by mistake.
pub const REPO_PREFIX: &str = "nonladesk-";

/// The repo's name: the last part of its URL, without `.git`.
fn repo_name(url: &str) -> String {
    bare(url)
        .rsplit(['/', ':'])
        .next()
        .unwrap_or("")
        .to_string()
}

fn check_repo_name(url: &str) -> Result<(), String> {
    let name = repo_name(url);
    match name.strip_prefix(REPO_PREFIX) {
        Some(rest) if !rest.is_empty() => Ok(()),
        _ => Err(format!(
            "\"{name}\" is not a mini app repo: its name must start with \"{REPO_PREFIX}\" \
             (e.g. me/{REPO_PREFIX}color-picker; the app id inside does not change)"
        )),
    }
}

/// A temporary clone, removed when dropped.
struct TempDir {
    dir: PathBuf,
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn scratch(prefix: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    std::env::temp_dir().join(format!("nonladesk-{prefix}-{}-{nanos}", std::process::id()))
}

/// Where `show` leaves an app for the agent to read: `$TMPDIR/nonladesk-review/<id>`.
fn review_dir(id: &str) -> PathBuf {
    std::env::temp_dir().join("nonladesk-review").join(id)
}

/// A repo's latest commit, read and checked as an app.
struct Fetched {
    url: String,
    commit: String,
    bundle: Bundle,
    _clone: TempDir,
}

fn fetch(url: &str) -> Result<Fetched, String> {
    check_repo_name(url)?;
    let clone = TempDir {
        dir: scratch("clone"),
    };
    git(
        None,
        &[
            "clone",
            "--depth",
            "1",
            "--quiet",
            url,
            &clone.dir.to_string_lossy(),
        ],
    )?;
    let commit = git(Some(&clone.dir), &["rev-parse", "HEAD"])?;
    if !clone.dir.join("manifest.json").is_file() {
        return Err(format!(
            "{} has no manifest.json at its root; a mini app repo holds one app, in the zip layout",
            short(url)
        ));
    }
    let bundle = miniapp::bundle_from_dir(&clone.dir)?;
    bundle.validate()?;
    Ok(Fetched {
        url: url.to_string(),
        commit,
        bundle,
        _clone: clone,
    })
}

/// A repo, or an installed app that came from one (its repo).
fn resolve(reference: &str) -> Result<(String, Option<MiniApp>), String> {
    if let Some(url) = git_url(reference) {
        return Ok((url, None));
    }
    let app = miniapp::resolve(reference).map_err(|_| {
        format!(
            "\"{reference}\" is not a git repo (user/repo or a URL), a file or folder, \
             or an installed app"
        )
    })?;
    match app.source.clone() {
        Some(url) => Ok((url, Some(app))),
        None => Err(format!(
            "\"{}\" was not installed from git, so it has nothing to update from",
            app.name
        )),
    }
}

fn same_source(app: &MiniApp, url: &str) -> bool {
    app.source
        .as_deref()
        .is_some_and(|s| canonical(s) == canonical(url))
}

/// Everything needed to review an app before installing it: the checks of
/// `Bundle::inspect`, plus the repo and commit. With `keep`, the files stay in
/// `dir` for an agent to read (`nonladesk show`); the Import window does not need them.
pub fn inspect(reference: &str, keep: bool) -> Result<Value, String> {
    let (url, _) = resolve(reference)?;
    let f = fetch(&url)?;
    let mut v = f.bundle.inspect()?;
    v["source"] = json!(f.url);
    v["commit"] = json!(f.commit);
    if let Some(existing) = miniapp::find_by_slug(&miniapp_id(&v))? {
        v["existing"]["sameSource"] = json!(same_source(&existing, &f.url));
    }
    if keep {
        let dir = review_dir(&miniapp_id(&v));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        f.bundle.write_to(&dir)?;
        v["dir"] = json!(dir);
    }
    Ok(v)
}

fn miniapp_id(v: &Value) -> String {
    v["id"].as_str().unwrap_or_default().to_string()
}

/// Install an app from its repo, or update it. A new app lands disabled; an
/// update keeps its state. `commit`, when given, must still be the repo's
/// latest one, so what gets installed is what was reviewed. An app with the
/// same id that came from somewhere else is never overwritten unless `force`.
pub fn install(reference: &str, commit: Option<&str>, force: bool) -> Result<ImportResult, String> {
    let (url, _) = resolve(reference)?;
    let f = fetch(&url)?;
    if let Some(want) = commit.filter(|c| !c.is_empty()) {
        if !f.commit.starts_with(want) {
            return Err(format!(
                "{} changed since the review: it is now at {} (reviewed {want}). Review it again.",
                short(&url),
                &f.commit[..f.commit.len().min(7)]
            ));
        }
    }
    let id = f.bundle.slug()?;
    if let Some(existing) = miniapp::find_by_slug(&id)? {
        if !same_source(&existing, &url) && !force {
            let from = existing
                .source
                .as_deref()
                .map(|s| format!("from {}", short(s)))
                .unwrap_or_else(|| "locally".into());
            return Err(format!(
                "A mini app with the id \"{id}\" (\"{}\") already exists, installed {from}. \
                 Delete it, or pass --force to overwrite it.",
                existing.name
            ));
        }
    }
    let mut result = miniapp::import_bundle(f.bundle, true)?;
    miniapp::set_source(&result.app.id, Some((&f.url, &f.commit)))?;
    result.app.source = Some(f.url.clone());
    result.app.source_commit = Some(f.commit.clone());
    Ok(result)
}

/// Installed apps whose repo has a newer version. `git ls-remote` first, so an
/// app whose repo has no new commit costs no clone.
pub fn outdated() -> Result<Value, String> {
    let mut apps = Vec::new();
    let mut errors = Vec::new();
    for app in miniapp::list()? {
        let Some(url) = app.source.clone() else {
            continue;
        };
        let head = git(None, &["ls-remote", &url, "HEAD"])
            .map(|out| out.split_whitespace().next().unwrap_or("").to_string());
        match head {
            Ok(h) if Some(h.as_str()) == app.source_commit.as_deref() => continue,
            Ok(_) => {}
            Err(e) => {
                errors.push(json!({ "id": app.slug, "source": url, "error": e }));
                continue;
            }
        }
        match fetch(&url) {
            Ok(f) if miniapp::version_newer(f.bundle.version(), &app.version) => apps.push(json!({
                "id": app.slug,
                "name": app.name,
                "installed": app.version,
                "latest": f.bundle.version(),
                "source": url,
                "commit": f.commit,
                "changes": miniapp::changes_since(f.bundle.changelog(), &app.version),
            })),
            Ok(_) => {}
            Err(e) => errors.push(json!({ "id": app.slug, "source": url, "error": e })),
        }
    }
    Ok(json!({ "apps": apps, "errors": errors }))
}

/// What changed between an installed app and its repo's latest commit: the
/// new CHANGELOG entries and a unified diff. The new files stay in `dir` to read.
pub fn diff(reference: &str) -> Result<Value, String> {
    let (url, app) = resolve(reference)?;
    let app = app.ok_or("Give an installed app: `nonladesk diff <app>`")?;
    let f = fetch(&url)?;
    let dir = review_dir(&app.slug);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    f.bundle.write_to(&dir)?;
    let out = Command::new("/usr/bin/diff")
        .args(["-ruN", "--exclude=.DS_Store"])
        .arg(crate::paths::app_dir(&app.id))
        .arg(&dir)
        .output()
        .map_err(|e| format!("cannot run diff: {e}"))?;
    // diff exits 0 when equal, 1 when different, 2 on trouble.
    if out.status.code() == Some(2) {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(json!({
        "id": app.slug,
        "name": app.name,
        "source": url,
        "installed": app.version,
        "installedCommit": app.source_commit,
        "latest": f.bundle.version(),
        "commit": f.commit,
        "changes": miniapp::changes_since(f.bundle.changelog(), &app.version),
        "dir": dir,
        "diff": String::from_utf8_lossy(&out.stdout),
    }))
}

// ─── Publishing: `nonladesk validate` ────────────────────────────────────────

/// What `nonladesk validate` finds in an app repo before it is pushed: `errors`
/// make `show`/`import` refuse it; `warnings` are worth fixing but do not block.
/// Runs in the CLI, without the app (no database): the JSX syntax check is separate.
pub fn lint(dir: &Path) -> Value {
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    // The repo's name, from its `origin` remote.
    let origin = git(Some(dir), &["remote", "get-url", "origin"]).ok();
    let folder = fs::canonicalize(dir)
        .ok()
        .and_then(|d| d.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_default();
    match &origin {
        Some(url) => {
            if let Err(e) = check_repo_name(url) {
                errors.push(e);
            }
        }
        None => warnings.push(format!(
            "No git remote \"origin\" yet. Publish it as a repo whose name starts with \
             \"{REPO_PREFIX}\"{}.",
            if folder.starts_with(REPO_PREFIX) {
                format!(" (e.g. {folder})")
            } else {
                String::new()
            }
        )),
    }

    let bundle = match miniapp::bundle_from_dir(dir) {
        Ok(b) => b,
        Err(e) => {
            errors.push(e);
            return json!({ "dir": dir, "origin": origin, "errors": errors, "warnings": warnings });
        }
    };
    if let Err(e) = bundle.validate() {
        errors.push(e);
    }
    if let Some(id) = bundle
        .manifest()
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| id.starts_with(REPO_PREFIX))
    {
        warnings.push(format!(
            "The app id \"{id}\" starts with \"{REPO_PREFIX}\": only the repo name needs that; \
             the id can be \"{}\"",
            &id[REPO_PREFIX.len()..]
        ));
    }
    if bundle.manifest().get("id").is_none() {
        errors.push(
            "manifest.json has no \"id\": set it (e.g. \"color-picker\"), it is how updates find the app"
                .into(),
        );
    }

    // Files that would not be installed.
    for legacy in ["frontend.js", "backend.js", "panel.js"] {
        if dir.join(legacy).is_file() {
            warnings.push(format!(
                "{legacy} is the pre-0.6 layout: move it to {}",
                match legacy {
                    "frontend.js" => "frontend/index.jsx",
                    "backend.js" => "backend/index.js",
                    _ => "panel/index.jsx",
                }
            ));
        }
    }
    let mut stray = Vec::new();
    stray_code(dir, dir, &mut stray);
    if !stray.is_empty() {
        stray.sort();
        warnings.push(format!(
            "Not installed (only the layout's files are): {}. A mini app is one file per part; \
             bundle or inline these, or load libraries with `import` from esm.sh.",
            stray.join(", ")
        ));
    }

    // README and CHANGELOG.
    let version = bundle.version().to_string();
    if bundle.readme().trim().is_empty() {
        warnings.push(
            "No README.md: say what the app does, what it needs (config keys, files, network \
             hosts) and how to use it."
                .into(),
        );
    }
    if bundle.changelog().trim().is_empty() {
        warnings.push(format!(
            "No CHANGELOG.md: add a \"## {version}\" entry so people see what changed when they update."
        ));
    } else if !has_changelog_entry(bundle.changelog(), &version) {
        warnings.push(format!(
            "CHANGELOG.md has no \"## {version}\" entry for the manifest's version."
        ));
    }

    // What people are told to avoid before sharing.
    for (path, code) in bundle.code() {
        for (line_no, line) in code.lines().enumerate() {
            let at = format!("{path}:{}", line_no + 1);
            if let Some(spec) = unpinned_import(line) {
                warnings.push(format!(
                    "{at}: `import` of \"{spec}\" has no pinned version (e.g. {spec}@1.2.3); \
                     the code people reviewed could change under them"
                ));
            }
            if let Some(what) = secret_in(line) {
                warnings.push(format!("{at}: looks like {what}; never publish one"));
            }
        }
    }

    // What gets installed is what is pushed.
    if origin.is_some() {
        if let Ok(st) = git(Some(dir), &["status", "--porcelain"]) {
            if !st.is_empty() {
                warnings.push(
                    "Uncommitted changes: people install the last pushed commit, not this folder."
                        .into(),
                );
            }
        }
    }

    json!({
        "dir": dir,
        "origin": origin,
        "id": bundle.slug().ok(),
        "name": bundle.name().ok(),
        "version": version,
        "files": bundle.files().iter().map(|(p, n)| json!({ "path": p, "bytes": n })).collect::<Vec<_>>(),
        "code": bundle.code().iter().map(|(p, c)| json!({ "path": p, "text": c })).collect::<Vec<_>>(),
        "errors": errors,
        "warnings": warnings,
    })
}

/// Code files outside the layout (skipping dot folders and node_modules).
fn stray_code(root: &Path, dir: &Path, out: &mut Vec<String>) {
    const LAYOUT: [&str; 3] = ["frontend/index.jsx", "backend/index.js", "panel/index.jsx"];
    const LEGACY: [&str; 3] = ["frontend.js", "backend.js", "panel.js"];
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        let path = e.path();
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            stray_code(root, &path, out);
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string();
        let code = [".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".css"]
            .iter()
            .any(|x| name.ends_with(x));
        if code && !LAYOUT.contains(&rel.as_str()) && !LEGACY.contains(&rel.as_str()) {
            out.push(rel);
        }
    }
}

fn has_changelog_entry(changelog: &str, version: &str) -> bool {
    changelog.lines().any(|l| {
        l.strip_prefix("## ").is_some_and(|h| {
            h.split(|c: char| c.is_whitespace() || matches!(c, '[' | ']' | '(' | ')'))
                .any(|w| w.trim_start_matches('v') == version)
        })
    })
}

/// The package of an `import … from 'pkg'` with no version, if any. React comes
/// from the desktop (import map), so it is never pinned.
fn unpinned_import(line: &str) -> Option<String> {
    let t = line.trim_start();
    if !t.starts_with("import ") && !t.starts_with("import{") {
        return None;
    }
    let spec = t
        .rsplit_once(" from ")
        .map(|(_, s)| s)
        .or_else(|| t.strip_prefix("import "))?
        .trim()
        .trim_end_matches(';')
        .trim_matches(|c| c == '\'' || c == '"');
    if spec.starts_with(['.', '/']) || spec.contains("://") || spec.is_empty() {
        return None;
    }
    // `@scope/pkg@1.2.3/sub` or `pkg@1.2.3/sub`: the name is before the second `@`.
    let (name, pinned) = match spec.strip_prefix('@') {
        Some(rest) => (
            format!("@{}", rest.split(['@']).next().unwrap_or("")),
            rest.contains('@'),
        ),
        None => (
            spec.split(['@', '/']).next().unwrap_or("").to_string(),
            spec.split('/').next().unwrap_or("").contains('@'),
        ),
    };
    let base = name
        .split('/')
        .take(if name.starts_with('@') { 2 } else { 1 });
    let base = base.collect::<Vec<_>>().join("/");
    if pinned || base == "react" || base == "react-dom" {
        None
    } else {
        Some(base)
    }
}

/// A token, key or personal path on this line, by its well-known shape.
fn secret_in(line: &str) -> Option<&'static str> {
    use std::sync::LazyLock;
    static PATTERNS: LazyLock<Vec<(regex::Regex, &'static str)>> = LazyLock::new(|| {
        [
            (r"-----BEGIN [A-Z ]*PRIVATE KEY-----", "a private key"),
            (r"\bAKIA[0-9A-Z]{16}\b", "an AWS access key"),
            (r"\bgh[pousr]_[A-Za-z0-9]{30,}", "a GitHub token"),
            (r"\bsk-(ant-|proj-)?[A-Za-z0-9_-]{20,}", "an API key (sk-…)"),
            (r"\bxox[baprs]-[A-Za-z0-9-]{10,}", "a Slack token"),
            (r"\bAIza[0-9A-Za-z_-]{35}\b", "a Google API key"),
            (
                r"/Users/[A-Za-z0-9._-]+/",
                "a path inside someone's home folder",
            ),
        ]
        .into_iter()
        .map(|(p, what)| (regex::Regex::new(p).unwrap(), what))
        .collect()
    });
    PATTERNS
        .iter()
        .find(|(re, _)| re.is_match(line))
        .map(|(_, what)| *what)
}

/// 0.6 kept marketplace clones in `~/.nonla-desk/markets`; nothing reads them now.
/// Only release builds remove it, since a debug build shares the folder with them.
pub fn remove_legacy_markets() {
    if !crate::paths::IS_DEV {
        let _ = fs::remove_dir_all(crate::paths::root_dir().join("markets"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_urls() {
        assert_eq!(
            git_url("me/color-picker").as_deref(),
            Some("https://github.com/me/color-picker.git")
        );
        assert_eq!(
            git_url("gitlab.com/me/app").as_deref(),
            Some("https://gitlab.com/me/app.git")
        );
        assert_eq!(
            git_url("git@github.com:me/a.git").as_deref(),
            Some("git@github.com:me/a.git")
        );
        assert_eq!(git_url("color-picker"), None);
        assert_eq!(git_url("Color Picker"), None);
        assert_eq!(git_url("../x"), None);
    }

    #[test]
    fn repo_names_need_the_prefix() {
        for ok in [
            "https://github.com/me/nonladesk-color-picker.git",
            "git@github.com:me/nonladesk-a.git",
            "file:///tmp/x/nonladesk-a",
        ] {
            assert!(check_repo_name(ok).is_ok(), "{ok}");
        }
        for bad in [
            "https://github.com/me/color-picker.git",
            "https://github.com/me/nonladesk-.git",
            "git@github.com:me/nonladesk",
            "https://github.com/nonladesk-me/app",
        ] {
            assert!(check_repo_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn finds_unpinned_imports() {
        for (line, want) in [
            ("import { Button } from 'antd'", Some("antd")),
            ("import dayjs from \"dayjs/plugin/utc\"", Some("dayjs")),
            (
                "import x from '@mui/material/Button'",
                Some("@mui/material"),
            ),
            ("import { Button } from 'antd@5.12.0'", None),
            ("import x from '@mui/material@5.15.0/Button'", None),
            ("import React, { useState } from 'react'", None),
            ("import x from 'https://esm.sh/antd@5'", None),
            ("import './local.js'", None),
            ("const a = 'import x from y'", None),
        ] {
            assert_eq!(unpinned_import(line).as_deref(), want, "{line}");
        }
    }

    #[test]
    fn finds_secrets() {
        assert!(secret_in("const k = 'ghp_abcdefghijklmnopqrstuvwxyz0123456789'").is_some());
        assert!(secret_in("open('/Users/alice/Documents/x')").is_some());
        assert!(secret_in("const home = ctx.homePath").is_none());
        assert!(has_changelog_entry("## [1.2.0] - 2026-01-01", "1.2.0"));
        assert!(!has_changelog_entry("## 1.2.0", "1.2"));
    }

    #[test]
    fn lints_a_folder() {
        let dir = std::env::temp_dir().join(format!("nonladesk-lint-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("frontend")).unwrap();
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::write(
            dir.join("manifest.json"),
            r#"{"id":"a","name":"A","version":"1.1.0"}"#,
        )
        .unwrap();
        fs::write(
            dir.join("frontend/index.jsx"),
            "import { Button } from 'antd'\n",
        )
        .unwrap();
        fs::write(dir.join("src/util.js"), "x").unwrap();
        fs::write(dir.join("CHANGELOG.md"), "## 1.0.0\n").unwrap();
        let v = lint(&dir);
        let warnings = v["warnings"].to_string();
        assert_eq!(v["errors"], json!([]));
        for want in ["origin", "src/util.js", "README.md", "## 1.1.0", "antd"] {
            assert!(warnings.contains(want), "{want}: {warnings}");
        }
        fs::write(
            dir.join("manifest.json"),
            r#"{"id":"nonladesk-a","name":"A","version":"1.1.0"}"#,
        )
        .unwrap();
        assert!(lint(&dir)["warnings"]
            .to_string()
            .contains("only the repo name needs that"));
        fs::write(dir.join("manifest.json"), r#"{"name":"A","version":"1"}"#).unwrap();
        assert!(lint(&dir)["errors"].as_array().unwrap().len() >= 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn canonical_urls() {
        for u in [
            "https://github.com/Me/App.git",
            "git@github.com:me/app.git",
            "https://github.com/me/app/",
            "ssh://git@github.com/me/app",
        ] {
            assert_eq!(canonical(u), "github.com/me/app", "{u}");
        }
        assert_eq!(short("https://github.com/me/app.git"), "me/app");
        assert_eq!(short("git@github.com:Me/App.git"), "Me/App");
        assert_eq!(short("file:///tmp/Repo"), "file:///tmp/Repo");
    }
}
