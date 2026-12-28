// SPDX-License-Identifier: GPL-3.0-or-later
use std::{fs, io::Write, os::windows::fs::MetadataExt, path::Path};
const KEYS: [(&str, &str); 4] = [
    ("Insert", "0x2D"),
    ("Home", "0x24"),
    ("F8", "0x77"),
    ("F12", "0x7B"),
];
#[derive(serde::Serialize, Clone, Debug)]
pub struct State {
    enabled: bool,
    key: Option<&'static str>,
}
fn field(s: &str) -> Option<std::ops::Range<usize>> {
    let mut menu = false;
    let mut found = None;
    for line in s.trim_start_matches('\u{feff}').lines() {
        let line = line.split([';', '#']).next()?.trim();
        if line.starts_with('[') {
            menu = line.eq_ignore_ascii_case("[Menu]")
        }
        if let Some((k, v)) = line.split_once('=') {
            if menu && k.trim().eq_ignore_ascii_case("ShortcutKey") {
                let v = v.trim();
                if v.is_empty() || found.is_some() {
                    return None;
                }
                let pos = v.as_ptr() as usize - s.as_ptr() as usize;
                found = Some(pos..pos + v.len())
            }
        }
    }
    found
}
fn plain(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.file_attributes() & 0x400 == 0)
}
pub fn detect(root: &Path) -> Option<State> {
    let dir = root.join("native");
    let ini = dir.join("OptiScaler.ini");
    let dll = dir.join("dxgi.dll");
    let off = dir.join("dxgi.dll.disabled");
    if !plain(&dir)
        || !plain(&ini)
        || ini.metadata().ok()?.len() > 1048576
        || dll.exists() == off.exists()
    {
        return None;
    }
    let file = if dll.exists() { &dll } else { &off };
    if !plain(file) || !file.is_file() {
        return None;
    }
    let text = fs::read_to_string(ini).ok()?;
    let value = &text[field(&text)?];
    let key = KEYS
        .iter()
        .find(|(n, k)| {
            value.eq_ignore_ascii_case(k) || (*n == "Insert" && value.eq_ignore_ascii_case("auto"))
        })
        .map(|x| x.0);
    Some(State {
        enabled: dll.exists(),
        key,
    })
}
#[tauri::command]
pub fn set_opti(key: Option<String>, enabled: Option<bool>) -> Result<(), String> {
    let root = crate::base_dir();
    let _lock = crate::native::exclusive(&root)?;
    let current = detect(&root).ok_or("OptiScaler.ini / dxgi.dll")?;
    let dir = root.join("native");
    if let Some(key) = key {
        let value = KEYS.iter().find(|x| x.0 == key).ok_or("ShortcutKey")?.1;
        let ini = dir.join("OptiScaler.ini");
        let mut text = fs::read_to_string(&ini).map_err(|e| e.to_string())?;
        let slot = field(&text).ok_or("ShortcutKey")?;
        let mut temp = tempfile::NamedTempFile::new_in(&dir).map_err(|e| e.to_string())?;
        text.replace_range(slot, value);
        temp.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        temp.persist(ini).map_err(|e| e.to_string())?;
    } else if let Some(on) = enabled.filter(|v| *v != current.enabled) {
        let a = dir.join("dxgi.dll");
        let b = dir.join("dxgi.dll.disabled");
        let (from, to) = if on { (b, a) } else { (a, b) };
        // MoveFileW never overwrites an existing third-party proxy.
        unsafe {
            windows::Win32::Storage::FileSystem::MoveFileW(
                &windows::core::HSTRING::from(from.as_os_str()),
                &windows::core::HSTRING::from(to.as_os_str()),
            )
        }
        .map_err(|e| e.to_string())?
    }
    Ok(())
}
#[test]
fn only_menu() {
    let s = "[Other]\nShortcutKey=auto\n[Menu]\r\nShortcutKey=0x7B ; f12";
    assert_eq!(&s[field(s).unwrap()], "0x7B");
    assert!(field("[Menu]\nShortcutKey=auto\nShortcutKey=1").is_none())
}
