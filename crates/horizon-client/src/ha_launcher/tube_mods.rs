//! Tube Launcher: reads the installed `.hmod` packages for Studio, Loadouts, Radar and the
//! restore points, and keeps the state of the Tools page.

use super::tube_tools::{self, Level, ModInfo};
use crate::ha_launcher::client::mod_list::ModList;
use std::cell::RefCell;
use std::io::Read;
use std::path::Path;
use std::rc::Rc;

pub struct Preview {
    pub key: String,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone)]
pub struct Row {
    pub title: String,
    pub sub: String,
    pub on: Option<bool>,
    pub warn: bool,
}

#[derive(Clone, Default)]
pub struct State {
    pub tab: u8,
    pub page: usize,
    pub per_page: usize,
    pub open: Option<usize>,
    pub note: String,
    pub dirty: bool,
    pub mods: Rc<Vec<ModInfo>>,
    pub rows: Vec<Row>,
    pub loadouts: Vec<(String, Vec<String>)>,
    pub restores: Vec<tube_tools::Restore>,
    pub worlds: Vec<String>,
    pub world: usize,
    pub previews: Rc<Vec<Preview>>,
}

thread_local! {
    static ST: RefCell<State> = RefCell::new(State { dirty: true, per_page: 3, ..State::default() });
}

const MODS_DIR: &str = "horizon-mods";
const LOADOUTS: &str = "tube-loadouts.txt";
/// Tube Launcher: well-known online-mode (premium account) Java servers, as name, address and
/// what they are about. Which game versions each one lets in is its own choice.
const SERVERS: [(&str, &str, &str); 9] = [
    ("Hypixel", "mc.hypixel.net", "Minigames, Bed Wars, SkyBlock"),
    ("MCC Island", "play.mccisland.net", "Event-style minigames"),
    ("CubeCraft", "play.cubecraft.net", "Minigames, EggWars, SkyWars"),
    ("Wynncraft", "play.wynncraft.com", "MMORPG with quests and classes"),
    ("2b2t", "2b2t.org", "Anarchy survival"),
    ("Complex Gaming", "hub.mc-complex.com", "Modded and Pokemon"),
    ("Mineberry", "go.mineberry.org", "Survival and towny"),
    ("MineSuperior", "hub.mcs.gg", "Survival, SkyBlock, Lifesteal"),
    ("Vortex Network", "sm.vortexnetwork.net", "Prison, SkyBlock, Survival"),
];

pub fn scan(game: &Path) -> Vec<ModInfo> {
    let on = ModList::load(game);
    let mut out = Vec::new();
    let Ok(read) = std::fs::read_dir(game.join(MODS_DIR)) else {
        return out;
    };
    for entry in read.flatten() {
        let file = entry.file_name().to_string_lossy().into_owned();
        if !file.to_ascii_lowercase().ends_with(".hmod") {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if !meta.is_file() || meta.len() > 256 << 20 {
            continue;
        }
        let Some(info) = read_mod(&entry.path(), &file, meta.len(), &on) else {
            continue;
        };
        out.push(info);
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn read_mod(path: &Path, file: &str, size: u64, on: &ModList) -> Option<ModInfo> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let mut text = String::new();
    {
        let mut manifest = archive.by_name("horizon-mod.toml").ok()?;
        (&mut manifest).take(1 << 20).read_to_string(&mut text).ok()?;
    }
    let table: toml::Table = toml::from_str(&text).ok()?;
    let stem = file.strip_suffix(".hmod").unwrap_or(file).to_owned();
    let id = table
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .unwrap_or(stem);
    let name = table
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| id.clone());
    let version = table
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("?")
        .to_owned();
    let deps = table
        .get("dependencies")
        .and_then(|v| v.as_table())
        .map(|t| t.keys().cloned().collect())
        .unwrap_or_default();
    let assets: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .map(|n| n.into_owned())
        .filter(|n| n.starts_with("assets/") && !n.ends_with('/'))
        .take(20_000)
        .collect();
    let enabled = on.enabled.contains(&id) && !on.disabled.contains(&id);
    Some(ModInfo {
        file: file.to_owned(),
        id,
        name,
        version,
        size,
        enabled,
        deps,
        assets,
    })
}

fn load_previews(game: &Path, info: &ModInfo) -> Vec<Preview> {
    let mut out = Vec::new();
    let Ok(file) = std::fs::File::open(game.join(MODS_DIR).join(&info.file)) else {
        return out;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return out;
    };
    let mut paths: Vec<&String> = info
        .assets
        .iter()
        .filter(|a| a.contains("/textures/") && a.to_ascii_lowercase().ends_with(".png"))
        .collect();
    paths.sort_by_key(|p| {
        let l = p.to_ascii_lowercase();
        (!(l.contains("/item/") || l.contains("/block/")), (*p).clone())
    });
    for (i, path) in paths.into_iter().take(12).enumerate() {
        let Ok(mut entry) = archive.by_name(path) else {
            continue;
        };
        let mut bytes = Vec::new();
        if (&mut entry).take(400 * 1024).read_to_end(&mut bytes).is_err() {
            continue;
        }
        let Ok(img) = image::load_from_memory(&bytes) else {
            continue;
        };
        let img = if img.width().max(img.height()) > 64 {
            img.resize(64, 64, image::imageops::FilterType::Nearest)
        } else {
            img
        };
        let rgba = img.to_rgba8();
        out.push(Preview {
            key: format!("tube-pv-{}-{}-{i}", info.id, info.size),
            w: rgba.width(),
            h: rgba.height(),
            rgba: rgba.into_raw(),
        });
    }
    out
}

fn reload(s: &mut State, game: &Path) {
    s.mods = Rc::new(scan(game));
    s.loadouts = std::fs::read_to_string(game.join(LOADOUTS))
        .map(|t| tube_tools::parse_loadouts(&t))
        .unwrap_or_default();
    s.worlds = std::fs::read_dir(game.join("saves"))
        .map(|r| {
            let mut v: Vec<String> = r
                .flatten()
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            v.sort_by_key(|n| n.to_lowercase());
            v
        })
        .unwrap_or_default();
    if s.world >= s.worlds.len() {
        s.world = 0;
    }
    s.restores = tube_tools::list_restores(game);
    s.rows = match s.tab {
        0 => s
            .mods
            .iter()
            .map(|m| Row {
                title: format!("{} {}", m.name, m.version),
                sub: format!("{} KiB, {} asset files", m.size.div_ceil(1024), m.assets.len()),
                on: Some(m.enabled),
                warn: false,
            })
            .collect(),
        1 => tube_tools::loadout_rows(&s.loadouts)
            .into_iter()
            .map(|(name, n)| Row {
                title: name,
                sub: match n {
                    Some(n) => format!("{n} mods saved"),
                    None => "empty: press Save to store the mods now on".to_owned(),
                },
                on: None,
                warn: false,
            })
            .collect(),
        2 => tube_tools::radar(&s.mods)
            .into_iter()
            .map(|f| Row {
                title: f.text,
                sub: String::new(),
                on: None,
                warn: f.level == Level::Warn,
            })
            .collect(),
        4 => SERVERS
            .iter()
            .map(|(name, address, about)| Row {
                title: format!("{name}  {address}"),
                sub: (*about).to_owned(),
                on: None,
                warn: false,
            })
            .collect(),
        _ => s
            .restores
            .iter()
            .map(|r| Row {
                title: format!("{}  {}", r.world, r.stamp),
                sub: format!("{} files, {} MiB", r.files, r.bytes >> 20),
                on: None,
                warn: false,
            })
            .collect(),
    };
    let pages = s.rows.len().div_ceil(s.per_page.max(1)).max(1);
    if s.page >= pages {
        s.page = pages - 1;
    }
    s.dirty = false;
}

pub fn snapshot(game: &Path) -> State {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        if s.dirty {
            reload(&mut s, game);
        }
        s.clone()
    })
}

pub fn mark_dirty() {
    ST.with(|s| s.borrow_mut().dirty = true);
}

pub fn set_per_page(n: usize) {
    ST.with(|s| s.borrow_mut().per_page = n.clamp(1, 8));
}

pub fn tab() -> u8 {
    ST.with(|s| s.borrow().tab)
}

pub fn set_tab(tab: u8) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.tab = tab.min(4);
        s.page = 0;
        s.open = None;
        s.note.clear();
        s.dirty = true;
    });
}

pub fn turn_page(forward: bool) {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let pages = s.rows.len().div_ceil(s.per_page.max(1)).max(1);
        if forward {
            s.page = (s.page + 1).min(pages - 1);
        } else {
            s.page = s.page.saturating_sub(1);
        }
    });
}

pub fn back() {
    ST.with(|s| s.borrow_mut().open = None);
}

pub fn next_world() {
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let n = s.worlds.len().max(1);
        s.world = (s.world + 1) % n;
    });
}

fn say(s: &mut State, text: impl Into<String>) {
    s.note = text.into();
    s.dirty = true;
}

fn set_mod(on: &mut ModList, id: &str, enable: bool) {
    if enable {
        on.disabled.remove(id);
        on.enabled.insert(id.to_owned());
    } else {
        on.enabled.remove(id);
        on.disabled.insert(id.to_owned());
    }
}

/// The date and time in UTC as `YYYYMMDD-HHMMSS`.
pub fn stamp_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The row button: `second` is the right-hand button.
pub fn act(game: &Path, index: usize, second: bool) {
    ST.with(|cell| {
        let mut s = cell.borrow_mut();
        match s.tab {
            0 => {
                let Some(m) = s.mods.get(index).cloned() else { return };
                if second {
                    let mut on = ModList::load(game);
                    set_mod(&mut on, &m.id, !m.enabled);
                    on.save(game);
                    say(&mut s, format!("{} is now {}. Takes effect at the next game start.", m.name, if m.enabled { "off" } else { "on" }));
                } else {
                    let previews = load_previews(game, &m);
                    s.previews = Rc::new(previews);
                    s.open = Some(index);
                }
            }
            1 => {
                let rows = tube_tools::loadout_rows(&s.loadouts);
                let Some((name, _)) = rows.get(index).cloned() else { return };
                if second {
                    let ids: Vec<String> = s.mods.iter().filter(|m| m.enabled).map(|m| m.id.clone()).collect();
                    let count = ids.len();
                    s.loadouts.retain(|(n, _)| *n != name);
                    s.loadouts.push((name.clone(), ids));
                    let text = tube_tools::serialize_loadouts(&s.loadouts);
                    match std::fs::write(game.join(LOADOUTS), text) {
                        Ok(()) => say(&mut s, format!("{name} saved with {count} mods.")),
                        Err(e) => say(&mut s, format!("Could not save: {e}")),
                    }
                } else {
                    let Some((_, wanted)) = s.loadouts.iter().find(|(n, _)| *n == name).cloned() else {
                        say(&mut s, format!("{name} is empty. Press Save first."));
                        return;
                    };
                    let installed: Vec<String> = s.mods.iter().map(|m| m.id.clone()).collect();
                    let (on_ids, off_ids) = tube_tools::loadout_switch(&installed, &wanted);
                    let mut list = ModList::load(game);
                    for id in &on_ids {
                        set_mod(&mut list, id, true);
                    }
                    for id in &off_ids {
                        set_mod(&mut list, id, false);
                    }
                    list.save(game);
                    say(&mut s, format!("{name}: {} on, {} off. Takes effect at the next game start.", on_ids.len(), off_ids.len()));
                }
            }
            4 => {
                let Some((name, address, _)) = SERVERS.get(index) else { return };
                crate::ha_launcher::platform::clipboard_set(address);
                say(&mut s, format!("{name}: {address} copied. In the game open Multiplayer, Add Server and paste it."));
            }
            3 => {
                let Some(point) = s.restores.get(index).cloned() else { return };
                match tube_tools::restore(game, &point, &stamp_now()) {
                    Ok(()) => say(&mut s, format!("{} restored. The old version is kept in restore-points.", point.world)),
                    Err(e) => say(&mut s, e),
                }
            }
            _ => {}
        }
    });
}

pub fn create_restore(game: &Path) {
    ST.with(|cell| {
        let mut s = cell.borrow_mut();
        let Some(world) = s.worlds.get(s.world).cloned() else {
            say(&mut s, "No world to save.");
            return;
        };
        match tube_tools::make_restore(game, &world, &stamp_now()) {
            Ok(p) => say(&mut s, format!("Restore point of {world}: {} files, {} MiB.", p.files, p.bytes >> 20)),
            Err(e) => say(&mut s, e),
        }
    });
}
