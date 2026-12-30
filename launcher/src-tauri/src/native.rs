// SPDX-License-Identifier: GPL-3.0-or-later
//! Track the actual renderer across starter exit and F1 restarts. See Suspect native.rs and Polka.
use std::{
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant, SystemTime},
};
use tauri::{AppHandle, Emitter};
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::CloseHandle,
        System::{Diagnostics::ToolHelp::*, Threading::*},
    },
};
pub static RUNNING: AtomicBool = AtomicBool::new(false);
fn same(p: &Path, q: &Path) -> bool {
    let norm = |x: &Path| {
        fs::canonicalize(x)
            .unwrap_or_else(|_| x.to_owned())
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_lowercase()
    };
    norm(p) == norm(q)
}
fn processes() -> Result<Vec<(u32, u32, PathBuf)>, String> {
    let mut result = vec![];
    // Only query paths of like-named processes. All handles are closed before returning.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).map_err(|e| e.to_string())?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snap, &mut entry);
        while more.is_ok() {
            let name = String::from_utf16_lossy(&entry.szExeFile);
            if name
                .trim_end_matches('\0')
                .eq_ignore_ascii_case("fenix.exe")
            {
                if let Ok(handle) = OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION,
                    false,
                    entry.th32ProcessID,
                ) {
                    let mut buf = vec![0u16; 32768];
                    let mut len = buf.len() as u32;
                    if QueryFullProcessImageNameW(
                        handle,
                        PROCESS_NAME_WIN32,
                        PWSTR(buf.as_mut_ptr()),
                        &mut len,
                    )
                    .is_ok()
                    {
                        result.push((
                            entry.th32ProcessID,
                            entry.th32ParentProcessID,
                            PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])),
                        ))
                    }
                    let _ = CloseHandle(handle);
                }
            }
            more = Process32NextW(snap, &mut entry);
        }
        let _ = CloseHandle(snap);
    }
    Ok(result)
}
fn game(root: &Path, starter: Option<u32>) -> Result<Option<u32>, String> {
    let all = processes()?;
    Ok(all
        .iter()
        .find(|(_, parent, p)| {
            same(p, &root.join("native/fenix.exe"))
                && (Some(*parent) == starter
                    || !all
                        .iter()
                        .any(|(id, _, path)| id == parent && same(path, &root.join("fenix.exe"))))
        })
        .map(|x| x.0))
}
pub fn exclusive(root: &Path) -> Result<File, String> {
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join(".fenix-session.lock"))
        .map_err(|e| e.to_string())?;
    lock.try_lock()
        .map_err(|_| "Fenix GTX · занято / busy".to_string())?;
    if game(root, None)?.is_some() {
        return Err("Игра запущена / Game running".into());
    }
    Ok(lock)
}
fn stop_later(root: &Path) -> Result<(), String> {
    use std::os::windows::fs::OpenOptionsExt;
    let path = root.join("native/preparing.lock");
    let stop = root.join("native/preparing.stop");
    let held = || {
        File::options()
            .read(true)
            .share_mode(7)
            .open(&path)
            .is_err_and(|e| e.raw_os_error() == Some(32))
    };
    if held() {
        fs::write(&stop, []).map_err(|e| e.to_string())?;
        let start = Instant::now();
        while held() && start.elapsed() < Duration::from_secs(20) {
            thread::sleep(Duration::from_millis(250))
        }
        let _ = fs::remove_file(stop);
        if held() {
            return Err("native-later timeout".into());
        }
    }
    Ok(())
}
#[derive(Default)]
struct Pace {
    stage: String,
    start: Option<(Instant, u64)>,
}
impl Pace {
    fn step(&mut self, line: &str) -> Option<serde_json::Value> {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.first() != Some(&"step") || fields.len() < 6 {
            return None;
        }
        let done = fields[4].parse::<u64>().ok()?;
        let total = fields[5].parse::<u64>().ok()?;
        let name = format!("{}/{} {}", fields[1], fields[2], fields[3]);
        if name != self.stage || self.start.is_some_and(|(_, n)| done < n) {
            self.stage = name;
            self.start = Some((Instant::now(), done))
        }
        let (start, n) = self.start?;
        let eta = (done > n && start.elapsed().as_secs() > 0).then(|| {
            (start.elapsed().as_secs_f64() * total.saturating_sub(done) as f64 / (done - n) as f64)
                .ceil() as u64
        });
        Some(
            serde_json::json!({"phase":"prepare","stage":fields[3],"part":fields[1],"parts":fields[2],"percent":if total>0{100.*done.min(total) as f64/total as f64}else{0.},"eta":eta}),
        )
    }
}
pub fn start(app: AppHandle, root: PathBuf, mut cmd: Command) -> Result<String, String> {
    let lock = exclusive(&root)?;
    stop_later(&root)?;
    if processes()?
        .iter()
        .any(|(_, _, p)| same(p, &root.join("fenix.exe")))
    {
        return Err("fenix.exe · busy".into());
    }
    let before = crate::saves::fingerprint(&root).map_err(|e| e.to_string())?;
    let since = SystemTime::now();
    let mut child = cmd
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let id = child.id();
    let stdout = child.stdout.take().unwrap();
    let events = app.clone();
    RUNNING.store(true, Ordering::Release);
    let _ = app.emit("session", serde_json::json!({"phase":"start"}));
    thread::spawn(move || {
        let mut pace = Pace::default();
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(value) = pace.step(&line) {
                let _ = events.emit("session", value);
            }
        }
    });
    thread::spawn(move || {
        let mut last = None;
        let mut pid = None;
        let mut exit = None;
        use crate::overlay;
        let cfg = crate::settings::load_launcher_config(&root);
        let _boost = crate::boost::Guard::engage(cfg.smart_boost);
        overlay::set_mode(cfg.overlay, cfg.expanded);
        let mut hud = overlay::Hud::new(since);
        let mut focused = false;
        let mut registered = false;
        let mut shown = 0;
        loop {
            if exit.is_none() {
                exit = child.try_wait().ok().flatten()
            }
            if let Ok(next) = game(&root, Some(id)) {
                if next.is_some() {
                    last = Some(Instant::now());
                    if next != pid {
                        let _ = app.emit("session", serde_json::json!({"phase":"play"}));
                    }
                } else if pid.is_some() {
                    crate::overlay::hide(&app);
                }
                pid = next;
                if exit.is_some()
                    && next.is_none()
                    && last.is_none_or(|t| t.elapsed() >= Duration::from_secs(12))
                {
                    break;
                }
            }
            for i in 0..10 {
                let now = overlay::foreground(pid);
                let changed = now != focused;
                if changed {
                    focused = now;
                    if now || registered {
                        registered = overlay::shortcut(&app, now)
                    }
                }
                let mode = overlay::mode();
                if registered && (i == 0 || changed || mode != shown) {
                    hud.tick(&app, &root);
                    shown = mode;
                }
                thread::sleep(Duration::from_millis(65))
            }
        }
        if registered {
            overlay::shortcut(&app, false);
        }
        crate::overlay::hide(&app);
        let error = if last.is_some() {
            crate::saves::after(&root, &before)
                .err()
                .map(|e| e.to_string())
        } else {
            exit.filter(|s| !s.success())
                .map(|s| format!("fenix.exe · {s}"))
        };
        drop(lock);
        RUNNING.store(false, Ordering::Release);
        let _ = app.emit("session", serde_json::json!({"phase":"end","error":error}));
    });
    Ok("Fenix GTX · Native".into())
}
#[test]
fn step_cost() {
    let mut pace = Pace::default();
    assert_eq!(
        pace.step("step 2 2 preload.step.build 25 100 1 5").unwrap()["percent"],
        25.
    );
    assert!(pace.step("step x").is_none())
}
#[test]
fn one_session_only() {
    let root = tempfile::tempdir().unwrap();
    let guard = exclusive(root.path()).unwrap();
    assert!(exclusive(root.path()).is_err());
    drop(guard);
    assert!(exclusive(root.path()).is_ok());
}
