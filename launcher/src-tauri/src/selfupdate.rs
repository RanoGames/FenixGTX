// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep a restorable image until the replacement has started. No command interpreter.
use std::{
    fs, io,
    os::windows::fs::OpenOptionsExt,
    path::Path,
    time::{Duration, Instant},
};
const DELETE: u32 = 0x10000;

pub fn retry<T>(mut operation: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match operation() {
            Err(e)
                if matches!(e.raw_os_error(), Some(5 | 32 | 33)) && Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(150))
            }
            result => return result,
        }
    }
}
fn move_file(a: &Path, b: &Path) -> io::Result<()> {
    retry(|| fs::rename(a, b))
}
fn replace(
    current: &Path,
    new: &Path,
    start: impl FnOnce() -> io::Result<()>,
) -> Result<(), String> {
    let old = current.with_extension("exe.old");
    retry(|| fs::OpenOptions::new().access_mode(DELETE).open(new))
        .map_err(|e| format!("File locked: {e}"))?;
    move_file(current, &old).map_err(|e| format!("Launcher locked: {e}"))?;
    if let Err(e) = move_file(new, current).and_then(|_| start()) {
        // Windows rename with replacement restores the original in one filesystem operation.
        move_file(&old, current)
            .map_err(|why| format!("{e}. Restore {} manually: {why}", old.display()))?;
        return Err(format!("Update rolled back: {e}"));
    }
    Ok(())
}
pub fn install(new: &Path) -> Result<(), String> {
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    replace(&current, new, || {
        retry(|| std::process::Command::new(&current).spawn()).map(|_| ())
    })
}
pub fn cleanup() {
    if let Ok(current) = std::env::current_exe() {
        let old = current.with_extension("exe.old");
        if old.is_file() {
            std::thread::spawn(move || {
                let _ = retry(|| fs::remove_file(&old));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_start_rolls_back() {
        let d = tempfile::tempdir().unwrap();
        let cur = d.path().join("a.exe");
        let new = d.path().join("b.exe");
        fs::write(&cur, b"old").unwrap();
        fs::write(&new, b"new").unwrap();
        assert!(replace(&cur, &new, || Err(io::Error::other("test"))).is_err());
        assert_eq!(fs::read(cur).unwrap(), b"old");
    }
    #[test]
    fn transient_lock() {
        let mut attempts = 0;
        retry(|| {
            attempts += 1;
            if attempts == 1 {
                Err(io::Error::from_raw_os_error(32))
            } else {
                Ok(())
            }
        })
        .unwrap();
        assert_eq!(attempts, 2)
    }
}
