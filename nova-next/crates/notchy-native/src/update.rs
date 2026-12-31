// Notchy, Copyright (C) 2026 Ahmad Gamal Eldin. Based on Nova Island, Copyright (C) 2026 AmerTech. GPL v3, see LICENSE.
//! New versions, from the releases on GitHub. A release has Notchy.exe and update.txt: its version, and
//! a signature of both by a key kept on the developer's own computer, so nothing else is ever run.
use std::{
    fs, io,
    path::{Path, PathBuf},
};

use ed25519_dalek::{Signature, VerifyingKey};

pub const FEED: &str = "https://github.com/VboGamal/notchy/releases/";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const KEY: &str = "b923e7f670b5a9be883af362adc3db977b165726329fb6ec18332f9406b6dde5";

#[derive(Clone)]
pub struct Release {
    pub version: String,
    signature: Vec<u8>,
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    (s.len() % 2 == 0 && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0)).collect())
}

/// update.txt. The version goes into a file's name and an address: numbers and dots alone.
fn parse(text: &str) -> Option<Release> {
    let mut lines = text.lines();
    let version = lines.next()?.trim().to_string();
    let plain = !version.is_empty() && version.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    let signature = unhex(lines.next()?)?;
    plain.then_some(Release { version, signature })
}

fn get(url: &str, limit: usize, timeout_ms: i32) -> Option<Vec<u8>> {
    let r = nova_core::http::request_progress("GET", url, "", None, timeout_ms, &mut |n, _| n <= limit).ok()?;
    r.ok().then_some(r.body)
}

/// What is signed: the version with the file, so an old release can't be passed off as a new one.
fn message(version: &str, exe: &[u8]) -> Vec<u8> {
    [format!("Notchy {version}\n").as_bytes(), exe].concat()
}

fn signed(key: &[u8], r: &Release, exe: &[u8]) -> bool {
    let (Ok(key), Ok(signature)) = (<[u8; 32]>::try_from(key), <[u8; 64]>::try_from(r.signature.as_slice())) else { return false };
    VerifyingKey::from_bytes(&key).is_ok_and(|k| k.verify_strict(&message(&r.version, exe), &Signature::from_bytes(&signature)).is_ok())
}

/// The newest release, if it is newer than this one. Err: it couldn't be asked.
pub fn check(feed: &str) -> Result<Option<Release>, ()> {
    let text = get(&format!("{feed}latest/download/update.txt"), 4096, 30_000).ok_or(())?;
    let r = parse(&String::from_utf8_lossy(&text)).ok_or(())?;
    Ok(Some(r).filter(|r| nova_services::updater::newer(&r.version, VERSION)))
}

/// Its exe, only if it is whole and signed.
pub fn download(feed: &str, r: &Release) -> Option<Vec<u8>> {
    let exe = get(&format!("{feed}download/v{}/Notchy.exe", r.version), 64 << 20, 300_000)?;
    unhex(KEY).is_some_and(|k| signed(&k, r, &exe)).then_some(exe)
}

/// The new exe in place of `current`, which stays beside it as .old (a running exe can be renamed, not
/// written over). A name with the version in it gets the new one.
pub fn install(current: &Path, version: &str, exe: &[u8]) -> io::Result<PathBuf> {
    let name = current.file_name().unwrap_or_default().to_string_lossy().replace(VERSION, version);
    let new = current.with_file_name(name);
    let (part, old) = (new.with_extension("part"), current.with_extension("old"));
    let _ = fs::remove_file(&old);
    let done = fs::write(&part, exe).and_then(|_| fs::rename(current, &old)).and_then(|_| fs::rename(&part, &new).or_else(|e| fs::rename(&old, current).and(Err(e))));
    if done.is_err() {
        // it is as big as the app
        let _ = fs::remove_file(&part);
    }
    done.map(|_| new)
}

/// The new one didn't start: as it was before.
pub fn undo(current: &Path, new: &Path) {
    let _ = fs::remove_file(new);
    let _ = fs::rename(current.with_extension("old"), current);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn hex(b: &[u8]) -> String {
        b.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn only_what_was_signed() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let text = format!("9.0.0\n{}\n", hex(&key.sign(&message("9.0.0", b"the exe")).to_bytes()));
        let r = parse(&text).unwrap();
        let public = key.verifying_key().to_bytes();
        assert!(signed(&public, &r, b"the exe"));
        assert!(!signed(&public, &r, b"the ex"), "a cut download");
        assert!(!signed(&public, &Release { version: "9.0.1".into(), ..r.clone() }, b"the exe"), "another version's name on it");
        assert!(!signed(&[1; 32], &r, b"the exe"));
        assert!(parse("../x\nab").is_none() && parse("1.0.0\nzz").is_none() && parse("<html>").is_none());
    }

    #[test]
    fn takes_its_place() {
        let dir = std::env::temp_dir().join(format!("notchy-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let current = dir.join(format!("Notchy-{VERSION}.exe"));
        fs::write(&current, "old").unwrap();
        let new = install(&current, "9.0.0", b"new").unwrap();
        assert_eq!((new.file_name().unwrap().to_str(), fs::read(&new).unwrap(), current.exists()), (Some("Notchy-9.0.0.exe"), b"new".to_vec(), false));
        undo(&current, &new);
        assert_eq!((fs::read(&current).unwrap(), new.exists()), (b"old".to_vec(), false));
        let _ = fs::remove_dir_all(&dir);
    }

    /// For a release (release.ps1): NOTCHY_KEY the key's file, made if it isn't there, NOTCHY_SIGN the
    /// exe. Writes update.txt beside it.
    #[test]
    #[ignore]
    fn sign_release() {
        let (Ok(key_file), Ok(exe)) = (std::env::var("NOTCHY_KEY"), std::env::var("NOTCHY_SIGN")) else { return };
        let seed = match fs::read_to_string(&key_file) {
            Ok(s) => unhex(&s).expect("a key"),
            Err(_) => {
                let mut seed = [0u8; 32];
                unsafe { windows::Win32::Security::Cryptography::BCryptGenRandom(None, &mut seed, windows::Win32::Security::Cryptography::BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().unwrap();
                fs::write(&key_file, hex(&seed)).unwrap();
                seed.to_vec()
            }
        };
        let key = SigningKey::from_bytes(&seed.try_into().expect("32 bytes"));
        let public = hex(&key.verifying_key().to_bytes());
        assert_eq!(public, KEY, "KEY in update.rs is another key's: this one's public half is {public}");
        let bytes = fs::read(&exe).unwrap();
        let text = format!("{VERSION}\n{}\n", hex(&key.sign(&message(VERSION, &bytes)).to_bytes()));
        assert!(signed(&unhex(KEY).unwrap(), &parse(&text).unwrap(), &bytes));
        fs::write(Path::new(&exe).with_file_name("update.txt"), text).unwrap();
    }
}
