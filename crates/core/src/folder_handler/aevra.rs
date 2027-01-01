// Copyright (C) 2027 Aevra contributors
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Opt-in per-user default verb for filesystem directories and drives.
//! Unlike Arke's integration, this never writes Folder's stock verbs, CLSIDs,
//! machine-wide registration, or another application's settings. The caller
//! serializes operations and persists the complete journal before any write.

use super::{Error, RegValue, Registry};
use serde::{Deserialize, Serialize};
use std::path::Path;

const VERB: &str = "Aevra.Open";
const CLASSES: [&str; 2] = [r"Software\Classes\Directory", r"Software\Classes\Drive"];

/// One exact registry value, including the old type and bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    key: String,
    before: Option<RegValue>,
    after: RegValue,
}

/// Durable undo information, independent of any Arke registry backup.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    version: u32,
    owner: String,
    entries: Vec<Entry>,
    created_keys: Vec<String>,
}

impl Journal {
    /// Exact executable that owns the integration.
    pub fn owner(&self) -> &str {
        &self.owner
    }
}

/// Storage must fail closed for unreadable or malformed data and save atomically.
pub trait Store {
    fn load(&self) -> Result<Option<Journal>, Error>;
    fn save(&self, journal: &Journal) -> Result<(), Error>;
    fn remove(&self) -> Result<(), Error>;
}

/// What the recorded registration looked like on the latest read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Off,
    Active,
    Partial,
    OtherOwner,
    Untracked,
}

fn refused(reason: impl Into<String>) -> Error {
    Error::Registry(reason.into())
}

fn specs(exe: &Path) -> Result<Vec<(String, RegValue)>, Error> {
    let text = exe
        .to_str()
        .ok_or_else(|| Error::NotAnExe(exe.display().to_string()))?;
    if !exe.is_absolute()
        || text.contains(['"', '\0'])
        || !exe
            .file_name()
            .and_then(|p| p.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case("Aevra.exe"))
    {
        return Err(Error::NotAnExe(text.to_owned()));
    }
    let mut values = Vec::new();
    // Make both complete commands before changing either default verb.
    for class in CLASSES {
        let verb = format!(r"{class}\shell\{VERB}");
        values.push((
            format!(r"{verb}\command"),
            RegValue::sz(&format!(r#""{text}" "%1""#)),
        ));
        values.push((verb, RegValue::sz("Open in Aevra")));
    }
    for class in CLASSES {
        values.push((format!(r"{class}\shell"), RegValue::sz(VERB)));
    }
    Ok(values)
}

fn possible_keys() -> Vec<String> {
    CLASSES
        .iter()
        .flat_map(|class| {
            let shell = format!(r"{class}\shell");
            let verb = format!(r"{shell}\{VERB}");
            [
                class.to_string(),
                shell,
                verb.clone(),
                format!(r"{verb}\command"),
            ]
        })
        .collect()
}

fn validate(j: &Journal) -> Result<(), Error> {
    let expected = specs(Path::new(j.owner()))?;
    if j.version != 1
        || j.entries.len() != expected.len()
        || !j
            .entries
            .iter()
            .zip(expected)
            .all(|(e, (k, v))| e.key == k && e.after == v)
        || j.created_keys.iter().any(|k| !possible_keys().contains(k))
    {
        return Err(Error::Backup(
            "Aevra registration journal is invalid".into(),
        ));
    }
    Ok(())
}

fn untracked(reg: &dyn Registry) -> Result<bool, Error> {
    for class in CLASSES {
        let shell = format!(r"{class}\shell");
        if reg.read(&shell, "")? == Some(RegValue::sz(VERB))
            || reg.key_exists(&format!(r"{shell}\{VERB}"))?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Read only; do not assume a registration is active just because a setting says so.
pub fn status(reg: &dyn Registry, store: &dyn Store, exe: &Path) -> Result<Status, Error> {
    let Some(j) = store.load()? else {
        return Ok(if untracked(reg)? {
            Status::Untracked
        } else {
            Status::Off
        });
    };
    validate(&j)?;
    if Path::new(j.owner()) != exe {
        return Ok(Status::OtherOwner);
    }
    for entry in &j.entries {
        if reg.read(&entry.key, "")? != Some(entry.after.clone()) {
            return Ok(Status::Partial);
        }
    }
    Ok(Status::Active)
}

/// Save every prior value before the first write, then activate atomically as far as Windows'
/// registry API allows. A failed or interrupted operation has a journal for recovery.
pub fn enable(reg: &dyn Registry, store: &dyn Store, exe: &Path) -> Result<(), Error> {
    let plan = specs(exe)?;
    let journal = if let Some(j) = store.load()? {
        validate(&j)?;
        if Path::new(j.owner()) != exe {
            return Err(refused(
                "Another Aevra installation owns the folder registration; restore it first.",
            ));
        }
        j
    } else {
        if untracked(reg)? {
            return Err(refused(
                "Untracked Aevra registration; refusing to overwrite it without its backup.",
            ));
        }
        let mut entries = Vec::new();
        for (key, after) in plan {
            let before = reg.read(&key, "")?;
            entries.push(Entry { key, before, after });
        }
        let mut created_keys = Vec::new();
        for key in possible_keys() {
            if !reg.key_exists(&key)? {
                created_keys.push(key);
            }
        }
        let j = Journal {
            version: 1,
            owner: exe.to_str().expect("validated UTF-8").to_owned(),
            entries,
            created_keys,
        };
        store.save(&j)?;
        j
    };
    // Before writing, verify no foreign modification since journal creation.
    for e in &journal.entries {
        let current = reg.read(&e.key, "")?;
        if current != e.before && current != Some(e.after.clone()) {
            return Err(refused(
                "The folder association changed elsewhere; restore before enabling again.",
            ));
        }
    }
    for e in &journal.entries {
        let result = (|| {
            let current = reg.read(&e.key, "")?;
            if current == Some(e.after.clone()) {
                return Ok(());
            }
            if current != e.before {
                return Err(refused("The folder association changed while enabling."));
            }
            reg.write(&e.key, "", &e.after)
        })();
        if let Err(err) = result {
            // Attempt exact rollback. If rollback fails the journal stays for retry.
            if let Err(rollback) = restore(reg, store, None) {
                return Err(refused(format!(
                    "{err}; rollback also failed: {rollback}; use Restore."
                )));
            }
            return Err(err);
        }
    }
    Ok(())
}

/// Restore only exact values written by this journal. Newer choices remain untouched.
/// An uninstaller passes its own exe; it must never unregister a newer installation.
pub fn restore(
    reg: &dyn Registry,
    store: &dyn Store,
    only_owner: Option<&Path>,
) -> Result<(), Error> {
    let Some(j) = store.load()? else {
        if untracked(reg)? {
            return Err(refused(
                "Aevra registration exists without a backup; refusing destructive cleanup.",
            ));
        }
        return Ok(());
    };
    validate(&j)?;
    if only_owner.is_some_and(|exe| Path::new(j.owner()) != exe) {
        return Ok(());
    }
    // Defaults are at the end of the plan, so restore them before removing commands.
    for e in j.entries.iter().rev() {
        if reg.read(&e.key, "")? != Some(e.after.clone()) {
            continue;
        }
        match &e.before {
            Some(old) => reg.write(&e.key, "", old)?,
            None => reg.delete_value(&e.key, "")?,
        }
    }
    // Only keys absent before enabling, deepest first, and only when empty.
    let mut created = j.created_keys.clone();
    created.sort_by_key(|k| std::cmp::Reverse(k.len()));
    for key in created {
        reg.delete_key_if_empty(&key)?;
    }
    // An active default pointing to our now-removed verb is never acceptable.
    for class in CLASSES {
        let shell = format!(r"{class}\shell");
        if reg.read(&shell, "")? == Some(RegValue::sz(VERB)) {
            return Err(refused("Aevra is still the default verb; backup retained."));
        }
    }
    store.remove()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder_handler::MemoryRegistry;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Memory(Mutex<Option<Journal>>);
    impl Store for Memory {
        fn load(&self) -> Result<Option<Journal>, Error> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, j: &Journal) -> Result<(), Error> {
            *self.0.lock().unwrap() = Some(j.clone());
            Ok(())
        }
        fn remove(&self) -> Result<(), Error> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }
    fn exe() -> std::path::PathBuf {
        #[cfg(windows)]
        {
            r"C:\Aevra Preview\Aevra.exe".into()
        }
        #[cfg(not(windows))]
        {
            "/opt/Aevra Preview/Aevra.exe".into()
        }
    }
    const DIRECTORY: &str = r"Software\Classes\Directory\shell";
    const DRIVE: &str = r"Software\Classes\Drive\shell";
    const COMMAND: &str = r"Software\Classes\Directory\shell\Aevra.Open\command";
    const ARKE: &str = r"Software\Classes\Folder\shell\open\command";

    #[test]
    fn opt_in_and_restore_exact_previous_defaults_without_touching_arke() {
        let reg = MemoryRegistry::default();
        let store = Memory::default();
        let exe = exe();
        reg.put(DIRECTORY, "", "explore");
        reg.put(ARKE, "", "Arke original");
        let before = reg.snapshot();
        assert_eq!(status(&reg, &store, &exe).unwrap(), Status::Off);
        enable(&reg, &store, &exe).unwrap();
        assert_eq!(status(&reg, &store, &exe).unwrap(), Status::Active);
        assert_eq!(reg.text(DIRECTORY, "").as_deref(), Some(VERB));
        assert_eq!(reg.text(DRIVE, "").as_deref(), Some(VERB));
        assert_eq!(
            reg.text(COMMAND, "").unwrap(),
            format!(r#""{}" "%1""#, exe.display())
        );
        assert_eq!(reg.text(ARKE, "").as_deref(), Some("Arke original"));
        restore(&reg, &store, Some(&exe)).unwrap();
        assert_eq!(reg.snapshot(), before);
        assert_eq!(status(&reg, &store, &exe).unwrap(), Status::Off);
    }
    #[test]
    fn repeated_enable_does_not_replace_the_original_backup() {
        let reg = MemoryRegistry::default();
        let store = Memory::default();
        let exe = exe();
        reg.put(DIRECTORY, "", "open");
        enable(&reg, &store, &exe).unwrap();
        let journal = store.load().unwrap();
        let writes = reg.writes();
        enable(&reg, &store, &exe).unwrap();
        assert_eq!(reg.writes(), writes);
        assert_eq!(store.load().unwrap(), journal);
        restore(&reg, &store, Some(&exe)).unwrap();
        assert_eq!(reg.text(DIRECTORY, "").as_deref(), Some("open"));
    }
    #[test]
    fn unrelated_install_cannot_take_over_or_uninstall_active_copy() {
        let reg = MemoryRegistry::default();
        let store = Memory::default();
        let exe = exe();
        let other = exe.parent().unwrap().join("other").join("Aevra.exe");
        enable(&reg, &store, &exe).unwrap();
        assert_eq!(status(&reg, &store, &other).unwrap(), Status::OtherOwner);
        assert!(enable(&reg, &store, &other).is_err());
        restore(&reg, &store, Some(&other)).unwrap();
        assert_eq!(status(&reg, &store, &exe).unwrap(), Status::Active);
        restore(&reg, &store, None).unwrap();
        assert_eq!(status(&reg, &store, &exe).unwrap(), Status::Off);
    }
    #[test]
    fn preserve_new_choices_and_refuse_unknown_registration() {
        let reg = MemoryRegistry::default();
        let store = Memory::default();
        let exe = exe();
        reg.put(DIRECTORY, "", "open");
        enable(&reg, &store, &exe).unwrap();
        reg.put(DIRECTORY, "", "AnotherApp");
        assert_eq!(status(&reg, &store, &exe).unwrap(), Status::Partial);
        assert!(enable(&reg, &store, &exe).is_err());
        restore(&reg, &store, None).unwrap();
        assert_eq!(reg.text(DIRECTORY, "").as_deref(), Some("AnotherApp"));
        reg.put(COMMAND, "", "foreign command");
        assert_eq!(status(&reg, &store, &exe).unwrap(), Status::Untracked);
        assert!(enable(&reg, &store, &exe).is_err());
        assert!(restore(&reg, &store, None).is_err());
        assert_eq!(reg.text(COMMAND, "").as_deref(), Some("foreign command"));
    }
    struct FailOnce {
        inner: MemoryRegistry,
        writes: std::sync::atomic::AtomicUsize,
        fail_on: usize,
    }
    impl Registry for FailOnce {
        fn read(&self, k: &str, v: &str) -> Result<Option<RegValue>, Error> {
            self.inner.read(k, v)
        }
        fn key_exists(&self, k: &str) -> Result<bool, Error> {
            self.inner.key_exists(k)
        }
        fn write(&self, k: &str, v: &str, value: &RegValue) -> Result<(), Error> {
            if self
                .writes
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                == self.fail_on
            {
                return Err(refused("synthetic write failure"));
            }
            self.inner.write(k, v, value)
        }
        fn delete_value(&self, k: &str, v: &str) -> Result<(), Error> {
            self.inner.delete_value(k, v)
        }
        fn delete_key_if_empty(&self, k: &str) -> Result<bool, Error> {
            self.inner.delete_key_if_empty(k)
        }
    }

    #[test]
    fn each_write_failure_rolls_back_previous_default_and_commands() {
        for fail_on in 0..6 {
            let reg = FailOnce {
                inner: MemoryRegistry::default(),
                writes: Default::default(),
                fail_on,
            };
            let store = Memory::default();
            let exe = exe();
            reg.inner.put(DIRECTORY, "", "explore");
            let before = reg.inner.snapshot();
            assert!(enable(&reg, &store, &exe).is_err(), "{fail_on}");
            assert_eq!(reg.inner.snapshot(), before, "{fail_on}");
            assert!(store.load().unwrap().is_none());
        }
    }

    struct BadStore;
    impl Store for BadStore {
        fn load(&self) -> Result<Option<Journal>, Error> {
            Ok(None)
        }
        fn save(&self, _: &Journal) -> Result<(), Error> {
            Err(Error::Backup("disk full".into()))
        }
        fn remove(&self) -> Result<(), Error> {
            Ok(())
        }
    }
    #[test]
    fn backup_failure_prevents_every_registry_write() {
        let reg = MemoryRegistry::default();
        let exe = exe();
        let before = reg.writes();
        assert!(enable(&reg, &BadStore, &exe).is_err());
        assert_eq!(reg.writes(), before);
    }

    #[test]
    fn interrupted_enable_can_undo_partial_writes_and_invalid_journal_is_rejected() {
        let reg = MemoryRegistry::default();
        let store = Memory::default();
        let exe = exe();
        reg.put(DIRECTORY, "", "open");
        enable(&reg, &store, &exe).unwrap();
        // Model an interruption before the drive default was written.
        reg.delete_value(DRIVE, "").unwrap();
        restore(&reg, &store, None).unwrap();
        assert_eq!(reg.text(DIRECTORY, "").as_deref(), Some("open"));
        enable(&reg, &store, &exe).unwrap();
        let mut j = store.load().unwrap().unwrap();
        j.entries[0].key = ARKE.into();
        store.save(&j).unwrap();
        assert!(restore(&reg, &store, None).is_err());
        assert_eq!(reg.text(DIRECTORY, "").as_deref(), Some(VERB));
    }
}
