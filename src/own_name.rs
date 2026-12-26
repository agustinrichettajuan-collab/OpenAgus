//! Open Agus under a name of its own on Windows. Up to 0.8.1 its file was `openmapper.exe`, as
//! the openMapper's it is made from: the one was opened for the other. Started under that name
//! (an older version's update puts the new program in its own place), it takes the name
//! `OpenAgus.exe` and starts again; the shortcuts to it follow, and the desktop gets one the
//! first time.

use std::path::{Path, PathBuf};

pub const FILE: &str = "OpenAgus.exe";
pub const WAS: &str = "openmapper.exe";

/// The program's file given its own name, if it has the old one: where it is then. Left alone
/// where there is one of that name beside it, or the folder cannot be written to.
fn take_name(exe: &Path) -> Option<PathBuf> {
    if !exe.file_name()?.to_str()?.eq_ignore_ascii_case(WAS) {
        return None;
    }
    let new = exe.with_file_name(FILE);
    if new.exists() {
        return None;
    }
    match std::fs::rename(exe, &new) {
        Ok(()) => Some(new),
        Err(e) => {
            log::warn!("{} stays as it is: {e}", exe.display());
            None
        }
    }
}

/// Called at the start of the program with a window, before anything is opened.
pub fn settle() {
    if !cfg!(windows) || cfg!(debug_assertions) || std::env::var_os("OPENMAPPER_SHOT").is_some() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    if let Some(new) = take_name(&exe) {
        // (a running program goes on under the path it was started from: started again)
        match std::process::Command::new(&new).args(std::env::args_os().skip(1)).env("OPENAGUS_WAS", &exe).spawn() {
            Ok(_) => std::process::exit(0),
            Err(e) => {
                log::warn!("{}: {e}", new.display());
                let _ = std::fs::rename(&new, &exe);
                return;
            }
        }
    }
    if exe.file_name().is_some_and(|n| n.eq_ignore_ascii_case(FILE)) {
        shortcuts(&exe);
    }
}

/// The shortcuts looked after when the program is somewhere else than the last time.
fn shortcuts(exe: &Path) {
    let note = crate::install::openomsi_data_dir().join("openagus_place.txt");
    let last = std::fs::read_to_string(&note).ok();
    let was = std::env::var_os("OPENAGUS_WAS");
    if last.as_deref() == Some(&*exe.to_string_lossy()) && was.is_none() {
        return;
    }
    let mut c = std::process::Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-Command", include_str!("../tools/windows/shortcut.ps1")]);
    // (only the first time: one that was thrown away is not put back)
    c.env("OA_EXE", exe).env("OA_WAS", was.unwrap_or_default()).env("OA_MAKE", if last.is_none() { "1" } else { "0" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // (no console window)
    }
    match c.spawn() {
        Ok(_) => {
            let _ = std::fs::create_dir_all(crate::install::openomsi_data_dir());
            let _ = std::fs::write(&note, exe.to_string_lossy().as_bytes());
        }
        Err(e) => log::warn!("shortcuts: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_takes_its_name_once() {
        let d = std::env::temp_dir().join(format!("openagus-name-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let old = d.join(WAS);
        std::fs::write(&old, "one").unwrap();
        assert_eq!(take_name(&old), Some(d.join(FILE)));
        assert!(!old.exists());
        assert_eq!(take_name(&d.join(FILE)), None, "it has it");
        // another beside it is not written over
        std::fs::write(&old, "two").unwrap();
        assert_eq!(take_name(&old), None);
        assert_eq!(std::fs::read_to_string(d.join(FILE)).unwrap(), "one");
        std::fs::write(d.join("other.exe"), "").unwrap();
        assert_eq!(take_name(&d.join("other.exe")), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
