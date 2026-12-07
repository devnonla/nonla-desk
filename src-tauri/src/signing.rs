//! This Mac's own code signing identity for the standalone app bundles (`bundle.rs`).
//!
//! macOS ties privacy permissions (files, camera, screen recording, …) to a signature's
//! designated requirement. An ad-hoc signature's is its hash, which changes every time a bundle is
//! rebuilt, so the app would be asked for its permissions again. Signing with a certificate makes
//! the requirement "this bundle id, this certificate", which survives rebuilds. The certificate
//! Nonla Desk itself is signed with cannot be used (its private key is not on users' Macs), so each
//! Mac makes its own on first use: a self-signed "Nonla Desk Apps" certificate in a keychain of its
//! own, never in the user's login keychain or its search list.
//!
//! ```text
//! ~/.nonla-desk/signing/
//!   apps.keychain-db   the identity (private key + certificate)
//!   password           that keychain's random password (0600)
//! ```

use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use crate::paths;

const NAME: &str = "Nonla Desk Apps";
const OPENSSL: &str = "/usr/bin/openssl";
const CODESIGN: &str = "/usr/bin/codesign";

/// One signing at a time: the first ones may race to create the identity.
static LOCK: Mutex<()> = Mutex::new(());

struct Identity {
    keychain: PathBuf,
    hash: String,
}

fn dir() -> PathBuf {
    paths::root_dir().join("signing")
}

fn keychain_path() -> PathBuf {
    dir().join("apps.keychain-db")
}

fn password_path() -> PathBuf {
    dir().join("password")
}

/// Sign `bundle` with this Mac's identity, creating the identity the first time.
pub fn sign(bundle: &Path) -> Result<(), String> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let id = match load() {
        Some(id) => id,
        None => create()?,
    };
    run(Command::new(CODESIGN)
        .args(["--force", "--deep", "--keychain"])
        .arg(&id.keychain)
        .args(["--sign", &id.hash])
        .arg(bundle))
    .map(drop)
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    let out = cmd.output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "{program} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn unlock(keychain: &Path, password: &str) -> Result<(), String> {
    run(Command::new("security")
        .args(["unlock-keychain", "-p", password])
        .arg(keychain))
    .map(drop)
}

/// The SHA-1 of the "Nonla Desk Apps" identity in `keychain`.
fn find_hash(keychain: &Path) -> Option<String> {
    let out = run(Command::new("security")
        .args(["find-identity", "-p", "codesigning"])
        .arg(keychain))
    .ok()?;
    out.lines()
        .filter(|line| line.contains(&format!("\"{NAME}\"")))
        .flat_map(str::split_whitespace)
        .find(|word| word.len() == 40 && word.chars().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_string)
}

/// The existing identity, unlocked for signing.
fn load() -> Option<Identity> {
    let keychain = keychain_path();
    let password = fs::read_to_string(password_path()).ok()?;
    if !keychain.exists() {
        return None;
    }
    unlock(&keychain, password.trim()).ok()?;
    let hash = find_hash(&keychain)?;
    Some(Identity { keychain, hash })
}

fn write_private(path: &Path, data: &[u8]) -> Result<(), String> {
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .and_then(|mut f| f.write_all(data))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn random_hex() -> String {
    rand::random::<[u8; 24]>()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Make a new identity, replacing a missing or broken one.
fn create() -> Result<Identity, String> {
    let dir = dir();
    let keychain = keychain_path();
    if keychain.exists() {
        let _ = Command::new("security")
            .arg("delete-keychain")
            .arg(&keychain)
            .output();
    }
    let _ = fs::remove_dir_all(&dir);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?;

    // The private key is on disk only until it is in the keychain.
    let work = dir.join(format!(".new-{}", random_hex()));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&work)
        .map_err(|e| format!("{}: {e}", work.display()))?;
    let made = make(&work, &keychain);
    let _ = fs::remove_dir_all(&work);
    made?;

    let hash = find_hash(&keychain).ok_or("the new signing identity was not found")?;
    Ok(Identity { keychain, hash })
}

fn make(work: &Path, keychain: &Path) -> Result<(), String> {
    let (key, cert, p12) = (
        work.join("key.pem"),
        work.join("cert.pem"),
        work.join("id.p12"),
    );
    let p12_password = random_hex();
    run(Command::new(OPENSSL)
        .args([
            "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "36500",
        ])
        .arg("-keyout")
        .arg(&key)
        .arg("-out")
        .arg(&cert)
        .args(["-subj", &format!("/CN={NAME}")])
        .args(["-addext", "basicConstraints=critical,CA:false"])
        .args(["-addext", "keyUsage=critical,digitalSignature"])
        .args(["-addext", "extendedKeyUsage=critical,codeSigning"]))?;
    run(Command::new(OPENSSL)
        .args(["pkcs12", "-export"])
        .arg("-inkey")
        .arg(&key)
        .arg("-in")
        .arg(&cert)
        .arg("-out")
        .arg(&p12)
        .args(["-passout", &format!("pass:{p12_password}")]))?;

    let password = random_hex();
    write_private(&password_path(), password.as_bytes())?;
    run(Command::new("security")
        .args(["create-keychain", "-p", &password])
        .arg(keychain))?;
    unlock(keychain, &password)?;
    run(Command::new("security")
        .arg("import")
        .arg(&p12)
        .arg("-k")
        .arg(keychain)
        .args(["-P", &p12_password, "-T", CODESIGN]))?;
    // Lets codesign use the key without asking the user.
    run(Command::new("security")
        .args([
            "set-key-partition-list",
            "-S",
            "apple-tool:,apple:",
            "-s",
            "-k",
            &password,
        ])
        .arg(keychain))?;
    Ok(())
}
