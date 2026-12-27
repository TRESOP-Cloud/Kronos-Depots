use crate::Fail;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const VERSION: &str = "3.4.0";
pub const SHA256: &str = "6281279efce8f1e20db9532a58e42382f81afb9e3827a8b965ffcb43fbe4531f";

#[cfg(windows)]
const EXE: &str = "DepotDownloader.exe";
#[cfg(not(windows))]
const EXE: &str = "DepotDownloader";

pub fn path(home: &Path) -> PathBuf {
    home.join("DepotDownloader").join(EXE)
}

pub fn sha256(p: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn check(p: &Path) -> Result<(), Fail> {
    if !p.is_file() {
        return Err(Fail::new("tool_missing"));
    }
    match sha256(p) {
        Ok(h) if h == SHA256 => Ok(()),
        Ok(_) => Err(Fail::new("tool_changed")),
        Err(_) => Err(Fail::new("tool_blocked")),
    }
}

pub fn place(p: &Path, data: &[u8]) -> std::io::Result<()> {
    if std::fs::read(p).is_ok_and(|old| old == data) {
        return Ok(());
    }
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = p.with_extension("part");
    let mut f = std::fs::File::create(&part)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&part, p)
}

pub fn unpack(p: &Path, data: &[u8]) -> Result<(), Fail> {
    if check(p).is_ok() {
        return Ok(());
    }
    place(p, data).map_err(|e| match e.raw_os_error() {
        Some(39) | Some(112) if cfg!(windows) => Fail::new("disk_full"),
        Some(5) | Some(32) | Some(225) | Some(226) if cfg!(windows) => Fail::new("tool_blocked"),
        _ => Fail::with("tool_start", &[&e.to_string()]),
    })?;
    check(p)
}

pub fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    c.current_dir(exe.parent().unwrap_or(Path::new(".")));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_only_the_official_file() {
        let home = std::env::temp_dir().join(format!("tool_{}", std::process::id()));
        let p = path(&home);
        assert_eq!(unpack(&p, b"something else").unwrap_err().code, "tool_changed");
        assert_eq!(std::fs::read(&p).unwrap(), b"something else");
        place(&p, b"new").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"new");
        assert!(!p.with_extension("part").exists());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
