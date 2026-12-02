//! Desktop wallpapers. A wallpaper has a `type`:
//!
//! - `scene`: a canvas script, its source in the row's `code`. Added, removed, and its code edited.
//! - `image`: a file, `~/.nonla-desk/wallpapers/<id>.<format>`, the row has its format. Only added
//!   or removed.
//!
//! One of them is in use (the `wallpaper.active` configuration; missing or unknown = the built-in
//! artwork). Images are recognised by their content, never by their name. Nothing here runs a
//! scene: the desktop does, in a worker, and falls back to the built-in artwork on any failure.

use std::path::{Path, PathBuf};

use base64::Engine;
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

use crate::{db, paths};

const ACTIVE_KEY: &str = "wallpaper.active";
/// The menu bar panel's own choice: an id or `default`; missing = the same as the desktop.
const PANEL_KEY: &str = "wallpaper.panel";
/// The built-in artwork, as an id for `activate`.
pub const DEFAULT: &str = "default";
/// For the panel: follow the desktop's wallpaper.
pub const SAME: &str = "desktop";
const MAX_IMAGE: usize = 25 * 1024 * 1024;
const MAX_SCENE: usize = 2 * 1024 * 1024;

pub enum Content {
    Scene(String),
    Image(Vec<u8>),
}

impl Content {
    /// A `.js` file is a scene; anything else must be an image.
    pub fn from_file(name: &str, bytes: Vec<u8>) -> Result<Content, String> {
        let is_js = Path::new(name)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("js"));
        if is_js {
            let code =
                String::from_utf8(bytes).map_err(|_| "the scene is not UTF-8".to_string())?;
            Ok(Content::Scene(code))
        } else {
            Ok(Content::Image(bytes))
        }
    }
}

fn dir() -> PathBuf {
    paths::root_dir().join("wallpapers")
}

fn image_path(id: &str, format: &str) -> PathBuf {
    dir().join(format!("{id}.{format}"))
}

fn mime(format: &str) -> &'static str {
    match format {
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => "image/jpeg",
    }
}

/// The image format from the file's first bytes; the file name is not trusted.
fn sniff(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// What can be checked without running it: text, not an image, sets `module.exports`.
fn check_scene(code: &str) -> Result<(), String> {
    if code.trim().is_empty() {
        return Err("the scene is empty".into());
    }
    if code.len() > MAX_SCENE {
        return Err("a scene must be under 2 MB".into());
    }
    if sniff(code.as_bytes()).is_some() || code.contains('\0') {
        return Err("this is an image, not a scene".into());
    }
    if !code.contains("module.exports") {
        return Err("a scene must set `module.exports = function (canvas) { … }`".into());
    }
    Ok(())
}

fn check_image(bytes: &[u8]) -> Result<&'static str, String> {
    if bytes.len() > MAX_IMAGE {
        return Err("an image must be under 25 MB".into());
    }
    sniff(bytes).ok_or_else(|| {
        "not a PNG, JPEG, WebP or GIF image (a scene must be a .js file)".to_string()
    })
}

/// Lowercase letters, digits and hyphens, like app ids.
fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').chars().take(40).collect()
}

fn valid_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id == DEFAULT || id == SAME || slug(id) != id {
        return Err(format!(
            "invalid wallpaper id \"{id}\": lowercase letters, digits and hyphens, not \"{DEFAULT}\" \
             or \"{SAME}\""
        ));
    }
    Ok(())
}

/// The id a file name gives.
fn id_from_name(name: &str) -> String {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name);
    match slug(stem) {
        s if s.is_empty() || s == DEFAULT || s == SAME => "wallpaper".into(),
        s => s,
    }
}

/// A row: type, scene source length, image format, updated_at.
type Row = (String, Option<i64>, Option<String>, String);

fn row(id: &str) -> Result<Option<Row>, String> {
    db::with(|c| {
        c.query_row(
            "SELECT type, LENGTH(code), format, updated_at FROM wallpapers WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
    })
}

fn require(id: &str) -> Result<Row, String> {
    row(id)?.ok_or_else(|| format!("no wallpaper \"{id}\" (`nonladesk wallpaper list`)"))
}

fn active_id() -> Result<Option<String>, String> {
    db::with(|c| {
        c.query_row(
            "SELECT w.id FROM configurations c JOIN wallpapers w ON w.id = c.value WHERE c.key = ?1",
            [ACTIVE_KEY],
            |r| r.get(0),
        )
        .optional()
    })
}

/// The panel's own choice: `Some("default")`, `Some(id)` of an existing wallpaper, or None (the
/// same as the desktop).
fn panel_setting() -> Result<Option<String>, String> {
    let value: Option<String> = db::with(|c| {
        c.query_row(
            "SELECT value FROM configurations WHERE key = ?1",
            [PANEL_KEY],
            |r| r.get(0),
        )
        .optional()
    })?;
    match value {
        Some(v) if v == DEFAULT || row(&v)?.is_some() => Ok(Some(v)),
        _ => Ok(None),
    }
}

/// What the panel draws: an id, or None for the built-in artwork.
fn panel_id() -> Result<Option<String>, String> {
    match panel_setting()?.as_deref() {
        None => active_id(),
        Some(DEFAULT) => Ok(None),
        Some(id) => Ok(Some(id.to_string())),
    }
}

/// The ids in use: the desktop's and the panel's.
type InUse = (Option<String>, Option<String>);

fn in_use() -> Result<InUse, String> {
    Ok((active_id()?, panel_id()?))
}

fn item(id: &str, (kind, code_len, format, updated): &Row, (active, panel): &InUse) -> Value {
    let image = format.as_deref().filter(|_| kind == "image");
    let bytes = match (code_len, image) {
        (Some(n), _) => *n as u64,
        (None, Some(f)) => std::fs::metadata(image_path(id, f))
            .map(|m| m.len())
            .unwrap_or(0),
        _ => 0,
    };
    let mut v = json!({
        "id": id,
        "type": kind,
        "bytes": bytes,
        "updatedAt": updated,
        "active": active.as_deref() == Some(id),
        "panel": panel.as_deref() == Some(id),
    });
    if let Some(f) = image {
        v["path"] = json!(image_path(id, f));
    }
    v
}

fn summary(id: &str) -> Result<Value, String> {
    let r = require(id)?;
    Ok(item(id, &r, &in_use()?))
}

/// Every wallpaper, sorted by id, and the ones in use. `active`: the desktop's (null = the built-in
/// artwork). `panel`: the panel's own choice (an id, `default`, or null = the same as the desktop).
pub fn list() -> Result<Value, String> {
    let used = in_use()?;
    let rows: Vec<(String, Row)> = db::with(|c| {
        let mut stmt = c.prepare(
            "SELECT id, type, LENGTH(code), format, updated_at FROM wallpapers ORDER BY id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        })?;
        rows.collect()
    })?;
    let items: Vec<Value> = rows.iter().map(|(id, r)| item(id, r, &used)).collect();
    Ok(json!({ "active": used.0, "panel": panel_setting()?, "items": items }))
}

/// A scene's source.
pub fn code(id: &str) -> Result<String, String> {
    let (kind, ..) = require(id)?;
    if kind != "scene" {
        return Err(format!("\"{id}\" is an image: only scenes have code"));
    }
    db::with(|c| {
        c.query_row("SELECT code FROM wallpapers WHERE id = ?1", [id], |r| {
            r.get::<_, Option<String>>(0)
        })
    })
    .map(Option::unwrap_or_default)
}

/// Replace a scene's source.
pub fn edit_code(id: &str, code: &str) -> Result<Value, String> {
    let (kind, ..) = require(id)?;
    if kind != "scene" {
        return Err(format!(
            "\"{id}\" is an image: only scenes have code (images are only added or removed)"
        ));
    }
    check_scene(code)?;
    db::with(|c| {
        c.execute(
            "UPDATE wallpapers SET code = ?2, updated_at = datetime('now') WHERE id = ?1",
            params![id, code],
        )
    })?;
    summary(id)
}

/// Replace `old` with `new` in a scene's code: `old` must appear exactly once, or anywhere with
/// `all`. Nothing changes when it does not match.
pub fn replace_code(id: &str, old: &str, new: &str, all: bool) -> Result<Value, String> {
    if old.is_empty() {
        return Err("--old is empty".into());
    }
    let current = code(id)?;
    let count = current.matches(old).count();
    if count == 0 {
        return Err(format!(
            "--old does not appear in \"{id}\"'s code; nothing changed"
        ));
    }
    if count > 1 && !all {
        return Err(format!(
            "--old appears {count} times in \"{id}\"'s code; make it unique or add --all. \
             Nothing changed"
        ));
    }
    edit_code(id, &current.replace(old, new))
}

/// What to draw: `{id, type: "image", src}` (a data URL) or `{id, type: "scene", code}`. `id` None
/// is the one in use on the desktop, or in the panel with `panel`; null for the built-in artwork.
pub fn load(id: Option<&str>, panel: bool) -> Result<Value, String> {
    let id = match id {
        Some(id) => id.to_string(),
        None => match if panel { panel_id()? } else { active_id()? } {
            Some(id) => id,
            None => return Ok(Value::Null),
        },
    };
    let (kind, _, format, _) = require(&id)?;
    if kind == "scene" {
        return Ok(json!({ "id": id, "type": "scene", "code": code(&id)? }));
    }
    let path = image_path(&id, format.as_deref().unwrap_or("jpg"));
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let format = sniff(&bytes).ok_or_else(|| format!("the image \"{id}\" is damaged"))?;
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(json!({ "id": id, "type": "image", "src": format!("data:{};base64,{data}", mime(format)) }))
}

/// Add a wallpaper under a new id (default: from the file `name`).
pub fn add(id: Option<&str>, name: &str, content: Content) -> Result<Value, String> {
    let id = id.map(str::to_string).unwrap_or_else(|| id_from_name(name));
    valid_id(&id)?;
    if row(&id)?.is_some() {
        return Err(format!(
            "a wallpaper \"{id}\" exists: pick another --id, or remove it first"
        ));
    }
    match content {
        Content::Scene(code) => {
            check_scene(&code)?;
            db::with(|c| {
                c.execute(
                    "INSERT INTO wallpapers (id, type, code) VALUES (?1, 'scene', ?2)",
                    params![id, code],
                )
            })?;
        }
        Content::Image(bytes) => {
            let format = check_image(&bytes)?;
            let d = dir();
            std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
            let path = image_path(&id, format);
            std::fs::write(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
            let saved = db::with(|c| {
                c.execute(
                    "INSERT INTO wallpapers (id, type, format) VALUES (?1, 'image', ?2)",
                    params![id, format],
                )
            });
            if let Err(e) = saved {
                let _ = std::fs::remove_file(&path);
                return Err(e);
            }
        }
    }
    summary(&id)
}

/// A file picked in the UI: never collides, it gets a free id.
pub fn add_file(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("wallpaper");
    let content = Content::from_file(name, bytes)?;
    let base = id_from_name(name);
    let mut id = base.clone();
    let mut n = 2;
    while row(&id)?.is_some() {
        id = format!("{base}-{n}");
        n += 1;
    }
    add(Some(&id), name, content)
}

fn set_config(key: &str, value: &str) -> Result<(), String> {
    db::with(|c| {
        c.execute(
            "INSERT INTO configurations (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = ?2, updated_at = datetime('now')",
            [key, value],
        )
    })?;
    Ok(())
}

fn clear_config(key: &str) -> Result<(), String> {
    db::with(|c| c.execute("DELETE FROM configurations WHERE key = ?1", [key]))?;
    Ok(())
}

/// Use a wallpaper on the desktop, or in the menu bar panel with `panel`. `default` is the
/// built-in artwork; for the panel, `desktop` follows the desktop's.
pub fn activate(id: &str, panel: bool) -> Result<Value, String> {
    match (id, panel) {
        (DEFAULT, false) => clear_config(ACTIVE_KEY)?,
        (SAME, true) => clear_config(PANEL_KEY)?,
        (SAME, false) => return Err(format!("\"{SAME}\" is only for --panel")),
        (DEFAULT, true) => set_config(PANEL_KEY, DEFAULT)?,
        (id, panel) => {
            require(id)?;
            set_config(if panel { PANEL_KEY } else { ACTIVE_KEY }, id)?;
        }
    }
    list()
}

/// Delete one (and an image's file); if it was in use, the built-in artwork is.
pub fn remove(id: &str) -> Result<Value, String> {
    let (kind, _, format, _) = require(id)?;
    if let (true, Some(format)) = (kind == "image", format) {
        let path = image_path(id, &format);
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    db::with(|c| {
        c.execute("DELETE FROM wallpapers WHERE id = ?1", [id])?;
        // The panel then follows the desktop again.
        c.execute(
            "DELETE FROM configurations WHERE key = ?1 AND value = ?2",
            [PANEL_KEY, id],
        )
    })?;
    list()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_images_by_content() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), Some("png"));
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(sniff(b"GIF89a...."), Some("gif"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(sniff(b"module.exports = () => {}"), None);
        assert_eq!(sniff(b""), None);
    }

    #[test]
    fn rejects_scenes_that_are_not_scenes() {
        assert!(check_scene("module.exports = function (canvas) {}").is_ok());
        assert!(check_scene("console.log(1)").is_err());
        assert!(check_scene("GIF89a module.exports").is_err());
        assert!(check_scene("  ").is_err());
    }

    #[test]
    fn ids_are_slugs() {
        assert_eq!(slug("Sunset Lake (v2)"), "sunset-lake-v2");
        assert_eq!(id_from_name("Golden Forest.js"), "golden-forest");
        assert_eq!(id_from_name("default.png"), "wallpaper");
        assert!(valid_id("sunset-lake").is_ok());
        assert!(valid_id("default").is_err());
        assert!(valid_id("desktop").is_err());
        assert!(valid_id("../x").is_err());
        assert!(valid_id("").is_err());
    }
}
