//! `nonladesk` command-line client. Same binary as the app: when it is invoked as
//! `nonladesk` (symlink) or with arguments, it runs this instead of opening a window,
//! and sends commands to the running app over the Unix socket in `server.rs`.

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use clap::{Parser, Subcommand};
use serde_json::{json, Map, Value};

use crate::paths;

const GUIDE_DEVELOP: &str =
    include_str!("../../plugins/nonla-desk/skills/nonla-desk/references/develop.md");
const GUIDE_ICON: &str =
    include_str!("../../plugins/nonla-desk/skills/nonla-desk/references/icon.md");
const GUIDE_SHARE: &str =
    include_str!("../../plugins/nonla-desk/skills/nonla-share/references/share.md");
const GUIDE_REVIEW: &str =
    include_str!("../../plugins/nonla-desk/skills/nonla-share/references/review.md");
const GUIDE_WALLPAPER: &str =
    include_str!("../../plugins/nonla-desk/skills/nonla-desk/references/wallpaper.md");

#[derive(Parser)]
#[command(
    name = "nonladesk",
    bin_name = "nonladesk",
    version,
    about = "Manage Nonla Desk mini apps from the terminal",
    long_about = "Manage Nonla Desk mini apps from the terminal.\n\n\
        Commands talk to the running Nonla Desk app (it is started if needed).\n\
        <APP> is an app id or name. Run `nonladesk guide` before writing mini app code."
)]
struct Cli {
    /// Print raw JSON instead of text
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List mini apps
    #[command(alias = "ls")]
    List,
    /// Show an app's details and file paths
    Get {
        app: String,
        /// Print one file's source: frontend, backend or panel
        #[arg(long)]
        file: Option<String>,
    },
    /// Print the app's directory, or one file's path
    Path {
        app: String,
        /// frontend, backend, panel or icon
        file: Option<String>,
    },
    /// Create a new mini app (created disabled)
    Create {
        name: String,
        /// Unique id, lowercase with hyphens (default: derived from the name), e.g. color-picker
        #[arg(long)]
        id: Option<String>,
        /// Frontend source file (.jsx). A starter component is used if omitted.
        #[arg(long)]
        frontend: Option<PathBuf>,
        /// Backend source file (.js)
        #[arg(long)]
        backend: Option<PathBuf>,
        /// Tray panel source file (.jsx)
        #[arg(long)]
        panel: Option<PathBuf>,
        #[arg(long)]
        description: Option<String>,
        /// Icon name (e.g. Key) or an inline <svg …>…</svg>
        #[arg(long)]
        icon: Option<String>,
        /// SVG icon file (see the guide's Icon section)
        #[arg(long)]
        icon_file: Option<PathBuf>,
        #[arg(long)]
        category: Option<String>,
        #[arg(long = "version")]
        version: Option<String>,
        /// Check the code, then enable the app if the check passes
        #[arg(long)]
        enable: bool,
    },
    /// Replace one file of an app with FILE, or stdin when FILE is "-" or omitted
    Write {
        app: String,
        /// frontend, backend or panel
        file: String,
        source: Option<PathBuf>,
    },
    /// Change name, description, icon, category or version
    Update {
        app: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        description: Option<String>,
        /// Icon name (e.g. Key) or an inline <svg …>…</svg>; "" removes an SVG icon
        #[arg(long)]
        icon: Option<String>,
        /// SVG icon file
        #[arg(long)]
        icon_file: Option<PathBuf>,
        #[arg(long)]
        category: Option<String>,
        #[arg(long = "version")]
        version: Option<String>,
    },
    /// Transpile and syntax-check an app, or files that are not saved yet
    Check {
        app: Option<String>,
        #[arg(long)]
        frontend: Option<PathBuf>,
        #[arg(long)]
        backend: Option<PathBuf>,
        #[arg(long)]
        panel: Option<PathBuf>,
        /// SVG icon file
        #[arg(long)]
        icon_file: Option<PathBuf>,
    },
    /// Re-read files from disk, restart the backend, refresh open windows
    Reload { app: String },
    /// Enable an app (starts its backend)
    Enable { app: String },
    /// Disable an app (stops its backend)
    Disable { app: String },
    /// Delete an app, its files and its data
    #[command(alias = "rm")]
    Delete {
        app: String,
        /// Required: confirms the deletion
        #[arg(long)]
        yes: bool,
    },
    /// Recent backend logs (ctx.log, stdout/stderr, crashes)
    Logs {
        app: String,
        /// Number of lines
        #[arg(short = 'n', long, default_value_t = 100)]
        lines: u64,
    },
    /// Show Nonla Desk, optionally with an app open
    Open { app: Option<String> },
    /// Install an app as its own macOS app (~/Applications/Nonla Apps) with its own Dock icon
    Install {
        app: String,
        /// Launch it after installing
        #[arg(long)]
        open: bool,
    },
    /// Remove an app's standalone macOS app (the mini app itself stays)
    Uninstall { app: String },
    /// Import a mini app: a .zip, a folder, a git repo (user/nonladesk-<name> or a URL; one repo
    /// is one app), or an installed app to update it from its repo. New apps stay disabled.
    Import {
        /// .zip, folder, user/repo, git URL, or an installed app
        source: String,
        /// Only install this commit (from `show`): fails if the repo has moved on since the review
        #[arg(long)]
        commit: Option<String>,
        /// Overwrite an existing app with the same id that came from elsewhere
        #[arg(long)]
        force: bool,
    },
    /// Fetch a git repo's app without installing it: checks, files, and a folder to review
    Show {
        /// user/repo, git URL, or an installed app (its repo's latest version)
        source: String,
    },
    /// Installed apps whose git repo has a newer version
    Outdated,
    /// Check an app repo before pushing it: name, layout, manifest, README/CHANGELOG,
    /// unpinned imports, secrets, and the JSX syntax (if Nonla Desk is running)
    Validate {
        /// The repo folder (default: the current folder)
        dir: Option<PathBuf>,
    },
    /// What changed between an installed app and its repo's latest version
    Diff { app: String },
    /// Export an app as a .zip
    Export {
        app: String,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// App version, JS runtime (Bun/Node) and paths
    Status,
    /// Desktop wallpapers: scenes (canvas scripts) and images, one of them in use.
    /// See `nonladesk guide wallpaper`.
    Wallpaper {
        #[command(subcommand)]
        action: Option<WallpaperCmd>,
    },
    /// Print a guide: develop (default), icon, wallpaper, share or review
    Guide {
        #[arg(value_parser = ["develop", "icon", "wallpaper", "share", "review"])]
        topic: Option<String>,
    },
}

/// A wallpaper is a `scene` (a canvas script: add, remove, edit its code) or an `image`
/// (add or remove).
#[derive(Subcommand)]
enum WallpaperCmd {
    /// List the wallpapers, their type, and the one in use
    #[command(alias = "ls")]
    List,
    /// Add FILE: a .js file is a scene, a png, jpg, webp or gif an image
    Add {
        file: PathBuf,
        /// Lowercase with hyphens (default: from the file name)
        #[arg(long)]
        id: Option<String>,
        /// Use it right away
        #[arg(long = "use")]
        use_it: bool,
    },
    /// Print a scene's code
    Code { id: String },
    /// Edit a scene's code. Full: replace it all with FILE (or stdin, "-" or omitted).
    /// Replace: --old TEXT --new TEXT changes one exact match (all of them with --all)
    #[command(alias = "edit_code")]
    EditCode {
        id: String,
        /// The new code (full mode)
        #[arg(conflicts_with = "old")]
        file: Option<PathBuf>,
        /// Text to find; it must appear exactly once (replace mode)
        #[arg(long)]
        old: Option<String>,
        /// What replaces it (replace mode; default: nothing)
        #[arg(long, requires = "old")]
        new: Option<String>,
        /// Replace every match of --old
        #[arg(long, requires = "old")]
        all: bool,
    },
    /// Use a wallpaper on the desktop; `default` is the built-in artwork. With --panel, in the
    /// menu bar panel instead (`desktop`: the same as the desktop, the default)
    Use {
        id: String,
        #[arg(long)]
        panel: bool,
    },
    /// Delete a wallpaper (an image's file too)
    Remove { id: String },
}

/// True when this process should act as the CLI rather than the app.
/// The app binary is `nonla-desk`; the CLI is the `nonladesk` symlink to it.
pub fn is_cli_invocation() -> bool {
    let mut args = std::env::args_os();
    let argv0 = args.next().map(PathBuf::from).unwrap_or_default();
    if argv0.file_name().is_some_and(|n| n == "nonladesk") {
        return true;
    }
    // Finder used to pass -psn_*; anything else means a CLI call.
    args.next()
        .is_some_and(|a| !a.to_string_lossy().starts_with("-psn_"))
}

pub fn run() -> i32 {
    let cli = Cli::parse();
    match execute(&cli) {
        Ok(code) => code,
        Err(e) => {
            if cli.json {
                println!("{}", json!({ "ok": false, "error": e }));
            } else {
                eprintln!("error: {e}");
            }
            1
        }
    }
}

fn read_source(path: &Path) -> Result<String, String> {
    if path == Path::new("-") {
        let mut s = String::new();
        std::io::stdin()
            .read_to_string(&mut s)
            .map_err(|e| e.to_string())?;
        return Ok(s);
    }
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn print_wallpaper(w: &Value) {
    let bytes = w["bytes"].as_u64().unwrap_or(0);
    let size = if bytes < 1024 {
        format!("{bytes} B")
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    };
    let mark = format!(
        "{}{}",
        if w["active"].as_bool() == Some(true) {
            "D"
        } else {
            " "
        },
        if w["panel"].as_bool() == Some(true) {
            "P"
        } else {
            " "
        }
    );
    println!(
        "{mark} {:<24} {:<6} {size:>9}  updated {}",
        w["id"].as_str().unwrap_or_default(),
        w["type"].as_str().unwrap_or_default(),
        w["updatedAt"].as_str().unwrap_or_default()
    );
    if let Some(path) = w["path"].as_str() {
        println!("    {path}");
    }
}

/// D: in use on the desktop, P: in the menu bar panel.
fn print_wallpapers(v: &Value) {
    let desktop_default = v["active"].is_null();
    let panel_default = match v["panel"].as_str() {
        Some(p) => p == "default",
        None => desktop_default,
    };
    println!(
        "{}{} {:<24} built-in artwork",
        if desktop_default { "D" } else { " " },
        if panel_default { "P" } else { " " },
        "default"
    );
    for w in v["items"].as_array().into_iter().flatten() {
        print_wallpaper(w);
    }
    if v["panel"].is_null() {
        println!("(D desktop, P menu bar panel: the same as the desktop)");
    } else {
        println!("(D desktop, P menu bar panel)");
    }
}

fn read_icon(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// `--icon` is a name, an inline `<svg>`, or "" (remove the SVG); `--icon-file` is SVG.
fn icon_args(
    args: &mut Map<String, Value>,
    icon: Option<&str>,
    file: Option<&Path>,
) -> Result<(), String> {
    if let Some(f) = file {
        args.insert("iconSvg".into(), read_icon(f)?.into());
    } else if let Some(i) = icon {
        let key = if i.is_empty() || i.trim_start().starts_with("<svg") {
            "iconSvg"
        } else {
            "icon"
        };
        args.insert(key.into(), i.into());
    }
    Ok(())
}

fn absolute(p: &Path) -> String {
    std::fs::canonicalize(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .into_owned()
}

fn short_commit(c: &str) -> &str {
    &c[..c.len().min(7)]
}

fn execute(cli: &Cli) -> Result<i32, String> {
    let out = |v: &Value, human: &dyn Fn(&Value)| {
        if cli.json {
            println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
        } else {
            human(v);
        }
    };

    match &cli.command {
        Cmd::Guide { topic } => {
            print!(
                "{}",
                match topic.as_deref() {
                    Some("icon") => GUIDE_ICON,
                    Some("share") => GUIDE_SHARE,
                    Some("review") => GUIDE_REVIEW,
                    Some("wallpaper") => GUIDE_WALLPAPER,
                    _ => GUIDE_DEVELOP,
                }
            );
            Ok(0)
        }
        Cmd::List => {
            let v = call("list", json!({}))?;
            out(&v, &print_list);
            Ok(0)
        }
        Cmd::Get { app, file } => {
            let v = call("get", json!({ "app": app, "file": file }))?;
            if file.is_some() && !cli.json {
                print!("{}", v["content"].as_str().unwrap_or_default());
            } else {
                out(&v, &print_app);
            }
            Ok(0)
        }
        Cmd::Path { app, file } => {
            let v = call("get", json!({ "app": app }))?;
            let key = file.as_deref().unwrap_or("dir");
            if !["dir", "frontend", "backend", "panel", "icon"].contains(&key) {
                return Err("file must be frontend, backend, panel or icon".into());
            }
            println!("{}", v["paths"][key].as_str().unwrap_or_default());
            Ok(0)
        }
        Cmd::Create {
            name,
            id: slug,
            frontend,
            backend,
            panel,
            description,
            icon,
            icon_file,
            category,
            version,
            enable,
        } => {
            let mut args = Map::new();
            icon_args(&mut args, icon.as_deref(), icon_file.as_deref())?;
            args.insert("name".into(), name.clone().into());
            if let Some(s) = slug {
                args.insert("id".into(), s.clone().into());
            }
            for (k, p) in [
                ("frontend", frontend),
                ("backend", backend),
                ("panel", panel),
            ] {
                if let Some(p) = p {
                    args.insert(k.into(), read_source(p)?.into());
                }
            }
            for (k, s) in [
                ("description", description),
                ("category", category),
                ("version", version),
            ] {
                if let Some(s) = s {
                    args.insert(k.into(), s.clone().into());
                }
            }
            let created = call("create", Value::Object(args))?;
            let id = created["id"].as_str().unwrap_or_default().to_string();
            if !cli.json {
                println!(
                    "Created \"{}\" ({id}), disabled.",
                    created["name"].as_str().unwrap_or_default()
                );
                println!(
                    "  dir: {}",
                    created["paths"]["dir"].as_str().unwrap_or_default()
                );
            }
            let mut code = 0;
            if *enable {
                let checked = call("check", json!({ "app": id }))?;
                if !cli.json {
                    print_check(&checked);
                }
                if checked["ok"].as_bool() == Some(true) {
                    call("enable", json!({ "app": id }))?;
                    if !cli.json {
                        println!("Enabled.");
                    }
                } else {
                    code = 2;
                }
            } else if !cli.json {
                let sid = created["slug"].as_str().unwrap_or(&id);
                println!("Next: nonladesk check {sid} && nonladesk enable {sid}");
            }
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&created).unwrap_or_default()
                );
            }
            Ok(code)
        }
        Cmd::Write { app, file, source } => {
            let content = read_source(source.as_deref().unwrap_or(Path::new("-")))?;
            let v = call(
                "write",
                json!({ "app": app, "file": file, "content": content }),
            )?;
            out(&v, &|v| {
                println!(
                    "Wrote {file} of \"{}\" and reloaded.",
                    v["name"].as_str().unwrap_or_default()
                )
            });
            Ok(0)
        }
        Cmd::Update {
            app,
            name,
            description,
            icon,
            icon_file,
            category,
            version,
        } => {
            let mut args = Map::new();
            for (k, s) in [
                ("app", Some(app)),
                ("name", name.as_ref()),
                ("description", description.as_ref()),
                ("category", category.as_ref()),
                ("version", version.as_ref()),
            ] {
                if let Some(s) = s {
                    args.insert(k.into(), s.clone().into());
                }
            }
            icon_args(&mut args, icon.as_deref(), icon_file.as_deref())?;
            let v = call("update", Value::Object(args))?;
            out(&v, &|v| {
                println!("Updated \"{}\".", v["name"].as_str().unwrap_or_default())
            });
            Ok(0)
        }
        Cmd::Check {
            app,
            frontend,
            backend,
            panel,
            icon_file,
        } => {
            let mut args = Map::new();
            if let Some(a) = app {
                args.insert("app".into(), a.clone().into());
            }
            if let Some(f) = icon_file {
                args.insert("iconSvg".into(), read_icon(f)?.into());
            }
            for (k, p) in [
                ("frontend", frontend),
                ("backend", backend),
                ("panel", panel),
            ] {
                if let Some(p) = p {
                    args.insert(k.into(), read_source(p)?.into());
                }
            }
            let v = call("check", Value::Object(args))?;
            out(&v, &print_check);
            Ok(if v["ok"].as_bool() == Some(true) {
                0
            } else {
                2
            })
        }
        Cmd::Reload { app } => {
            let v = call("reload", json!({ "app": app }))?;
            out(&v, &|v| {
                println!("Reloaded \"{}\".", v["name"].as_str().unwrap_or_default())
            });
            Ok(0)
        }
        Cmd::Enable { app } | Cmd::Disable { app } => {
            let cmd = if matches!(cli.command, Cmd::Enable { .. }) {
                "enable"
            } else {
                "disable"
            };
            let v = call(cmd, json!({ "app": app }))?;
            out(&v, &|v| {
                println!("\"{}\" {cmd}d.", v["name"].as_str().unwrap_or_default())
            });
            Ok(0)
        }
        Cmd::Delete { app, yes } => {
            if !yes {
                return Err(format!(
                    "This deletes \"{app}\", its files and its stored data. Re-run with --yes to confirm."
                ));
            }
            let v = call("delete", json!({ "app": app }))?;
            out(&v, &|v| {
                println!("Deleted \"{}\".", v["name"].as_str().unwrap_or_default())
            });
            Ok(0)
        }
        Cmd::Logs { app, lines } => {
            let v = call("logs", json!({ "app": app, "limit": lines }))?;
            out(&v, &print_logs);
            Ok(0)
        }
        Cmd::Open { app } => {
            let v = call("open", json!({ "app": app }))?;
            out(&v, &|_| {});
            Ok(0)
        }
        Cmd::Install { app, open } => {
            let v = call("install", json!({ "app": app, "open": open }))?;
            out(&v, &|v| {
                println!(
                    "Installed \"{}\" at {}",
                    v["name"].as_str().unwrap_or_default(),
                    v["path"].as_str().unwrap_or_default()
                )
            });
            Ok(0)
        }
        Cmd::Uninstall { app } => {
            let v = call("uninstall", json!({ "app": app }))?;
            out(&v, &|v| match v["removed"].as_str() {
                Some(p) => println!("Removed {p}"),
                None => println!(
                    "\"{}\" is not installed.",
                    v["name"].as_str().unwrap_or_default()
                ),
            });
            Ok(0)
        }
        Cmd::Import {
            source,
            commit,
            force,
        } => {
            // A file or folder that exists wins over a repo or app of the same spelling.
            let local = Path::new(source);
            let args = if local.exists() {
                json!({ "path": absolute(local), "force": force })
            } else {
                json!({ "source": source, "commit": commit, "force": force })
            };
            let v = call("import", args)?;
            out(&v, &|v| {
                let verb = if v["updated"].as_bool() == Some(true) {
                    "Updated"
                } else {
                    "Imported"
                };
                println!(
                    "{verb} \"{}\" ({}){}.",
                    v["name"].as_str().unwrap_or_default(),
                    v["slug"].as_str().unwrap_or_default(),
                    v["source"]
                        .as_str()
                        .map(|s| format!(
                            " from {s} @ {}",
                            short_commit(v["commit"].as_str().unwrap_or_default())
                        ))
                        .unwrap_or_default()
                );
                for f in v["files"].as_array().into_iter().flatten() {
                    println!(
                        "  {} ({} bytes)",
                        f["path"].as_str().unwrap_or_default(),
                        f["bytes"]
                    );
                }
                let id = v["slug"].as_str().unwrap_or_default();
                if v["enabled"].as_bool() == Some(true) {
                    println!("It is enabled and now runs the new code.");
                } else {
                    println!(
                        "It is disabled. Run `nonladesk check {id}`, then `nonladesk enable {id}`."
                    );
                }
            });
            Ok(0)
        }
        Cmd::Export { app, out: dest } => {
            let dest = match dest {
                Some(d) => d.clone(),
                None => {
                    let info = call("get", json!({ "app": app }))?;
                    PathBuf::from(format!("{}.zip", info["slug"].as_str().unwrap_or("app")))
                }
            };
            let target = std::env::current_dir()
                .map(|d| d.join(&dest))
                .unwrap_or(dest);
            let v = call("export", json!({ "app": app, "out": target }))?;
            out(&v, &|v| {
                println!("Exported to {}", v["path"].as_str().unwrap_or_default())
            });
            Ok(0)
        }
        Cmd::Show { source } => {
            let v = call("show", json!({ "source": source }))?;
            out(&v, &|v| {
                let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                println!("{} ({}) v{}", s("name"), s("id"), s("version"));
                println!("Source:  {} @ {}", s("source"), short_commit(&s("commit")));
                if !s("description").is_empty() {
                    println!("         {}", s("description"));
                }
                if let Some(e) = v["existing"].as_object() {
                    let same = e.get("sameSource").and_then(Value::as_bool) == Some(true);
                    println!(
                        "Installed: v{}{}",
                        e.get("version").and_then(Value::as_str).unwrap_or(""),
                        if same {
                            ", from this repo (import updates it)"
                        } else {
                            ", from elsewhere (import refuses without --force)"
                        }
                    );
                }
                println!("Checks:");
                for c in v["checks"].as_array().into_iter().flatten() {
                    let mark = if c["ok"].as_bool() == Some(true) {
                        "ok  "
                    } else {
                        "note"
                    };
                    println!("  {mark} {}", c["text"].as_str().unwrap_or_default());
                }
                println!("Files (read every one before installing):");
                for f in v["files"].as_array().into_iter().flatten() {
                    println!(
                        "  {} ({} bytes)",
                        f["path"].as_str().unwrap_or_default(),
                        f["bytes"]
                    );
                }
                println!("dir: {}", s("dir"));
                if let Some(c) = v["changes"].as_str() {
                    println!("\nWhat's new (CHANGELOG.md):\n{c}");
                }
                println!(
                    "\nAfter the review: nonladesk import {} --commit {}",
                    s("source"),
                    short_commit(&s("commit"))
                );
            });
            Ok(0)
        }
        Cmd::Validate { dir } => {
            let dir = dir.clone().unwrap_or_else(|| PathBuf::from("."));
            let mut v = crate::source::lint(&dir);
            // The same transpiler as the app, so it needs the app; skipped without it.
            let mut files = Map::new();
            for f in v["code"].as_array().into_iter().flatten() {
                let text = f["text"].as_str().unwrap_or_default();
                if !text.trim().is_empty() {
                    let kind = f["path"].as_str().unwrap_or_default().split('/').next();
                    files.insert(kind.unwrap_or_default().into(), text.into());
                }
            }
            v["syntax"] = if files.is_empty() {
                Value::Null
            } else {
                call("check", Value::Object(files)).unwrap_or_else(|e| json!({ "skipped": e }))
            };
            if let Some(o) = v.as_object_mut() {
                o.remove("code");
            }
            let syntax_ok = v["syntax"]["ok"].as_bool() != Some(false);
            let ok = v["errors"].as_array().is_none_or(Vec::is_empty) && syntax_ok;
            v["ok"] = ok.into();
            out(&v, &|v| {
                let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                println!(
                    "{} ({}) v{}  {}",
                    s("name"),
                    s("id"),
                    s("version"),
                    v["origin"]
                        .as_str()
                        .map(crate::source::short)
                        .unwrap_or_default()
                );
                for e in v["errors"].as_array().into_iter().flatten() {
                    println!("  ✗ {}", e.as_str().unwrap_or_default());
                }
                for w in v["warnings"].as_array().into_iter().flatten() {
                    println!("  ! {}", w.as_str().unwrap_or_default());
                }
                match v["syntax"].get("skipped").and_then(Value::as_str) {
                    Some(why) => println!("  - Syntax not checked ({why})"),
                    None if v["syntax"].is_object() => {
                        for f in v["syntax"]["files"].as_array().into_iter().flatten() {
                            let ok = f["ok"].as_bool() == Some(true);
                            println!(
                                "  {} {} syntax",
                                if ok { "✓" } else { "✗" },
                                f["file"].as_str().unwrap_or_default()
                            );
                            for e in f["errors"].as_array().into_iter().flatten() {
                                println!("      - {}", e.as_str().unwrap_or_default());
                            }
                        }
                    }
                    None => {}
                }
                println!(
                    "{}",
                    if v["ok"].as_bool() == Some(true) {
                        "Ready to push."
                    } else {
                        "Fix the ✗ items before pushing."
                    }
                );
            });
            Ok(if ok { 0 } else { 2 })
        }
        Cmd::Outdated => {
            let v = call("outdated", json!({}))?;
            out(&v, &|v| {
                let apps = v["apps"].as_array().cloned().unwrap_or_default();
                if apps.is_empty() {
                    println!("All apps installed from git are up to date.");
                }
                for a in &apps {
                    println!(
                        "{}  {} → {}  ({})",
                        a["id"].as_str().unwrap_or_default(),
                        a["installed"].as_str().unwrap_or_default(),
                        a["latest"].as_str().unwrap_or_default(),
                        a["source"].as_str().unwrap_or_default()
                    );
                }
                for e in v["errors"].as_array().into_iter().flatten() {
                    eprintln!(
                        "{}: cannot check: {}",
                        e["id"].as_str().unwrap_or_default(),
                        e["error"].as_str().unwrap_or_default()
                    );
                }
                if !apps.is_empty() {
                    println!(
                        "Review one with `nonladesk diff <id>`, then `nonladesk import <id> --commit <commit>`."
                    );
                }
            });
            Ok(0)
        }
        Cmd::Diff { app } => {
            let v = call("diff", json!({ "app": app }))?;
            out(&v, &|v| {
                let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                println!(
                    "{} ({}): installed v{}, latest v{} @ {} ({})",
                    s("name"),
                    s("id"),
                    s("installed"),
                    s("latest"),
                    short_commit(&s("commit")),
                    s("source")
                );
                println!("New files: {}", s("dir"));
                if !s("changes").is_empty() {
                    println!("\nWhat's new (CHANGELOG.md):\n{}", s("changes"));
                }
                let diff = s("diff");
                if diff.is_empty() {
                    println!("\nNo changes in the code.");
                } else {
                    println!("\n{diff}");
                }
                println!(
                    "After the review: nonladesk import {} --commit {}",
                    s("id"),
                    short_commit(&s("commit"))
                );
            });
            Ok(0)
        }
        Cmd::Wallpaper { action } => {
            match action {
                None | Some(WallpaperCmd::List) => {
                    out(&call("wallpaper", json!({}))?, &print_wallpapers);
                }
                Some(WallpaperCmd::Add { file, id, use_it }) => {
                    let name = file
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("wallpaper");
                    let mut args =
                        json!({ "action": "add", "name": name, "id": id, "use": use_it });
                    if file
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("js"))
                    {
                        args["scene"] = read_source(file)?.into();
                    } else {
                        use base64::Engine;
                        let bytes =
                            std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
                        args["image"] = base64::engine::general_purpose::STANDARD
                            .encode(bytes)
                            .into();
                    }
                    let v = call("wallpaper", args)?;
                    out(&v, &|v| {
                        if v.get("items").is_some() {
                            print_wallpapers(v)
                        } else {
                            print_wallpaper(v)
                        }
                    });
                }
                Some(WallpaperCmd::Code { id }) => {
                    let v = call("wallpaper", json!({ "action": "code", "id": id }))?;
                    out(&v, &|v| {
                        print!("{}", v["code"].as_str().unwrap_or_default())
                    });
                }
                Some(WallpaperCmd::EditCode {
                    id,
                    file,
                    old,
                    new,
                    all,
                }) => {
                    let args = match old {
                        Some(old) => json!({
                            "action": "edit-code", "id": id, "old": old,
                            "new": new.as_deref().unwrap_or(""), "all": all,
                        }),
                        None => {
                            let code = read_source(file.as_deref().unwrap_or(Path::new("-")))?;
                            json!({ "action": "edit-code", "id": id, "code": code })
                        }
                    };
                    out(&call("wallpaper", args)?, &print_wallpaper);
                }
                Some(WallpaperCmd::Use { id, panel }) => {
                    let v = call(
                        "wallpaper",
                        json!({ "action": "use", "id": id, "panel": panel }),
                    )?;
                    out(&v, &print_wallpapers);
                }
                Some(WallpaperCmd::Remove { id }) => {
                    let v = call("wallpaper", json!({ "action": "remove", "id": id }))?;
                    out(&v, &print_wallpapers);
                }
            }
            Ok(0)
        }
        Cmd::Status => {
            let v = call("status", json!({}))?;
            out(&v, &|v| {
                println!(
                    "Nonla Desk {}{}",
                    v["version"].as_str().unwrap_or("?"),
                    if v["dev"].as_bool() == Some(true) {
                        " (dev)"
                    } else {
                        ""
                    }
                );
                match v["runtime"].as_object() {
                    Some(rt) => println!(
                        "Runtime:  {} {} ({})",
                        rt["kind"].as_str().unwrap_or("?"),
                        rt["version"].as_str().unwrap_or(""),
                        rt["path"].as_str().unwrap_or("")
                    ),
                    None => println!(
                        "Runtime:  none — backends cannot run. Install Bun: {}",
                        v["bunInstallCommand"].as_str().unwrap_or_default()
                    ),
                }
                println!("Apps:     {}", v["appsDir"].as_str().unwrap_or_default());
                println!("Database: {}", v["database"].as_str().unwrap_or_default());
                println!("Socket:   {}", v["socket"].as_str().unwrap_or_default());
            });
            Ok(0)
        }
    }
}

// ─── Output ──────────────────────────────────────────────────────────────────

fn parts(v: &Value) -> String {
    let mut p = Vec::new();
    for (k, label) in [
        ("hasFrontend", "frontend"),
        ("hasBackend", "backend"),
        ("hasPanel", "panel"),
    ] {
        if v[k].as_bool() == Some(true) {
            p.push(label);
        }
    }
    p.join("+")
}

fn state(v: &Value) -> &'static str {
    match (v["enabled"].as_bool(), v["running"].as_bool()) {
        (Some(true), Some(true)) => "running",
        (Some(true), _) => "enabled",
        _ => "disabled",
    }
}

fn print_list(v: &Value) {
    let apps = v.as_array().cloned().unwrap_or_default();
    if apps.is_empty() {
        println!(
            "No mini apps yet. Create one: nonladesk create \"My App\" --frontend ./frontend.jsx"
        );
        return;
    }
    let width = apps
        .iter()
        .map(|a| a["name"].as_str().unwrap_or_default().chars().count())
        .max()
        .unwrap_or(4)
        .max(4);
    let id_width = apps
        .iter()
        .map(|a| a["slug"].as_str().unwrap_or_default().chars().count())
        .max()
        .unwrap_or(2)
        .max(2);
    println!(
        "{:<id_width$}  {:<width$}  {:<8}  FILES",
        "ID", "NAME", "STATE"
    );
    for a in apps {
        println!(
            "{:<id_width$}  {:<width$}  {:<8}  {}",
            a["slug"].as_str().unwrap_or_default(),
            a["name"].as_str().unwrap_or_default(),
            state(&a),
            parts(&a)
        );
    }
}

fn print_app(v: &Value) {
    println!(
        "{} ({})",
        v["name"].as_str().unwrap_or_default(),
        v["id"].as_str().unwrap_or_default()
    );
    let desc = v["description"].as_str().unwrap_or_default();
    if !desc.is_empty() {
        println!("  {desc}");
    }
    println!("  state:    {}", state(v));
    println!(
        "  icon:     {}   category: {}   version: {}",
        if v["iconSvg"].is_string() {
            "icon.svg"
        } else {
            v["icon"].as_str().unwrap_or_default()
        },
        v["category"].as_str().unwrap_or_default(),
        v["version"].as_str().unwrap_or_default()
    );
    println!("  files:    {}", parts(v));
    for k in ["dir", "frontend", "backend", "panel"] {
        println!(
            "  {:<9} {}",
            format!("{k}:"),
            v["paths"][k].as_str().unwrap_or_default()
        );
    }
}

fn print_check(v: &Value) {
    if let Some(name) = v["name"].as_str() {
        println!("Check \"{name}\":");
    }
    for f in v["files"].as_array().into_iter().flatten() {
        let ok = f["ok"].as_bool() == Some(true);
        println!(
            "  {} {}",
            if ok { "✓" } else { "✗" },
            f["file"].as_str().unwrap_or_default()
        );
        for e in f["errors"].as_array().into_iter().flatten() {
            for (i, line) in e.as_str().unwrap_or_default().lines().enumerate() {
                println!("      {}{line}", if i == 0 { "- " } else { "  " });
            }
        }
    }
    println!("{}", v["message"].as_str().unwrap_or_default());
}

fn print_logs(v: &Value) {
    let logs = v["logs"].as_array().cloned().unwrap_or_default();
    if logs.is_empty() {
        println!(
            "No logs for \"{}\" (backend {}).",
            v["name"].as_str().unwrap_or_default(),
            if v["running"].as_bool() == Some(true) {
                "running"
            } else {
                "not running"
            }
        );
    }
    for l in logs {
        let ts = l["timestamp"].as_u64().unwrap_or(0) / 1000;
        let (h, m, s) = ((ts / 3600) % 24, (ts / 60) % 60, ts % 60);
        println!(
            "{h:02}:{m:02}:{s:02} UTC [{}] {}",
            l["stream"].as_str().unwrap_or_default(),
            l["text"].as_str().unwrap_or_default()
        );
    }
}

// ─── Transport ───────────────────────────────────────────────────────────────

fn call(cmd: &str, args: Value) -> Result<Value, String> {
    let stream = connect()?;
    stream.set_read_timeout(Some(Duration::from_secs(300))).ok();
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    writeln!(writer, "{}", json!({ "cmd": cmd, "args": args })).map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(stream)
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    let resp: Value =
        serde_json::from_str(&line).map_err(|e| format!("bad response from app: {e}"))?;
    if resp["ok"].as_bool() == Some(true) {
        Ok(resp["data"].clone())
    } else {
        Err(resp["error"]
            .as_str()
            .unwrap_or("unknown error")
            .to_string())
    }
}

fn connect() -> Result<UnixStream, String> {
    let path = paths::socket_path();
    if let Ok(s) = UnixStream::connect(&path) {
        return Ok(s);
    }
    if paths::IS_DEV {
        return Err(format!(
            "Nonla Desk (dev) is not running ({} not found). Start it with `bun dev`.",
            path.display()
        ));
    }
    eprintln!("Starting Nonla Desk…");
    launch_app()?;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(250));
        if let Ok(s) = UnixStream::connect(&path) {
            return Ok(s);
        }
    }
    Err("Nonla Desk did not start. Open it from /Applications and try again.".into())
}

/// Open the .app this binary lives in, or the installed bundle.
fn launch_app() -> Result<(), String> {
    let bundle = std::env::current_exe()
        .and_then(std::fs::canonicalize)
        .ok()
        .and_then(|exe| exe.ancestors().nth(3).map(Path::to_path_buf))
        .filter(|p| p.extension().is_some_and(|e| e == "app"));
    let status = match bundle {
        Some(b) => Command::new("open").arg("-g").arg(b).status(),
        None => Command::new("open")
            .args(["-g", "-b", paths::BUNDLE_ID])
            .status(),
    };
    match status {
        Ok(s) if s.success() => Ok(()),
        _ => Err(
            "Nonla Desk is not running and could not be started. Is it installed in /Applications?"
                .into(),
        ),
    }
}

/// Link `~/.local/bin/nonladesk` to this binary when there is no working link yet
/// (first launch, or the app moved). A link to another existing build is kept.
pub fn ensure_link() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(home) = dirs::home_dir() else { return };
    let dir = home.join(".local/bin");
    // The CLI used to be called `nonla`: drop the old link when it points at this app.
    let old = dir.join("nonla");
    if std::fs::read_link(&old).is_ok_and(|t| {
        t.file_name()
            .is_some_and(|n| n == "nonla-desk" || n == "nonladesk")
    }) {
        let _ = std::fs::remove_file(&old);
    }
    let link = dir.join("nonladesk");
    let working = std::fs::read_link(&link).is_ok_and(|target| target.exists());
    if working || (link.exists() && link.symlink_metadata().is_ok_and(|m| !m.is_symlink())) {
        return;
    }
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::remove_file(&link);
    match std::os::unix::fs::symlink(&exe, &link) {
        Ok(()) => println!("[cli] linked {} -> {}", link.display(), exe.display()),
        Err(e) => eprintln!("[cli] could not link {}: {e}", link.display()),
    }
}
