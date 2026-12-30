// SPDX-License-Identifier: GPL-3.0-or-later
//! Parse renderer windows once. Ignore the duplicate darner_gpu::host line.
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};
#[derive(Clone, Default, Serialize, Debug)]
pub struct Sample {
    pub fps: f64,
    pub fg: Option<f64>,
    pub ms: f64,
    pub longest: f64,
    pub used: Option<u64>,
    pub budget: Option<u64>,
}
#[derive(Default, Serialize)]
pub struct Scan {
    pub points: Vec<Sample>,
    pub median: Option<f64>,
    pub peak: u64,
    pub spill: u64,
    pub peak_spill: u64,
    pub hitches: usize,
    pub errors: Vec<&'static str>,
    #[serde(skip)]
    seen: std::collections::HashSet<u64>,
}
fn before<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    s.split_once(key)?.0.split_whitespace().last()
}
fn value(s: &str) -> Option<f64> {
    s.split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && *x >= 0.)
}
fn sample(line: &str) -> Option<Sample> {
    let (start, tail) = line.split_once(" fps, ")?;
    let (ms, max) = tail.split_once(" ms a frame, the longest ")?;
    let card = tail
        .split_once(" MiB on the card")
        .and_then(|(s, _)| s.rsplit_once(" of "));
    Some(Sample {
        fps: value(start.split_whitespace().last()?)?,
        fg: before(tail, " fps with generated").and_then(value),
        ms: value(ms)?,
        longest: value(max)?,
        used: card.and_then(|(l, _)| l.split_whitespace().last()?.parse().ok()),
        budget: card.and_then(|(_, r)| r.parse().ok()),
    })
}
impl Scan {
    fn line(&mut self, line: &str) {
        if let Some(p) = sample(line) {
            self.peak = self.peak.max(p.used.unwrap_or(0));
            self.points.push(p)
        }
        if let Some(n) = before(line, " MiB of heaps beside the card").and_then(|s| s.parse().ok())
        {
            self.spill = n;
            self.peak_spill = self.peak_spill.max(n)
        }
        for marker in [
            "DXGI_ERROR_DEVICE_REMOVED",
            "DXGI_ERROR_DEVICE_HUNG",
            "0x887A0005",
            "0x887A0006",
            "0xC0000409",
            "0xC0000005",
            "nvwgf2umx.dll",
            "NvAPI_DRS_SetSetting: -137",
        ] {
            if line.contains(marker) && !self.errors.contains(&marker) {
                self.errors.push(marker)
            }
        }
        if let Some((id, ms)) = line
            .split_once("long frame ")
            .and_then(|(_, s)| s.split_once(": "))
            .or_else(|| {
                line.split_once("frame ")
                    .and_then(|(_, s)| s.split_once(" took "))
            })
        {
            if let Ok(i) = id.parse() {
                if value(ms).is_some_and(|v| v > 100.) && self.seen.insert(i) {
                    self.hitches += 1
                }
            }
        } else if line.contains("hitch:")
            && line
                .split_once("dt_ms=")
                .and_then(|(_, s)| value(s))
                .is_some_and(|v| v > 100.)
        {
            self.hitches += 1
        }
    }
    fn finish(mut self) -> Self {
        let mut rates: Vec<_> = self.points.iter().map(|p| p.fps).collect();
        rates.sort_by(f64::total_cmp);
        let n = rates.len();
        if n > 0 {
            self.median = Some((rates[(n - 1) / 2] + rates[n / 2]) / 2.)
        }
        // An interval with a long maximum proves at least one hitch, even if no detail was logged.
        self.hitches = self
            .hitches
            .max(self.points.iter().filter(|p| p.longest > 100.).count());
        self
    }
}
fn latest(root: &Path, since: SystemTime) -> Option<PathBuf> {
    fs::read_dir(root.join("logs"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let t = e.metadata().ok()?.modified().ok()?;
            (t >= since && e.file_name().to_str()?.ends_with("-native.log"))
                .then_some((t, e.path()))
        })
        .max()
        .map(|x| x.1)
}
#[derive(Default)]
pub struct Tail {
    path: PathBuf,
    at: u64,
    pub scan: Scan,
}
impl Tail {
    pub fn update(&mut self, root: &Path, since: SystemTime, live: bool) -> io::Result<()> {
        let Some(path) = latest(root, since) else {
            return Ok(());
        };
        let file = File::open(&path)?;
        if self.path != path || file.metadata()?.len() < self.at {
            *self = Self {
                path,
                ..Default::default()
            }
        }
        let mut r = BufReader::new(file);
        r.seek(SeekFrom::Start(self.at))?;
        let mut b = vec![];
        while r.read_until(b'\n', &mut b)? > 0 {
            if live && !b.ends_with(b"\n") {
                break;
            }
            self.at += b.len() as u64;
            self.scan.line(&String::from_utf8_lossy(&b));
            b.clear();
        }
        Ok(())
    }
}
pub fn summary(root: &Path) -> io::Result<Scan> {
    let mut t = Tail::default();
    t.update(root, SystemTime::UNIX_EPOCH, false)?;
    Ok(t.scan.finish())
}
#[tauri::command]
pub async fn last_session() -> Result<Scan, String> {
    summary(&crate::base_dir()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native() {
        let mut s = Scan::default();
        for l in ["frames: 13.9 fps, 72.1 ms a frame, the longest 186.0 ms; 40 fps with generated ones; 4562 of 5074 MiB on the card, 3666 beside it","13.9 fps, 72.1 ms/frame, 6435 draws/frame","16.1 fps, 62.1 ms a frame, the longest 100.0 ms","1304 MiB of heaps beside the card","long frame 5: 186.0 ms, usual 40","frame 5 took 186.0 ms","DXGI_ERROR_DEVICE_HUNG","NvAPI_DRS_SetSetting: -137"]{s.line(l)}
        let s = s.finish();
        assert_eq!(s.median, Some(15.));
        assert_eq!(s.points[0].fg, Some(40.));
        assert_eq!(
            (s.peak, s.spill, s.hitches, s.errors.len()),
            (4562, 1304, 1, 2)
        );
    }
    #[test]
    fn partial_line() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        fs::create_dir(r.join("logs")).unwrap();
        let p = r.join("logs/a-native.log");
        fs::write(&p, "20 fps, 50 ms a frame, the longest 60 ms").unwrap();
        let mut t = Tail::default();
        t.update(r, SystemTime::UNIX_EPOCH, true).unwrap();
        assert!(t.scan.points.is_empty());
        fs::write(p, "20 fps, 50 ms a frame, the longest 60 ms\n").unwrap();
        for _ in 0..2 {
            t.update(r, SystemTime::UNIX_EPOCH, true).unwrap()
        }
        assert_eq!(t.scan.points.len(), 1)
    }
}
