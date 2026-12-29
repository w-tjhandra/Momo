use std::{fs::File, fs::TryLockError, io, path::Path};

#[cfg(windows)]
fn session_key() -> io::Result<u64> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn ProcessIdToSessionId(pid: u32, session: *mut u32) -> i32;
    }
    let mut id = 0;
    // SAFETY: output points to a writable DWORD for the duration of the call.
    if unsafe { ProcessIdToSessionId(std::process::id(), &mut id) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(id.into())
}

#[cfg(not(windows))]
fn session_key() -> io::Result<u64> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut key = DefaultHasher::new();
    #[cfg(target_os = "linux")]
    // SAFETY: geteuid takes no arguments and cannot fail.
    unsafe { libc::geteuid() }.hash(&mut key);
    // Match main.rs: prefer X11/XWayland. Launchers may omit XDG_SESSION_ID.
    for name in ["DISPLAY", "WAYLAND_DISPLAY", "XDG_SESSION_ID"] {
        if let Some(value) = std::env::var_os(name).filter(|v| !v.is_empty()) {
            value.hash(&mut key);
            break;
        }
    }
    Ok(key.finish())
}

pub fn claim() -> io::Result<Option<File>> {
    acquire(&momo_core::config_dir(), session_key()?)
}

fn acquire(dir: &Path, session: u64) -> io::Result<Option<File>> {
    std::fs::create_dir_all(dir)?;
    // Never unlink: all contenders must lock the same file, even after a crash.
    let file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(format!("instance-{session}.lock")))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn launcher_and_terminal_share_display_lock() {
    if std::env::var_os("MOMO_LOCK_PROBE").is_some() {
        println!("key={}", session_key().unwrap());
        return;
    }
    let probe = |session: &str, wayland: &str| {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "instance::launcher_and_terminal_share_display_lock",
                "--nocapture",
            ])
            .env("MOMO_LOCK_PROBE", "1")
            .env("DISPLAY", ":0")
            .env("WAYLAND_DISPLAY", wayland)
            .env("XDG_SESSION_ID", session)
            .output()
            .unwrap();
        assert!(result.status.success());
        let out = String::from_utf8(result.stdout).unwrap();
        out.split_once("key=")
            .unwrap()
            .1
            .lines()
            .next()
            .unwrap()
            .to_owned()
    };
    assert_eq!(probe("3", ""), probe("", ""));
    assert_eq!(probe("", "wayland-0"), probe("", ""));
}

#[test]
fn instance_excludes_duplicates_but_not_other_sessions_or_profiles() {
    let root = std::env::temp_dir().join(format!("momo-instance-{}", std::process::id()));
    let other = root.join("other");
    std::fs::create_dir(&root).unwrap();
    let owner = acquire(&root, 1).unwrap().unwrap();
    assert!(acquire(&root, 2).unwrap().is_some());
    assert!(acquire(&other, 1).unwrap().is_some());
    assert!(acquire(&root, 1).unwrap().is_none());
    drop(owner);
    assert!(acquire(&root, 1).unwrap().is_some());
    std::fs::remove_dir_all(root).unwrap();
}
