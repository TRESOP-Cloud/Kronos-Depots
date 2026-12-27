use std::path::{Path, PathBuf};
use std::process::Child;

fn env_dirs(names: &[&str]) -> Vec<PathBuf> {
    names.iter().filter_map(std::env::var_os).map(PathBuf::from).filter(|p| !p.as_os_str().is_empty()).collect()
}

pub fn system_folders() -> Vec<PathBuf> {
    env_dirs(&["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"])
}

pub fn personal_folders() -> Vec<PathBuf> {
    let mut v = known_folders();
    for base in env_dirs(&["USERPROFILE", "PUBLIC"]) {
        v.push(base.join("Desktop"));
        v.push(base.join("Documents"));
    }
    v
}

#[cfg(windows)]
mod os {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE};
    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetVolumeInformationW, GetVolumePathNameW};
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    use windows_sys::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_WITH_ALTERED_SEARCH_PATH};
    use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
    use windows_sys::Win32::System::Threading::{CreateMutexW, GetProcessIoCounters, IO_COUNTERS};
    use windows_sys::Win32::UI::Shell::{
        FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_PublicDesktop, FOLDERID_PublicDocuments, SHGetKnownFolderPath, ShellExecuteW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, MessageBoxW, SetForegroundWindow, ShowWindow, MB_ICONERROR, SW_RESTORE, SW_SHOWNORMAL,
    };

    fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain(Some(0)).collect()
    }

    pub fn known_folders() -> Vec<PathBuf> {
        let mut v = vec![];
        for id in [&FOLDERID_Desktop, &FOLDERID_Documents, &FOLDERID_PublicDesktop, &FOLDERID_PublicDocuments] {
            let mut out: windows_sys::core::PWSTR = std::ptr::null_mut();
            unsafe {
                if SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut out) == 0 && !out.is_null() {
                    let mut n = 0;
                    while *out.add(n) != 0 {
                        n += 1;
                    }
                    v.push(PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(out, n))));
                }
                CoTaskMemFree(out as _);
            }
        }
        v
    }

    pub fn load(p: &Path) -> std::io::Result<()> {
        let h = unsafe { LoadLibraryExW(wide(p).as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
        if h.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn free_space(p: &Path) -> Option<u64> {
        let mut free = 0u64;
        let ok = unsafe { GetDiskFreeSpaceExW(wide(p).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
        (ok != 0).then_some(free)
    }

    pub fn volume(p: &Path) -> Option<(String, String)> {
        let mut root = [0u16; 512];
        let mut kind = [0u16; 64];
        unsafe {
            if GetVolumePathNameW(wide(p).as_ptr(), root.as_mut_ptr(), root.len() as u32) == 0 {
                return None;
            }
            let none = std::ptr::null_mut();
            if GetVolumeInformationW(root.as_ptr(), none, 0, none as _, none as _, none as _, kind.as_mut_ptr(), kind.len() as u32) == 0 {
                return None;
            }
        }
        let s = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
        Some((s(&root), s(&kind)))
    }

    pub fn in_use(p: &Path) -> bool {
        matches!(std::fs::OpenOptions::new().write(true).open(p), Err(e) if e.raw_os_error() == Some(32))
    }

    pub struct Leash(HANDLE);
    unsafe impl Send for Leash {}
    impl Leash {
        pub fn new() -> Option<Leash> {
            unsafe {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if job.is_null() {
                    return None;
                }
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let size = std::mem::size_of_val(&info) as u32;
                SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as _, size);
                Some(Leash(job))
            }
        }
        pub fn hold(&self, c: &Child) {
            unsafe { AssignProcessToJobObject(self.0, c.as_raw_handle() as _) };
        }
    }
    impl Drop for Leash {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    pub fn disk_use(c: &Child) -> Option<(u64, u64)> {
        let mut io: IO_COUNTERS = unsafe { std::mem::zeroed() };
        let ok = unsafe { GetProcessIoCounters(c.as_raw_handle() as _, &mut io) };
        (ok != 0).then_some((io.ReadTransferCount, io.WriteTransferCount))
    }

    pub fn stay_awake(on: bool) {
        unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
    }

    pub fn first_copy(title: &str) -> bool {
        unsafe {
            let m = CreateMutexW(std::ptr::null(), 0, wide("Local\\KronosInstaller").as_ptr());
            if m.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
                return true;
            }
            let w = FindWindowW(std::ptr::null(), wide(title).as_ptr());
            if !w.is_null() {
                ShowWindow(w, SW_RESTORE);
                SetForegroundWindow(w);
            }
            false
        }
    }

    pub fn message(title: &str, text: &str) {
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(title).as_ptr(), MB_ICONERROR) };
    }

    pub fn open(target: &std::ffi::OsStr) -> bool {
        let none = std::ptr::null();
        unsafe { ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(), wide(target).as_ptr(), none, none, SW_SHOWNORMAL) as isize > 32 }
    }
}

#[cfg(not(windows))]
mod os {
    use super::*;

    pub fn known_folders() -> Vec<PathBuf> {
        vec![]
    }
    pub fn free_space(_: &Path) -> Option<u64> {
        None
    }
    pub fn volume(_: &Path) -> Option<(String, String)> {
        None
    }
    pub fn in_use(_: &Path) -> bool {
        false
    }
    pub struct Leash;
    impl Leash {
        pub fn new() -> Option<Leash> {
            Some(Leash)
        }
        pub fn hold(&self, _: &Child) {}
    }
    pub fn disk_use(c: &Child) -> Option<(u64, u64)> {
        let text = std::fs::read_to_string(format!("/proc/{}/io", c.id())).ok()?;
        let of = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.trim().parse().ok());
        Some((of("rchar:")?, of("wchar:")?))
    }
    pub fn stay_awake(_: bool) {}
    pub fn first_copy(_: &str) -> bool {
        true
    }
    pub fn message(title: &str, text: &str) {
        eprintln!("{title}: {text}");
    }
    pub fn open(target: &std::ffi::OsStr) -> bool {
        std::process::Command::new("xdg-open").arg(target).spawn().is_ok()
    }
}

pub use os::*;

pub fn small_files_only(p: &Path) -> bool {
    volume(p).is_some_and(|(_, kind)| kind.to_uppercase().starts_with("FAT"))
}
