// SPDX-License-Identifier: GPL-3.0-or-later
//! Where rKey keeps its files, and saving them safely.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const CONFIG_FILE: &str = "config.toml";
pub const STATUS_FILE: &str = "status.json";

/// The folder rKey keeps its files in. Portable mode: a `config.toml` next to
/// `rkey.exe` wins. Otherwise `%APPDATA%\rKey`.
pub fn data_dir(exe_dir: &Path, appdata: Option<&Path>) -> PathBuf {
    if exe_dir.join(CONFIG_FILE).is_file() {
        return exe_dir.to_path_buf();
    }
    match appdata {
        Some(a) => a.join("rKey"),
        None => exe_dir.to_path_buf(),
    }
}

/// The data folder for the running program, from its own path and `%APPDATA%`.
pub fn current_data_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    data_dir(&exe_dir, appdata.as_deref())
}

/// Writes `path` without ever leaving half a file: the new text goes to
/// `<path>.tmp`, the old file is kept as `<path>.bak`, then the new one takes
/// its place.
pub fn save_atomic(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toml.tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(contents.as_bytes())?;
        f.sync_all()?;
    }
    if path.is_file() {
        let _ = fs::copy(path, path.with_extension("toml.bak"));
    }
    // On Windows, std's rename replaces the target (MoveFileExW with
    // MOVEFILE_REPLACE_EXISTING).
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rkey-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn portable_mode_wins() {
        let exe = temp_dir("portable");
        let appdata = temp_dir("appdata");
        assert_eq!(data_dir(&exe, Some(&appdata)), appdata.join("rKey"));
        fs::write(exe.join(CONFIG_FILE), "").unwrap();
        assert_eq!(data_dir(&exe, Some(&appdata)), exe);
    }

    #[test]
    fn save_keeps_a_backup() {
        let d = temp_dir("save");
        let p = d.join("sub").join(CONFIG_FILE);
        save_atomic(&p, "one").unwrap();
        save_atomic(&p, "two").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "two");
        assert_eq!(
            fs::read_to_string(p.with_extension("toml.bak")).unwrap(),
            "one"
        );
        assert!(!p.with_extension("toml.tmp").exists());
    }
}
