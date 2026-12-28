//! Per-user login preference; read the OS entry rather than mirroring it in config.json.
#[cfg(target_os = "linux")]
pub use linux::{desktop, enabled, set};
#[cfg(windows)]
pub use win::{enabled, set};

#[cfg(target_os = "linux")]
mod linux {
    use std::{
        env, fs,
        io::{self, Write},
        path::{Path, PathBuf},
    };
    const MARK: &str = "X-Momo-Managed=true";
    fn path() -> io::Result<PathBuf> {
        let root = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|v| PathBuf::from(v).join(".config")))
            .ok_or_else(|| io::Error::other("Missing config directory"))?;
        Ok(root.join("autostart/momo-app.desktop"))
    }
    pub fn desktop(exe: &Path) -> io::Result<String> {
        let name = exe
            .to_str()
            .filter(|s| exe.is_absolute() && !s.chars().any(char::is_control))
            .ok_or_else(|| io::Error::other("Invalid executable path"))?;
        // Desktop Entry string escaping is decoded before Exec argument parsing.
        let mut arg = String::new();
        for c in name.chars() {
            match c {
                '%' => arg.push_str("%%"),
                '\\' => arg.push_str(r"\\\\"),
                '"' | '$' | '`' => {
                    arg.push_str(r"\\");
                    arg.push(c)
                }
                _ => arg.push(c),
            }
        }
        let template = include_str!("../../../integrations/desktop/momo-app.desktop");
        Ok(format!(
            "{}\n{MARK}\n",
            template
                .trim_end()
                .replace("Exec=momo-app", &format!("Exec=\"{arg}\""))
        ))
    }
    pub(super) fn managed(file: &Path) -> io::Result<bool> {
        match fs::read_to_string(file) {
            Ok(s) if s.lines().any(|l| l == MARK) => Ok(true),
            Ok(_) => Err(io::Error::other("Existing launch entry managed externally")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }
    pub(super) fn update(file: &Path, on: bool) -> io::Result<()> {
        if managed(file)? == on {
            return Ok(());
        }
        if !on {
            return fs::remove_file(file);
        }
        let exe = env::current_exe()?;
        fs::metadata(&exe)?;
        let entry = desktop(&exe)?;
        fs::create_dir_all(file.parent().unwrap())?;
        let mut f = fs::File::create_new(file)?;
        if let Err(e) = f.write_all(entry.as_bytes()) {
            let _ = fs::remove_file(file);
            return Err(e);
        }
        Ok(())
    }
    pub fn enabled() -> io::Result<bool> {
        managed(&path()?)
    }
    pub fn set(on: bool) -> io::Result<()> {
        update(&path()?, on)
    }
}

#[cfg(windows)]
mod win {
    use std::{io, os::windows::ffi::OsStrExt, ptr};
    use windows_sys::{
        core::w,
        Win32::{Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*},
    };
    const KEY: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const NAME: *const u16 = w!("Momo Living Notch");
    fn check(code: u32) -> io::Result<()> {
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code as i32))
        }
    }
    pub fn enabled() -> io::Result<bool> {
        let mut size = 0;
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                KEY,
                NAME,
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut size,
            )
        };
        if result == ERROR_FILE_NOT_FOUND {
            return Ok(false);
        }
        check(result)?;
        Ok(true)
    }
    pub fn set(on: bool) -> io::Result<()> {
        if !on {
            return check(unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME) });
        }
        let mut cmd = vec![34u16];
        cmd.extend(std::env::current_exe()?.as_os_str().encode_wide());
        cmd.extend([34, 0]);
        if cmd.len() > 260 {
            return Err(io::Error::other("Move Momo to a shorter path"));
        }
        check(unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                KEY,
                NAME,
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        })
    }
}
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::linux::*;
    use std::{fs, path::Path};
    #[test]
    fn launcher_quotes_absolute_paths() {
        let s = desktop(Path::new("/home/Me 100%/momo-app")).unwrap();
        assert!(s.contains("Exec=\"/home/Me 100%%/momo-app\"\n"));
        assert!(s.contains("Terminal=false"));
        assert!(desktop(Path::new("/bin/a\nExec=x")).is_err());
    }
    #[test]
    fn login_entry_roundtrip_preserves_foreign_entries() {
        let dir = std::env::temp_dir().join(format!("momo-login-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("momo-app.desktop");
        assert!(!managed(&file).unwrap());
        update(&file, true).unwrap();
        assert!(managed(&file).unwrap());
        update(&file, false).unwrap();
        assert!(!file.exists());
        fs::write(&file, "custom").unwrap();
        assert!(update(&file, false).is_err());
        assert!(update(&file, true).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "custom");
        fs::remove_dir_all(dir).unwrap();
    }
}
