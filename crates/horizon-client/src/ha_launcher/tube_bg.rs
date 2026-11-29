//! Tube Launcher: a picture from the gallery as the launcher's background.
//!
//! The picture is picked with Android's file picker into `<game>/tube-background/`; the newest
//! image there is shown (shrunk to 640x360) under a dark veil. Videos and animations are not
//! supported: an animated GIF shows its first frame.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

pub struct Bg {
    pub key: String,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

struct Cache {
    checked: Option<Instant>,
    stamp: Option<SystemTime>,
    bg: Option<Rc<Bg>>,
}

thread_local! {
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache { checked: None, stamp: None, bg: None }) };
}

pub fn dir(game: &Path) -> PathBuf {
    game.join("tube-background")
}

fn newest(dir: &Path) -> Option<(PathBuf, SystemTime)> {
    let mut best: Option<(PathBuf, SystemTime)> = None;
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        let ok = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .is_some_and(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif"));
        let Ok(time) = entry.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        if ok && best.as_ref().is_none_or(|(_, t)| time > *t) {
            best = Some((path, time));
        }
    }
    best
}

fn load(path: &Path, stamp: SystemTime) -> Option<Bg> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() > 40 << 20 {
        return None;
    }
    let img = image::load_from_memory(&bytes).ok()?;
    let small = img.resize_to_fill(640, 360, image::imageops::FilterType::Triangle);
    let rgba = small.to_rgba8();
    let secs = stamp
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some(Bg {
        key: format!("tube-bg-{secs}"),
        w: rgba.width(),
        h: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// The background picture, looked up at most every 2 seconds.
pub fn current(game: &Path) -> Option<Rc<Bg>> {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let due = c
            .checked
            .is_none_or(|t| t.elapsed() > Duration::from_secs(2));
        if due {
            c.checked = Some(Instant::now());
            match newest(&dir(game)) {
                Some((path, stamp)) => {
                    if c.stamp != Some(stamp) {
                        c.stamp = Some(stamp);
                        c.bg = load(&path, stamp).map(Rc::new);
                    }
                }
                None => {
                    c.stamp = None;
                    c.bg = None;
                }
            }
        }
        c.bg.clone()
    })
}

/// Removes the background pictures.
pub fn clear(game: &Path) {
    if let Ok(read) = std::fs::read_dir(dir(game)) {
        for entry in read.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.stamp = None;
        c.bg = None;
    });
}

/// The launcher's own artwork, shown when the player has not picked a picture.
pub fn art() -> Rc<Bg> {
    thread_local! {
        static ART: RefCell<Option<Rc<Bg>>> = const { RefCell::new(None) };
    }
    ART.with(|a| {
        let mut a = a.borrow_mut();
        if a.is_none() {
            let made = image::load_from_memory(include_bytes!("tube_assets/bg.jpg"))
                .map(|img| {
                    let rgba = img.to_rgba8();
                    Bg {
                        key: "tube-art".to_owned(),
                        w: rgba.width(),
                        h: rgba.height(),
                        rgba: rgba.into_raw(),
                    }
                })
                .unwrap_or(Bg {
                    key: "tube-art-empty".to_owned(),
                    w: 1,
                    h: 1,
                    rgba: vec![9, 6, 12, 255],
                });
            *a = Some(Rc::new(made));
        }
        a.clone().unwrap_or_else(|| unreachable!())
    })
}
