//! Tube Launcher tools, plain `std` so they can be tested without the game:
//! the conflict radar, saved mod loadouts, and world restore points.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModInfo {
    pub file: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub size: u64,
    pub enabled: bool,
    /// Ids from the manifest's `[dependencies]`.
    pub deps: Vec<String>,
    /// Every file path inside the package under `assets/`.
    pub assets: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub level: Level,
    pub text: String,
}

/// (textures, models, languages, sounds, other) among a mod's asset paths.
pub fn kind_counts(assets: &[String]) -> [usize; 5] {
    let mut n = [0; 5];
    for a in assets {
        let l = a.to_ascii_lowercase();
        let slot = if l.contains("/textures/") {
            0
        } else if l.contains("/models/") || l.contains("/blockstates/") {
            1
        } else if l.contains("/lang/") {
            2
        } else if l.contains("/sounds") {
            3
        } else {
            4
        };
        n[slot] += 1;
    }
    n
}

/// What the radar finds among the installed mods: duplicated ids, files two enabled mods both
/// ship (the later one wins in the game), dependencies that are missing or switched off.
pub fn radar(mods: &[ModInfo]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut by_id: BTreeMap<&str, Vec<&ModInfo>> = BTreeMap::new();
    for m in mods {
        by_id.entry(m.id.as_str()).or_default().push(m);
    }
    for (id, list) in &by_id {
        if list.len() > 1 {
            let files: Vec<&str> = list.iter().map(|m| m.file.as_str()).collect();
            out.push(Finding {
                level: Level::Warn,
                text: format!("Two files use the id '{id}': {}", files.join(", ")),
            });
        }
    }
    for m in mods.iter().filter(|m| m.enabled) {
        for dep in &m.deps {
            match by_id.get(dep.as_str()) {
                None => out.push(Finding {
                    level: Level::Warn,
                    text: format!("{} needs '{dep}', which is not installed", m.name),
                }),
                Some(list) if list.iter().all(|d| !d.enabled) => out.push(Finding {
                    level: Level::Warn,
                    text: format!("{} needs '{dep}', which is switched off", m.name),
                }),
                _ => {}
            }
        }
    }
    // Files shipped by more than one enabled mod.
    let mut owners: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for m in mods.iter().filter(|m| m.enabled) {
        for a in &m.assets {
            owners.entry(a.as_str()).or_default().push(m.name.as_str());
        }
    }
    let mut pairs: BTreeMap<(String, String), usize> = BTreeMap::new();
    for names in owners.values().filter(|n| n.len() > 1) {
        let mut unique: Vec<&str> = names.clone();
        unique.sort_unstable();
        unique.dedup();
        for i in 0..unique.len() {
            for j in i + 1..unique.len() {
                *pairs
                    .entry((unique[i].to_owned(), unique[j].to_owned()))
                    .or_default() += 1;
            }
        }
    }
    for ((a, b), n) in pairs {
        out.push(Finding {
            level: Level::Warn,
            text: format!("{a} and {b} both change {n} of the same files"),
        });
    }
    for m in mods.iter().filter(|m| m.enabled && m.size > 32 << 20) {
        out.push(Finding {
            level: Level::Info,
            text: format!("{} is large ({} MiB)", m.name, m.size >> 20),
        });
    }
    if out.is_empty() {
        out.push(Finding {
            level: Level::Info,
            text: format!("No problems found in {} mods", mods.len()),
        });
    }
    out
}

pub const PRESETS: [&str; 5] = [
    "Survival Mode",
    "PvP Mode",
    "Skyblock Mode",
    "Low RAM Mode",
    "Custom Mode",
];

/// `[name]` then one mod id per line.
pub fn parse_loadouts(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            out.push((name.to_owned(), Vec::new()));
        } else if let Some(last) = out.last_mut() {
            last.1.push(line.to_owned());
        }
    }
    out
}

pub fn serialize_loadouts(list: &[(String, Vec<String>)]) -> String {
    let mut text = String::new();
    for (name, ids) in list {
        text.push_str(&format!("[{name}]\n"));
        for id in ids {
            text.push_str(id);
            text.push('\n');
        }
    }
    text
}

/// Every preset exists, saved or empty, then any other saved name.
pub fn loadout_rows(saved: &[(String, Vec<String>)]) -> Vec<(String, Option<usize>)> {
    let mut rows: Vec<(String, Option<usize>)> = PRESETS
        .iter()
        .map(|p| {
            (
                (*p).to_owned(),
                saved.iter().find(|(n, _)| n == p).map(|(_, ids)| ids.len()),
            )
        })
        .collect();
    for (n, ids) in saved {
        if !PRESETS.contains(&n.as_str()) {
            rows.push((n.clone(), Some(ids.len())));
        }
    }
    rows
}

/// The ids to switch on and off to reach `wanted`, over all `installed` ids.
pub fn loadout_switch(installed: &[String], wanted: &[String]) -> (Vec<String>, Vec<String>) {
    let want: BTreeSet<&str> = wanted.iter().map(String::as_str).collect();
    let (on, off) = installed
        .iter()
        .cloned()
        .partition(|id| want.contains(id.as_str()));
    (on, off)
}

// ---- World restore points ----

pub const RESTORE_DIR: &str = "restore-points";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restore {
    pub world: String,
    pub stamp: String,
    pub path: PathBuf,
    pub files: u64,
    pub bytes: u64,
}

/// (files, bytes) under `dir`, not following links.
pub fn measure(dir: &Path) -> (u64, u64) {
    let (mut files, mut bytes) = (0, 0);
    let Ok(read) = fs::read_dir(dir) else {
        return (0, 0);
    };
    for entry in read.flatten() {
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if meta.is_dir() {
            let (f, b) = measure(&entry.path());
            files += f;
            bytes += b;
        } else if meta.is_file() {
            files += 1;
            bytes += meta.len();
        }
    }
    (files, bytes)
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in fs::read_dir(from).map_err(|e| e.to_string())?.flatten() {
        let meta = fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
        let target = to.join(entry.file_name());
        if meta.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if meta.is_file() {
            fs::copy(entry.path(), &target).map_err(|e| format!("{}: {e}", target.display()))?;
        }
    }
    Ok(())
}

fn safe_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\', '\0'])
}

/// Copies `saves/<world>` to `restore-points/<world>/<stamp>` and checks the copy.
pub fn make_restore(game: &Path, world: &str, stamp: &str) -> Result<Restore, String> {
    if !safe_name(world) {
        return Err("Bad world name.".into());
    }
    let from = game.join("saves").join(world);
    if !from.is_dir() {
        return Err("That world is not in saves.".into());
    }
    let to = game.join(RESTORE_DIR).join(world).join(stamp);
    if to.exists() {
        return Err("A restore point with this time already exists.".into());
    }
    let (files, bytes) = measure(&from);
    if let Err(e) = copy_tree(&from, &to) {
        let _ = fs::remove_dir_all(&to);
        return Err(e);
    }
    if measure(&to) != (files, bytes) {
        let _ = fs::remove_dir_all(&to);
        return Err("The copy did not match the world; nothing was kept.".into());
    }
    fs::write(to.join(".tube-restore"), format!("{files} {bytes}\n")).map_err(|e| e.to_string())?;
    Ok(Restore {
        world: world.to_owned(),
        stamp: stamp.to_owned(),
        path: to,
        files,
        bytes,
    })
}

pub fn list_restores(game: &Path) -> Vec<Restore> {
    let mut out = Vec::new();
    let Ok(worlds) = fs::read_dir(game.join(RESTORE_DIR)) else {
        return out;
    };
    for w in worlds.flatten() {
        let world = w.file_name().to_string_lossy().into_owned();
        let Ok(stamps) = fs::read_dir(w.path()) else {
            continue;
        };
        for s in stamps.flatten() {
            let stamp = s.file_name().to_string_lossy().into_owned();
            let Ok(meta) = fs::read_to_string(s.path().join(".tube-restore")) else {
                continue;
            };
            let mut it = meta.split_whitespace().filter_map(|v| v.parse::<u64>().ok());
            if let (Some(files), Some(bytes)) = (it.next(), it.next()) {
                out.push(Restore {
                    world: world.clone(),
                    stamp,
                    path: s.path(),
                    files,
                    bytes,
                });
            }
        }
    }
    out.sort_by(|a, b| (&a.world, &b.stamp).cmp(&(&b.world, &a.stamp)));
    out
}

/// Puts a restore point back: first checks it against what was recorded, sets the current world
/// aside as `restore-points/<world>/replaced-<stamp>`, then copies the point into `saves/`.
pub fn restore(game: &Path, point: &Restore, stamp: &str) -> Result<(), String> {
    if !safe_name(&point.world) {
        return Err("Bad world name.".into());
    }
    let (files, bytes) = measure(&point.path);
    // The marker file itself is counted by `measure`.
    if (files, bytes) != (point.files + 1, point.bytes + fs::metadata(point.path.join(".tube-restore")).map(|m| m.len()).unwrap_or(0)) {
        return Err("This restore point is damaged; the world was not touched.".into());
    }
    let saves = game.join("saves");
    let world = saves.join(&point.world);
    let aside = game
        .join(RESTORE_DIR)
        .join(&point.world)
        .join(format!("replaced-{stamp}"));
    if world.exists() {
        fs::create_dir_all(aside.parent().unwrap_or(game)).map_err(|e| e.to_string())?;
        fs::rename(&world, &aside).map_err(|e| format!("Could not set the world aside: {e}"))?;
    }
    if let Err(e) = copy_tree(&point.path, &world) {
        let _ = fs::remove_dir_all(&world);
        if aside.exists() {
            let _ = fs::rename(&aside, &world);
        }
        return Err(e);
    }
    let _ = fs::remove_file(world.join(".tube-restore"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("tube-tools-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn m(id: &str, on: bool, deps: &[&str], assets: &[&str]) -> ModInfo {
        ModInfo {
            file: format!("{id}.hmod"),
            id: id.into(),
            name: id.to_uppercase(),
            enabled: on,
            deps: deps.iter().map(|s| (*s).into()).collect(),
            assets: assets.iter().map(|s| (*s).into()).collect(),
            ..ModInfo::default()
        }
    }

    #[test]
    fn radar_finds_overlaps_and_missing_dependencies() {
        let mods = [
            m("a", true, &["lib"], &["assets/x/textures/a.png", "assets/x/lang/en_us.json"]),
            m("b", true, &[], &["assets/x/lang/en_us.json"]),
            m("lib", false, &[], &[]),
            m("c", true, &["ghost"], &[]),
        ];
        let text: Vec<String> = radar(&mods).into_iter().map(|f| f.text).collect();
        assert!(text.iter().any(|t| t.contains("A needs 'lib', which is switched off")));
        assert!(text.iter().any(|t| t.contains("C needs 'ghost', which is not installed")));
        assert!(text.iter().any(|t| t.contains("A and B both change 1")));
    }

    #[test]
    fn radar_says_all_clear() {
        let f = radar(&[m("a", true, &[], &["assets/x/a.png"])]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].level, Level::Info);
    }

    #[test]
    fn disabled_mods_do_not_conflict() {
        let mods = [m("a", true, &[], &["assets/f"]), m("b", false, &[], &["assets/f"])];
        assert!(radar(&mods).iter().all(|f| f.level == Level::Info));
    }

    #[test]
    fn loadouts_round_trip_and_switch() {
        let list = vec![("PvP Mode".to_owned(), vec!["a".to_owned(), "b".to_owned()])];
        assert_eq!(parse_loadouts(&serialize_loadouts(&list)), list);
        let rows = loadout_rows(&list);
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[1], ("PvP Mode".to_owned(), Some(2)));
        let installed = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        let (on, off) = loadout_switch(&installed, &["b".to_owned()]);
        assert_eq!((on, off), (vec!["b".to_owned()], vec!["a".to_owned(), "c".to_owned()]));
    }

    #[test]
    fn restore_point_round_trip() {
        let game = tmp("rp");
        let w = game.join("saves/W");
        fs::create_dir_all(w.join("region")).unwrap();
        fs::write(w.join("level.dat"), b"one").unwrap();
        fs::write(w.join("region/r.0.0.mca"), b"chunks").unwrap();
        let point = make_restore(&game, "W", "t1").unwrap();
        assert_eq!(point.files, 2);
        fs::write(w.join("level.dat"), b"changed").unwrap();
        fs::remove_file(w.join("region/r.0.0.mca")).unwrap();
        let listed = list_restores(&game);
        assert_eq!(listed.len(), 1);
        restore(&game, &listed[0], "t2").unwrap();
        assert_eq!(fs::read(w.join("level.dat")).unwrap(), b"one");
        assert_eq!(fs::read(w.join("region/r.0.0.mca")).unwrap(), b"chunks");
        assert!(game.join("restore-points/W/replaced-t2/level.dat").exists());
        let _ = fs::remove_dir_all(&game);
    }

    #[test]
    fn damaged_restore_point_is_refused() {
        let game = tmp("bad");
        fs::create_dir_all(game.join("saves/W")).unwrap();
        fs::write(game.join("saves/W/level.dat"), b"data").unwrap();
        make_restore(&game, "W", "t1").unwrap();
        fs::write(game.join("restore-points/W/t1/level.dat"), b"tampered!").unwrap();
        let p = list_restores(&game).remove(0);
        assert!(restore(&game, &p, "t2").is_err());
        assert_eq!(fs::read(game.join("saves/W/level.dat")).unwrap(), b"data");
        let _ = fs::remove_dir_all(&game);
    }

    #[test]
    fn world_names_cannot_escape() {
        let game = tmp("esc");
        assert!(make_restore(&game, "../x", "t").is_err());
    }
}
