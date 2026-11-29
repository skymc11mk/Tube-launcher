//! Tube Launcher: data packs from Modrinth, downloaded straight into a world.

use crate::ha_launcher::browser::{self, Kind, Project, Query, Source};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc;

enum Msg {
    Items(Result<Vec<Project>, String>),
    Done(String),
}

#[derive(Default)]
struct Net {
    items: Vec<Project>,
    loading: bool,
    note: String,
    page: usize,
    rx: Option<mpsc::Receiver<Msg>>,
}

thread_local! {
    static NET: RefCell<Net> = RefCell::new(Net::default());
}

pub struct View {
    pub titles: Vec<(String, String)>,
    pub loading: bool,
    pub note: String,
    pub page: usize,
}

fn poll(n: &mut Net) {
    loop {
        let Some(rx) = &n.rx else { return };
        match rx.try_recv() {
            Ok(Msg::Items(Ok(items))) => {
                n.note = format!("{} data packs from Modrinth", items.len());
                n.items = items;
                n.loading = false;
            }
            Ok(Msg::Items(Err(e))) => {
                n.note = format!("Could not load Modrinth: {e}");
                n.loading = false;
            }
            Ok(Msg::Done(text)) => {
                n.note = text;
                n.loading = false;
            }
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                n.loading = false;
                n.rx = None;
                return;
            }
        }
    }
}

pub fn view() -> View {
    NET.with(|n| {
        let mut n = n.borrow_mut();
        poll(&mut n);
        View {
            titles: n
                .items
                .iter()
                .map(|p| (p.title.clone(), p.author.clone()))
                .collect(),
            loading: n.loading,
            note: n.note.clone(),
            page: n.page,
        }
    })
}

pub fn turn_page(forward: bool, per_page: usize) {
    NET.with(|n| {
        let mut n = n.borrow_mut();
        let pages = n.items.len().div_ceil(per_page.max(1)).max(1);
        if forward {
            n.page = (n.page + 1).min(pages - 1);
        } else {
            n.page = n.page.saturating_sub(1);
        }
    });
}

/// Loads the most downloaded data packs the first time.
pub fn load_if_empty() {
    NET.with(|n| {
        let mut n = n.borrow_mut();
        if n.loading || !n.items.is_empty() {
            return;
        }
        n.loading = true;
        n.note = "Loading data packs from Modrinth...".into();
        let (tx, rx) = mpsc::channel();
        n.rx = Some(rx);
        std::thread::spawn(move || {
            let mut query = Query::new("", Kind::DataPack);
            query.everything = true;
            query.limit = 40;
            let _ = tx.send(Msg::Items(browser::modrinth::Modrinth.search(&query)));
        });
    });
}

/// Downloads data pack number `index` into `dest` (a world's `datapacks` folder).
pub fn get(index: usize, dest: PathBuf) {
    NET.with(|n| {
        let mut n = n.borrow_mut();
        if n.loading {
            n.note = "Wait for the current download.".into();
            return;
        }
        let Some(project) = n.items.get(index).cloned() else {
            return;
        };
        n.loading = true;
        n.note = format!("Downloading {}...", project.title);
        let (tx, rx) = mpsc::channel();
        n.rx = Some(rx);
        std::thread::spawn(move || {
            let result = (|| -> Result<String, String> {
                let source = browser::modrinth::Modrinth;
                let versions = source.versions(&project)?;
                let usable = |v: &&browser::Version| {
                    v.blocked.is_none()
                        && v.file()
                            .is_some_and(|f| f.name.to_ascii_lowercase().ends_with(".zip"))
                };
                let version = versions
                    .iter()
                    .filter(usable)
                    .find(|v| v.game_versions.iter().any(|g| g == browser::GAME))
                    .or_else(|| versions.iter().find(usable))
                    .ok_or_else(|| format!("{} has no .zip to download.", project.title))?;
                let file = version
                    .file()
                    .ok_or_else(|| format!("{} has no file.", project.title))?;
                source.fetch(file, &dest, &|_| {})?;
                Ok(format!("{} is in the world. Open the world to use it.", project.title))
            })();
            let _ = tx.send(Msg::Done(match result {
                Ok(text) => text,
                Err(e) => format!("Download failed: {e}"),
            }));
        });
    });
}

/// Installs a `.hpack` file from the modpacks folder.
pub fn install_pack(path: PathBuf) {
    NET.with(|n| {
        let mut n = n.borrow_mut();
        if n.loading {
            n.note = "Wait for the current task.".into();
            return;
        }
        n.loading = true;
        n.note = "Installing the modpack...".into();
        let (tx, rx) = mpsc::channel();
        n.rx = Some(rx);
        std::thread::spawn(move || {
            let text = match browser::horizon::pack::install_file(&path, &|_, _| {}) {
                Ok(text) => text,
                Err(e) => format!("Install failed: {e}"),
            };
            let _ = tx.send(Msg::Done(text));
        });
    });
}

/// What the install or download is saying now.
pub fn note() -> String {
    NET.with(|n| {
        let mut n = n.borrow_mut();
        poll(&mut n);
        n.note.clone()
    })
}
