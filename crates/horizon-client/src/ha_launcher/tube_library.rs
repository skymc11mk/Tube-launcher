//! Tube Launcher library: data packs, worlds and modpack files with on/off switches.
//!
//! Plain `std` only, so it can be tested without the game. Turning something off renames it:
//! a data pack gets `.disabled` added (the game ignores it), a world moves to `saves_disabled/`
//! (so it leaves the world list), a modpack file gets `.disabled` added.

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

pub const OFF: &str = ".disabled";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub path: PathBuf,
    pub label: String,
    pub enabled: bool,
}

/// `name.zip.disabled` -> (`name.zip`, false); `name.zip` -> (`name.zip`, true).
pub fn split_off(name: &str) -> (&str, bool) {
    match name.strip_suffix(OFF) {
        Some(base) => (base, false),
        None => (name, true),
    }
}

fn names_in(dir: &Path) -> Vec<(String, PathBuf, bool)> {
    let mut out = Vec::new();
    if let Ok(read) = fs::read_dir(dir) {
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let is_dir = entry.path().is_dir();
            out.push((name, entry.path(), is_dir));
        }
    }
    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    out
}

/// The world folders in `saves/` (on) and `saves_disabled/` (off).
pub fn worlds(game: &Path) -> Vec<Row> {
    let mut rows = Vec::new();
    for (dir, enabled) in [("saves", true), ("saves_disabled", false)] {
        for (name, path, is_dir) in names_in(&game.join(dir)) {
            if is_dir {
                rows.push(Row {
                    path,
                    label: name,
                    enabled,
                });
            }
        }
    }
    rows.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    rows
}

/// The data packs of one world folder (zips and folders).
pub fn datapacks(world: &Path) -> Vec<Row> {
    names_in(&world.join("datapacks"))
        .into_iter()
        .filter_map(|(name, path, is_dir)| {
            let (base, enabled) = split_off(&name);
            let zip = base.to_ascii_lowercase().ends_with(".zip");
            if !(zip || is_dir) {
                return None;
            }
            Some(Row {
                path,
                label: base.to_owned(),
                enabled,
            })
        })
        .collect()
}

/// The modpack files in `modpacks/`.
pub fn modpacks(game: &Path) -> Vec<Row> {
    names_in(&game.join("modpacks"))
        .into_iter()
        .filter_map(|(name, path, is_dir)| {
            let (base, enabled) = split_off(&name);
            let lower = base.to_ascii_lowercase();
            let ok = !is_dir
                && (lower.ends_with(".hpack") || lower.ends_with(".mrpack") || lower.ends_with(".zip"));
            ok.then(|| Row {
                path,
                label: base.to_owned(),
                enabled,
            })
        })
        .collect()
}

/// Switches a data pack or modpack file by renaming it.
pub fn toggle_file(path: &Path) -> Result<PathBuf, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Bad file name.")?;
    let target = match name.strip_suffix(OFF) {
        Some(base) => path.with_file_name(base),
        None => path.with_file_name(format!("{name}{OFF}")),
    };
    if target.exists() {
        return Err("A file with the new name already exists.".into());
    }
    fs::rename(path, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

/// Switches a world: moves it between `saves/` and `saves_disabled/`.
pub fn toggle_world(game: &Path, world: &Path) -> Result<PathBuf, String> {
    let name = world.file_name().ok_or("Bad world name.")?;
    let on = game.join("saves");
    let off = game.join("saves_disabled");
    let (from_on, to_dir) = if world.parent() == Some(on.as_path()) {
        (true, off)
    } else {
        (false, on)
    };
    let _ = from_on;
    fs::create_dir_all(&to_dir).map_err(|e| e.to_string())?;
    let target = to_dir.join(name);
    if target.exists() {
        return Err("A world with this name is already there.".into());
    }
    fs::rename(world, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

#[derive(Clone, Default)]
pub struct State {
    pub tab: u8,
    pub world: usize,
    pub page: usize,
    pub note: String,
    pub dirty: bool,
    pub worlds: Vec<Row>,
    pub rows: Vec<Row>,
    pub per_page: usize,
    pub loaded: Option<std::time::Instant>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State { dirty: true, per_page: 3, ..State::default() });
}

pub fn snapshot(game: &Path) -> State {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let stale = s
            .loaded
            .is_none_or(|t| t.elapsed() > std::time::Duration::from_secs(2));
        if s.dirty || stale {
            reload(&mut s, game);
        }
        s.clone()
    })
}

fn reload(s: &mut State, game: &Path) {
    s.worlds = worlds(game).into_iter().filter(|w| w.enabled).collect();
    if s.world >= s.worlds.len() {
        s.world = 0;
    }
    s.rows = match s.tab {
        0 => s
            .worlds
            .get(s.world)
            .map(|w| datapacks(&w.path))
            .unwrap_or_default(),
        1 => worlds(game),
        2 => modpacks(game),
        _ => Vec::new(),
    };
    let pages = s.rows.len().div_ceil(s.per_page.max(1)).max(1);
    if s.page >= pages {
        s.page = pages - 1;
    }
    s.dirty = false;
    s.loaded = Some(std::time::Instant::now());
}

pub fn set_tab(tab: u8) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.tab = tab.min(3);
        s.page = 0;
        s.note.clear();
        s.dirty = true;
    });
}

pub fn next_world() {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let n = s.worlds.len().max(1);
        s.world = (s.world + 1) % n;
        s.page = 0;
        s.dirty = true;
    });
}

pub fn turn_page(forward: bool) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let pages = s.rows.len().div_ceil(s.per_page.max(1)).max(1);
        if forward {
            s.page = (s.page + 1).min(pages - 1);
        } else {
            s.page = s.page.saturating_sub(1);
        }
    });
}

pub fn set_per_page(n: usize) {
    STATE.with(|s| s.borrow_mut().per_page = n.clamp(1, 8));
}

pub fn tab() -> u8 {
    STATE.with(|s| s.borrow().tab)
}

/// The folder of the selected world, when there is one.
pub fn selected_world() -> Option<PathBuf> {
    STATE.with(|s| {
        let s = s.borrow();
        s.worlds.get(s.world).map(|w| w.path.clone())
    })
}

pub fn say(note: &str) {
    STATE.with(|s| s.borrow_mut().note = note.to_owned());
}

pub fn mark_dirty() {
    STATE.with(|s| s.borrow_mut().dirty = true);
}

/// Switches row `index` (counted over all rows) and says what happened in the note.
pub fn toggle(game: &Path, index: usize) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let Some(row) = s.rows.get(index).cloned() else {
            return;
        };
        let result = if s.tab == 1 {
            toggle_world(game, &row.path)
        } else {
            toggle_file(&row.path)
        };
        s.note = match result {
            Ok(_) => format!(
                "{} is now {}.",
                row.label,
                if row.enabled { "off" } else { "on" }
            ),
            Err(e) => format!("Could not switch {}: {e}", row.label),
        };
        s.dirty = true;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("tube-lib-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn splits_the_off_suffix() {
        assert_eq!(split_off("a.zip.disabled"), ("a.zip", false));
        assert_eq!(split_off("a.zip"), ("a.zip", true));
    }

    #[test]
    fn datapack_toggle_round_trip() {
        let game = tmp("dp");
        let dp = game.join("saves/W/datapacks");
        fs::create_dir_all(&dp).unwrap();
        fs::write(dp.join("a.zip"), b"x").unwrap();
        fs::write(dp.join("notes.txt"), b"x").unwrap();
        fs::create_dir_all(dp.join("folder")).unwrap();
        let rows = datapacks(&game.join("saves/W"));
        assert_eq!(rows.len(), 2);
        let a = rows.iter().find(|r| r.label == "a.zip").unwrap();
        assert!(a.enabled);
        let off = toggle_file(&a.path).unwrap();
        assert!(off.ends_with("a.zip.disabled"));
        let rows = datapacks(&game.join("saves/W"));
        assert!(!rows.iter().find(|r| r.label == "a.zip").unwrap().enabled);
        toggle_file(&off).unwrap();
        assert!(dp.join("a.zip").exists());
        let _ = fs::remove_dir_all(&game);
    }

    #[test]
    fn world_moves_out_and_back() {
        let game = tmp("w");
        fs::create_dir_all(game.join("saves/Base")).unwrap();
        fs::write(game.join("saves/Base/level.dat"), b"x").unwrap();
        let w = worlds(&game);
        assert_eq!(w.len(), 1);
        let moved = toggle_world(&game, &w[0].path).unwrap();
        assert!(moved.starts_with(game.join("saves_disabled")));
        assert!(!game.join("saves/Base").exists());
        let w = worlds(&game);
        assert_eq!(w.len(), 1);
        assert!(!w[0].enabled);
        toggle_world(&game, &w[0].path).unwrap();
        assert!(game.join("saves/Base/level.dat").exists());
        let _ = fs::remove_dir_all(&game);
    }

    #[test]
    fn modpack_files_are_listed() {
        let game = tmp("m");
        let dir = game.join("modpacks");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("one.hpack"), b"x").unwrap();
        fs::write(dir.join("two.mrpack.disabled"), b"x").unwrap();
        fs::write(dir.join("junk.txt"), b"x").unwrap();
        let rows = modpacks(&game);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().any(|r| r.label == "two.mrpack" && !r.enabled));
        let _ = fs::remove_dir_all(&game);
    }

    #[test]
    fn refuses_to_overwrite() {
        let game = tmp("o");
        let dp = game.join("d");
        fs::create_dir_all(&dp).unwrap();
        fs::write(dp.join("a.zip"), b"1").unwrap();
        fs::write(dp.join("a.zip.disabled"), b"2").unwrap();
        assert!(toggle_file(&dp.join("a.zip")).is_err());
        let _ = fs::remove_dir_all(&game);
    }
}
