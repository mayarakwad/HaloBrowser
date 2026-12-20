//! Private windows.
//!
//! A private window is a separate Halo window (its own program instance, started with
//! `--private`) that keeps nothing: its pages run in the engine's InPrivate mode on a temporary
//! profile folder, nothing it does is written to Halo's saved data (no history, no session,
//! no settings changes), and the folder is deleted when the window closes. Your bookmarks and
//! settings are still readable in it.
//!
//! The temporary folder holds a lock file that the window keeps open. A folder whose lock
//! nobody holds belongs to a window that is gone (it crashed, or Windows was still using a
//! file when the window closed), so the next private window sweeps it away.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

const PREFIX: &str = "HaloPrivate-";
const LOCK: &str = "lock";

static ON: AtomicBool = AtomicBool::new(false);
static DIR: OnceLock<PathBuf> = OnceLock::new();
static HELD: Mutex<Option<File>> = Mutex::new(None);

/// Is this copy of Halo a private window?
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Name of the temporary folder of the private window with this process id.
pub fn folder_name(pid: u32) -> String {
    format!("{PREFIX}{pid}")
}

/// Is this folder name one of ours (so safe to look at when sweeping)?
pub fn is_private_folder(name: &str) -> bool {
    name.len() > PREFIX.len() && name.starts_with(PREFIX) && name[PREFIX.len()..].bytes().all(|b| b.is_ascii_digit())
}

/// Open the lock file so that no one else can open it while we hold it.
fn open_lock(path: &Path, create: bool) -> Option<File> {
    let mut o = OpenOptions::new();
    o.write(true).create(create);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        o.share_mode(0);
    }
    o.open(path).ok()
}

/// Start being a private window: sweep old folders, make ours, hold its lock. Returns the folder
/// to use for the engine's data.
pub fn start() -> PathBuf {
    ON.store(true, Ordering::Relaxed);
    let base = std::env::temp_dir();
    sweep(&base);
    let dir = base.join(folder_name(std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut held) = HELD.lock() {
        *held = open_lock(&dir.join(LOCK), true);
    }
    let _ = DIR.set(dir.clone());
    dir
}

/// Delete the folders of private windows that are gone.
pub fn sweep(base: &Path) {
    let Ok(entries) = std::fs::read_dir(base) else { return };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !is_private_folder(&name) {
            continue;
        }
        let path = e.path();
        match open_lock(&path.join(LOCK), false) {
            // Nobody holds the lock: the window is gone.
            Some(f) => {
                drop(f);
                let _ = std::fs::remove_dir_all(&path);
            }
            None => {
                // No lock file at all: a window that is only just starting, or an old leftover.
                // Only the old ones go.
                if !path.join(LOCK).exists() {
                    let old = e
                        .metadata()
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| SystemTime::now().duration_since(t).ok())
                        .map(|d| d > Duration::from_secs(600))
                        .unwrap_or(false);
                    if old {
                        let _ = std::fs::remove_dir_all(&path);
                    }
                }
            }
        }
    }
}

/// Called when the private window closes: let go of the lock and delete what we can. Anything
/// the engine still holds is swept by the next private window.
pub fn cleanup() {
    if let Ok(mut held) = HELD.lock() {
        *held = None;
    }
    if let Some(dir) = DIR.get() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names() {
        assert_eq!(folder_name(4242), "HaloPrivate-4242");
        assert!(is_private_folder("HaloPrivate-4242"));
        assert!(!is_private_folder("HaloPrivate-"));
        assert!(!is_private_folder("HaloPrivate-abc"));
        assert!(!is_private_folder("HaloBrowser"));
        assert!(!is_private_folder("HaloBrowserShot"));
    }

    #[test]
    fn sweep_removes_only_unheld_folders() {
        let base = std::env::temp_dir().join(format!("halo-private-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let gone = base.join("HaloPrivate-1");
        let other = base.join("Documents");
        std::fs::create_dir_all(gone.join("WebData")).unwrap();
        std::fs::write(gone.join(LOCK), b"").unwrap();
        std::fs::create_dir_all(&other).unwrap();
        // a live window's folder: its lock is held
        let live = base.join("HaloPrivate-2");
        std::fs::create_dir_all(&live).unwrap();
        let _held = open_lock(&live.join(LOCK), true);
        sweep(&base);
        assert!(!gone.exists(), "a folder nobody holds is deleted");
        assert!(other.exists(), "other folders are left alone");
        #[cfg(windows)]
        assert!(live.exists(), "a folder whose lock is held is kept");
        let _ = std::fs::remove_dir_all(&base);
    }
}
