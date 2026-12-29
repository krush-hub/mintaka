// SPDX-License-Identifier: GPL-3.0-or-later
//! Transition (0.1.12, the bridge release): the first launch under the new
//! name takes over the old data folder, so the device identity
//! (`identity.key`), the settings, the deck and the database come along
//! and nothing has to pair again.
//!
//! The old desktop folder is `Nectarlink` beside the new `Zorya` in the
//! per-user data directory (`%LOCALAPPDATA%` on Windows,
//! `~/Library/Application Support` on macOS, `$XDG_DATA_HOME` or
//! `~/.local/share` on Linux); `Mintaka` is taken over too, for installs
//! that kept data there. The takeover is a rename when `Zorya` doesn't
//! exist yet (or is empty): everything inside, links included, moves as
//! it was. When both folders hold data — the new build already ran once —
//! what the new folder lacks is copied over without overwriting anything,
//! and the old folder is renamed aside (`<name>.migrated`) rather than
//! deleted, so nothing is lost and the copy doesn't run again.
//!
//! Inside the folder, the database was renamed with the app
//! (`nectarlink.db` to `zorya.db`, with its `-wal`/`-shm`/`-journal`
//! sidecars); that rename happens here and again in the core's store, for
//! a `--data-dir` pointed at an old folder. The identity file keeps its
//! name; its platform sealing is opened with the old name as a fallback
//! in the core (`identity.rs`).
//!
//! Remove this module once no supported release creates the old folders.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The data folder's name now.
pub const DATA_DIR_NAME: &str = "Zorya";
/// The data folder's names before the rename, most specific first:
/// `Nectarlink` is where the desktop app kept its data.
pub const LEGACY_DATA_DIR_NAMES: [&str; 2] = ["Nectarlink", "Mintaka"];
/// The lowercase state folder on Linux (`~/.local/share/zorya`, for the
/// tray icon and the like) and its old name.
const AUX_DIR_NAME: &str = "zorya";
const LEGACY_AUX_DIR_NAME: &str = "nectarlink";

/// The default data folder under `base`, after taking over an old one
/// there. `base` is the per-user data directory (or the temp folder when
/// there is none, as before).
pub fn default_data_dir_in(base: &Path) -> PathBuf {
    let new = base.join(DATA_DIR_NAME);
    for legacy_name in LEGACY_DATA_DIR_NAMES {
        take_over(&base.join(legacy_name), &new);
    }
    rename_inside(&new);
    // The lowercase auxiliary folder, the same way: only when the new one
    // isn't there yet, so a running install's state is never merged.
    let aux = base.join(AUX_DIR_NAME);
    let legacy_aux = base.join(LEGACY_AUX_DIR_NAME);
    if is_dir(&legacy_aux)
        && !aux.exists()
        && !is_link(&legacy_aux)
        && let Err(e) = fs::rename(&legacy_aux, &aux)
    {
        eprintln!("zorya: couldn't move the old state folder: {e}");
    }
    new
}

fn is_dir(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_dir())
}

fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

fn is_empty_dir(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

/// Moves `legacy` into place as `new`, or copies what `new` lacks from it.
/// Best effort: a failure leaves both folders as they were and is logged;
/// the app then starts with whatever `new` holds, as it would have anyway.
fn take_over(legacy: &Path, new: &Path) {
    if !is_dir(legacy) || legacy == new {
        return;
    }
    // A link in either place is the user's own arrangement: renaming or
    // copying through it as the app could act on a folder that isn't ours.
    if is_link(legacy) || is_link(new) {
        eprintln!("zorya: the old data folder is a link; leaving it where it is");
        return;
    }
    if !new.exists() || is_empty_dir(new) {
        if new.exists() {
            let _ = fs::remove_dir(new);
        }
        match fs::rename(legacy, new) {
            Ok(()) => {
                eprintln!("zorya: moved the old data folder to {}", new.display());
                return;
            }
            Err(e) => {
                eprintln!("zorya: couldn't rename the old data folder ({e}); copying it");
            }
        }
    }
    // Both hold data, or the rename failed: copy what the new folder
    // lacks, never overwriting, then put the old folder aside.
    match copy_missing(legacy, new) {
        Ok(()) => {
            let aside = aside_name(legacy);
            match fs::rename(legacy, &aside) {
                Ok(()) => eprintln!(
                    "zorya: copied the old data folder into {}; the original is at {}",
                    new.display(),
                    aside.display()
                ),
                Err(e) => {
                    eprintln!("zorya: copied the old data folder; couldn't put it aside: {e}")
                }
            }
        }
        Err(e) => eprintln!("zorya: couldn't copy the old data folder: {e}"),
    }
}

/// `<legacy>.migrated`, or the first free `<legacy>.migrated.N`.
fn aside_name(legacy: &Path) -> PathBuf {
    let mut name = legacy.as_os_str().to_owned();
    name.push(".migrated");
    let mut aside = PathBuf::from(name);
    let mut n = 1;
    while aside.exists() {
        let mut name = legacy.as_os_str().to_owned();
        name.push(format!(".migrated.{n}"));
        aside = PathBuf::from(name);
        n += 1;
    }
    aside
}

/// Copies every entry of `from` that `to` lacks, recursively. Existing
/// files are never overwritten, and links are left behind rather than
/// followed (the rename path above keeps them; this is the fallback).
fn copy_missing(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_symlink() {
            eprintln!("zorya: leaving a link in the old data folder: {}", entry.path().display());
        } else if kind.is_dir() {
            copy_missing(&entry.path(), &target)?;
        } else if kind.is_file() && !target.exists() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Renames the files inside the data folder that were renamed with the
/// app, when the new name isn't taken: the database and its sidecars, and
/// the log. Identity, settings and deck kept their names.
fn rename_inside(dir: &Path) {
    for (old, new) in [
        ("nectarlink.db", "zorya.db"),
        ("nectarlink.db-wal", "zorya.db-wal"),
        ("nectarlink.db-shm", "zorya.db-shm"),
        ("nectarlink.db-journal", "zorya.db-journal"),
        ("nectarlink.log", "zorya.log"),
        ("nectarlink.1.log", "zorya.1.log"),
    ] {
        let (old, new) = (dir.join(old), dir.join(new));
        if old.is_file()
            && !new.exists()
            && let Err(e) = fs::rename(&old, &new)
        {
            eprintln!("zorya: couldn't rename {} inside the data folder: {e}", old.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    /// An old install's folder, as the rename left it.
    fn old_install(base: &Path, name: &str) {
        let old = base.join(name);
        write(&old.join("identity.key"), "the key");
        write(&old.join("desktop-settings.json"), "settings");
        write(&old.join("deck.json"), "deck");
        write(&old.join("nectarlink.db"), "database");
        write(&old.join("nectarlink.db-wal"), "wal");
        write(&old.join("received").join("photo.jpg"), "photo");
    }

    #[test]
    fn the_old_folder_is_renamed_with_identity_settings_deck_and_database() {
        let base = tempfile::tempdir().unwrap();
        old_install(base.path(), "Nectarlink");
        let dir = default_data_dir_in(base.path());
        assert_eq!(dir, base.path().join("Zorya"));
        assert_eq!(read(&dir.join("identity.key")), "the key");
        assert_eq!(read(&dir.join("desktop-settings.json")), "settings");
        assert_eq!(read(&dir.join("deck.json")), "deck");
        assert_eq!(read(&dir.join("zorya.db")), "database");
        assert_eq!(read(&dir.join("zorya.db-wal")), "wal");
        assert_eq!(read(&dir.join("received").join("photo.jpg")), "photo");
        assert!(!base.path().join("Nectarlink").exists(), "moved, not copied");
        assert!(!dir.join("nectarlink.db").exists());
        // A second launch changes nothing.
        assert_eq!(default_data_dir_in(base.path()), dir);
        assert_eq!(read(&dir.join("identity.key")), "the key");
    }

    #[test]
    fn a_mintaka_folder_is_taken_over_too() {
        let base = tempfile::tempdir().unwrap();
        old_install(base.path(), "Mintaka");
        let dir = default_data_dir_in(base.path());
        assert_eq!(read(&dir.join("identity.key")), "the key");
        assert_eq!(read(&dir.join("zorya.db")), "database");
        assert!(!base.path().join("Mintaka").exists());
    }

    #[test]
    fn an_empty_new_folder_gives_way_to_the_old_one() {
        let base = tempfile::tempdir().unwrap();
        old_install(base.path(), "Nectarlink");
        fs::create_dir_all(base.path().join("Zorya")).unwrap();
        let dir = default_data_dir_in(base.path());
        assert_eq!(read(&dir.join("identity.key")), "the key");
    }

    #[test]
    fn when_both_hold_data_what_is_missing_is_copied_and_nothing_overwritten() {
        let base = tempfile::tempdir().unwrap();
        old_install(base.path(), "Nectarlink");
        // The new build already ran once and made its own settings.
        write(&base.path().join("Zorya").join("desktop-settings.json"), "new settings");
        let dir = default_data_dir_in(base.path());
        assert_eq!(read(&dir.join("desktop-settings.json")), "new settings", "never overwritten");
        assert_eq!(read(&dir.join("identity.key")), "the key", "the identity still comes over");
        assert_eq!(read(&dir.join("deck.json")), "deck");
        assert_eq!(read(&dir.join("zorya.db")), "database");
        // The original is put aside, not deleted, and doesn't merge again.
        assert!(!base.path().join("Nectarlink").exists());
        assert_eq!(read(&base.path().join("Nectarlink.migrated").join("identity.key")), "the key");
        fs::remove_file(dir.join("deck.json")).unwrap();
        default_data_dir_in(base.path());
        assert!(!dir.join("deck.json").exists(), "a deleted file doesn't come back");
    }

    #[test]
    fn a_fresh_install_and_a_current_one_are_left_alone() {
        let base = tempfile::tempdir().unwrap();
        let dir = default_data_dir_in(base.path());
        assert_eq!(dir, base.path().join("Zorya"));
        assert!(!dir.exists(), "nothing is created here; the app does that");
        write(&dir.join("identity.key"), "current");
        write(&dir.join("zorya.db"), "current database");
        write(&dir.join("nectarlink.db"), "an old database beside it");
        default_data_dir_in(base.path());
        assert_eq!(read(&dir.join("identity.key")), "current");
        assert_eq!(read(&dir.join("zorya.db")), "current database", "the new database wins");
        assert_eq!(read(&dir.join("nectarlink.db")), "an old database beside it", "and the old is kept");
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_old_folder_is_left_where_it_is() {
        let base = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        write(&elsewhere.path().join("identity.key"), "the key");
        std::os::unix::fs::symlink(elsewhere.path(), base.path().join("Nectarlink")).unwrap();
        let dir = default_data_dir_in(base.path());
        assert!(!dir.exists());
        assert_eq!(read(&elsewhere.path().join("identity.key")), "the key");
    }
}
