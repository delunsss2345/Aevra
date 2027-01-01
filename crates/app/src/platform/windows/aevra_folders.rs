// Copyright (C) 2027 Aevra contributors
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Aevra's explicit, opt-in, per-user folder default. No startup side effects.
//! A single journal is shared across Aevra installations, separate from Arke.
//! The lock is released by Windows even if the app exits unexpectedly.

use arke_core::folder_handler::{
    Error,
    aevra::{self, Journal, Status, Store},
};
use arke_platform::windows::registry::UserRegistry;
use std::{
    fs::{self, File, OpenOptions},
    path::{Path, PathBuf},
    process::ExitCode,
};

const MARKER: &str = "aevra-installed.txt";
const TOKEN: &str = "Aevra installed preview";
const JOURNAL: &str = "folder-default-backup.json";

fn fs_error(e: std::io::Error) -> Error {
    Error::Backup(e.to_string())
}

fn location() -> Result<PathBuf, Error> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| Error::Backup("LOCALAPPDATA unavailable".into()))?;
    Ok(root.join("Aevra").join("Integration"))
}

struct Disk(PathBuf);
impl Store for Disk {
    fn load(&self) -> Result<Option<Journal>, Error> {
        let bytes = match fs::read(&self.0) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(fs_error(e)),
        };
        serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| Error::Backup(format!("Aevra backup cannot be read: {e}")))
    }
    fn save(&self, j: &Journal) -> Result<(), Error> {
        let bytes = serde_json::to_vec_pretty(j).map_err(|e| Error::Backup(e.to_string()))?;
        arke_core::fs::replace_file(&self.0, &self.0.with_extension("json.tmp"), bytes)
            .map_err(fs_error)
    }
    fn remove(&self) -> Result<(), Error> {
        match fs::remove_file(&self.0) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(fs_error(e)),
        }
    }
}

fn exe() -> Result<PathBuf, Error> {
    crate::paths::own_exe().map_err(fs_error)
}

/// Only the per-user installer offers activation, not files copied into a temporary folder.
pub(crate) fn installed() -> bool {
    crate::paths::PREVIEW_ONLY
        && exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.join(MARKER)))
            .and_then(|p| fs::read_to_string(p).ok())
            .is_some_and(|s| s.trim() == TOKEN)
}

fn lock(root: &Path) -> Result<File, Error> {
    fs::create_dir_all(root).map_err(fs_error)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join("folder-default.lock"))
        .map_err(fs_error)?;
    file.try_lock()
        .map_err(|e| Error::Backup(format!("Aevra integration is busy: {e}")))?;
    Ok(file)
}

/// Read only: opening Settings is never consent to register.
pub(crate) fn status() -> Result<Status, Error> {
    if cfg!(test) {
        return Ok(Status::Off);
    }
    let root = location()?;
    aevra::status(&UserRegistry, &Disk(root.join(JOURNAL)), &exe()?)
}

fn notify_shell() {
    use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    // SAFETY: a no-item association-changed notification, as prescribed by Windows.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Called solely from the explicit Settings button or a restore helper.
pub(crate) fn change(enable: bool, only_current: bool) -> Result<(), Error> {
    if !crate::paths::PREVIEW_ONLY || cfg!(test) {
        return Err(Error::Registry(
            "Aevra integration is unavailable in this build.".into(),
        ));
    }
    if enable && !installed() {
        return Err(Error::Registry(
            "Install Aevra before making it the default folder opener.".into(),
        ));
    }
    let root = location()?;
    let _guard = lock(&root)?;
    let disk = Disk(root.join(JOURNAL));
    let exe = exe()?;
    let result = if enable {
        aevra::enable(&UserRegistry, &disk, &exe)
    } else {
        aevra::restore(&UserRegistry, &disk, only_current.then_some(exe.as_path()))
    };
    notify_shell();
    result
}

/// Recovery CLI and installer cleanup. Never enables integration from the command line.
pub(crate) fn run_cli(args: &[String]) -> Option<ExitCode> {
    let only_current = match args.get(1).map(String::as_str) {
        Some("--aevra-restore-folders") => false,
        Some("--aevra-restore-owned-folders") => true,
        _ => return None,
    };
    Some(match change(false, only_current) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Aevra: {e}");
            ExitCode::FAILURE
        }
    })
}
