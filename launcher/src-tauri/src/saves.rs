// SPDX-License-Identifier: GPL-3.0-or-later
//! Staged imports of Xbox save containers. VODKA layout based on Suspect's saves.rs.
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};
const LIMIT: u64 = 256 << 20;
const COUNT: usize = 10000;
type Tree = BTreeMap<String, Vec<u8>>;
fn invalid() -> io::Error {
    io::Error::other("Invalid, ambiguous or oversized save data")
}
fn saves(root: &Path) -> PathBuf {
    root.join("data/7952987A/saves")
}
fn copies(root: &Path) -> PathBuf {
    root.join("backups/saves")
}
fn ordinary(p: &Path) -> io::Result<fs::Metadata> {
    let m = p.symlink_metadata()?;
    if m.file_attributes() & 0x400 != 0 {
        return Err(invalid());
    }
    Ok(m)
}
fn valid(name: &str) -> bool {
    name.len() < 512
        && name.split('/').count() <= 14
        && name.split('/').all(|s| {
            !s.is_empty()
                && !s.ends_with([' ', '.'])
                && !s.contains([':', '\\', '\0'])
                && !matches!(s, "." | "..")
        })
}
#[derive(Default)]
struct Data {
    tree: Tree,
    left: u64,
    entries: usize,
}
impl Data {
    fn count(&mut self) -> io::Result<()> {
        self.entries += 1;
        if self.entries > COUNT {
            return Err(invalid());
        }
        Ok(())
    }
    fn add(&mut self, name: String, r: impl Read) -> io::Result<()> {
        if !valid(&name) {
            return Err(invalid());
        }
        let mut bytes = vec![];
        r.take(self.left + 1).read_to_end(&mut bytes)?;
        self.left = self
            .left
            .checked_sub(bytes.len() as u64)
            .ok_or_else(invalid)?;
        if self.tree.insert(name, bytes).is_some() {
            return Err(invalid());
        }
        Ok(())
    }
    fn folder(&mut self, base: &Path, p: &Path) -> io::Result<()> {
        for e in fs::read_dir(p)? {
            self.count()?;
            let path = e?.path();
            let m = ordinary(&path)?;
            let name = path
                .strip_prefix(base)
                .unwrap()
                .to_str()
                .ok_or_else(invalid)?
                .replace('\\', "/");
            if !valid(&name) {
                return Err(invalid());
            }
            if m.is_dir() {
                self.folder(base, &path)?;
            } else if m.is_file() {
                self.add(name, File::open(path)?)?
            }
        }
        Ok(())
    }
}
fn load(p: &Path) -> io::Result<Tree> {
    let mut d = Data {
        left: LIMIT,
        ..Default::default()
    };
    if ordinary(p)?.is_dir() {
        d.folder(p, p)?
    } else {
        let mut z = ZipArchive::new(File::open(p)?)?;
        for i in 0..z.len() {
            d.count()?;
            let f = z.by_index(i)?;
            let name = f.name().replace('\\', "/");
            if f.enclosed_name().is_none() || f.is_symlink() || !valid(name.trim_end_matches('/')) {
                return Err(invalid());
            }
            if !f.is_dir() {
                d.add(name, f)?
            }
        }
    }
    Ok(d.tree)
}
fn current(root: &Path) -> io::Result<Tree> {
    let p = saves(root);
    if !p.try_exists()? {
        return Ok(Tree::new());
    }
    for dir in [root.join("data"), root.join("data/7952987A"), p.clone()] {
        if !ordinary(&dir)?.is_dir() {
            return Err(invalid());
        }
    }
    load(&p)
}
fn digest(tree: &Tree) -> Vec<u8> {
    let mut h = Sha256::new();
    for (k, v) in tree {
        h.update(k);
        h.update([0]);
        h.update(v.len().to_le_bytes());
        h.update(v)
    }
    h.finalize().to_vec()
}
pub fn fingerprint(root: &Path) -> io::Result<Vec<u8>> {
    Ok(digest(&current(root)?))
}
pub fn list(root: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(copies(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".zip"))
        .collect();
    names.sort_by(|a, b| b.cmp(a));
    names
}
fn snapshot(root: &Path, tree: &Tree, prefix: &str) -> io::Result<String> {
    if tree.is_empty() {
        return Err(io::Error::other("No saves"));
    }
    let dir = copies(root);
    fs::create_dir_all(&dir)?;
    let name = format!(
        "{prefix}-{}.zip",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    );
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    let mut z = ZipWriter::new(tmp.as_file_mut());
    for (k, v) in tree {
        z.start_file(
            k,
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )?;
        z.write_all(v)?
    }
    z.finish()?.sync_all()?;
    tmp.persist_noclobber(dir.join(&name))?;
    if prefix == "auto" {
        for old in list(root)
            .iter()
            .filter(|n| n.starts_with("auto-"))
            .skip(10)
        {
            fs::remove_file(dir.join(old))?
        }
    }
    Ok(name)
}
pub fn after(root: &Path, before: &[u8]) -> io::Result<()> {
    let tree = current(root)?;
    if !tree.is_empty() && digest(&tree) != before {
        snapshot(root, &tree, "auto")?;
    }
    Ok(())
}
fn import_tree(input: Tree, old: &Tree) -> io::Result<Tree> {
    let pattern=regex::Regex::new(r"^(?:.*/)?((?:SARC[0-9]{4}|Player|SettingsProfileSettings)~[0-9a-fA-F]{1,32}/v[0-9]+/(?:[0-9]+|manifest|blobs))$").unwrap();
    let home = old
        .keys()
        .find_map(|k| {
            let tail = pattern.captures(k)?.get(1)?;
            Some(&k[..tail.start()])
        })
        .unwrap_or("0009000000000001/00000000-0000-0000-0000-00007952987a/");
    let mut replaced = std::collections::HashSet::new();
    let mut out = old.clone();
    let mut seen = std::collections::HashSet::new();
    let mut story = false;
    for (name, data) in input {
        let Some(c) = pattern.captures(&name) else {
            continue;
        };
        let rel = &c[1];
        if rel.starts_with("Settings") && old.keys().any(|s| s.contains("SettingsProfileSettings~"))
        {
            continue;
        }
        if !seen.insert(rel.to_ascii_lowercase()) {
            return Err(invalid());
        }
        story |= rel.starts_with("SARC") && rel.ends_with("/0") && !data.is_empty();

        let container = rel.split_once('/').unwrap().0;
        if replaced.insert(container.to_owned()) {
            let prefix = format!("{home}{container}/");
            out.retain(|k, _| !k.starts_with(&prefix));
        }
        out.insert(format!("{home}{rel}"), data);
    }
    if !story {
        return Err(invalid());
    }
    Ok(out)
}
fn restore(root: &Path, path: &Path, external: bool) -> io::Result<()> {
    let old = current(root)?;
    let input = load(path)?;
    let next = if external {
        import_tree(input, &old)?
    } else {
        // Older versions stored ZIPs without a manifest. Accept only this game's folder layout.
        let allowed=regex::Regex::new(r"^[0-9a-fA-F]{16}/[0-9a-fA-F-]{36}/(?:SARC[0-9]{4}|Player|SettingsProfileSettings)~[0-9a-fA-F]+/v[0-9]+/(?:[0-9]+|blobs|manifest)$").unwrap();
        if input.is_empty() || !input.keys().all(|k| allowed.is_match(k)) {
            return Err(invalid());
        }
        input
    };
    let dest = saves(root);
    let parent = dest.parent().unwrap();
    fs::create_dir_all(parent)?;
    ordinary(&root.join("data"))?;
    ordinary(parent)?;
    let stage = tempfile::tempdir_in(parent)?;
    for (k, v) in next {
        let file = stage.path().join(k);
        fs::create_dir_all(file.parent().unwrap())?;
        File::create_new(file)?.write_all(&v)?
    }
    if !old.is_empty() {
        snapshot(root, &old, "before")?;
    }
    let previous = parent.join("saves.before");
    if previous.try_exists()? {
        return Err(io::Error::other("Check saves.before"));
    }
    let had = dest.exists();
    if had {
        fs::rename(&dest, &previous)?
    }
    if let Err(e) = fs::rename(stage.path(), &dest) {
        if had {
            fs::rename(previous, dest)?
        }
        return Err(e);
    }
    if had {
        fs::remove_dir_all(previous)?
    }
    Ok(())
}
#[tauri::command]
pub async fn save_action(action: String, source: String) -> Result<String, String> {
    let root = crate::base_dir();
    let _lock = crate::native::exclusive(&root)?;
    let run = || -> io::Result<String> {
        match action.as_str() {
            "backup" => snapshot(&root, &current(&root)?, "manual"),
            "restore" if list(&root).contains(&source) && !source.contains(['/', '\\', ':']) => {
                restore(&root, &copies(&root).join(&source), false).map(|_| source)
            }
            "import" => restore(&root, Path::new(&source), true).map(|_| "OK".into()),
            _ => Err(invalid()),
        }
    };
    run().map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    const SLOT: &str =
        "0009000000000001/00000000-0000-0000-0000-00007952987a/SARC0015~f3ad35e1a05a7da0/v1/0";
    #[test]
    fn rotation_and_restore() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        let p = saves(r).join(SLOT);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        for i in 0..12 {
            let before = fingerprint(r).unwrap();
            fs::write(&p, [i]).unwrap();
            after(r, &before).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(3))
        }
        after(r, &fingerprint(r).unwrap()).unwrap();
        assert_eq!(list(r).len(), 10);
        restore(r, &copies(r).join(&list(r)[1]), false).unwrap();
        assert_eq!(fs::read(p).unwrap(), [10]);
    }
    #[test]
    fn hostile_zip_does_not_replace_saves() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let original = saves(root).join(SLOT);
        fs::create_dir_all(original.parent().unwrap()).unwrap();
        fs::write(&original, "kept").unwrap();
        let path = root.join("input.zip");
        let mut zip = ZipWriter::new(File::create(&path).unwrap());
        zip.start_file("../escape", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"x").unwrap();
        zip.finish().unwrap();
        assert!(restore(root, &path, true).is_err());
        assert_eq!(fs::read_to_string(original).unwrap(), "kept");
    }
    #[test]
    fn vodka_and_traversal() {
        let mut tree = Tree::new();
        tree.insert(format!("VODKA/saves/{SLOT}"), vec![1]);
        assert!(import_tree(tree, &Tree::new()).unwrap().contains_key(SLOT));
        for bad in ["../bad", "/C:/x", "a/../b", "x:y", "a/.. /b"] {
            assert!(!valid(bad))
        }
    }
}
