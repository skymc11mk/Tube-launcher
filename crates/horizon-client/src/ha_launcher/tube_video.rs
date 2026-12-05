//! Tube Launcher: resets the video options, or sets them to suit this phone.
//! Works on `options.txt` (one `key:value` per line); the game reads it at its next start.

use std::path::Path;

/// The video keys the reset button gives back to the game's own defaults.
const VIDEO_KEYS: &[&str] = &[
    "ao",
    "biomeBlendRadius",
    "chunkSectionFadeInTime",
    "cutoutLeaves",
    "enableVsync",
    "entityDistanceScaling",
    "entityShadows",
    "maxAnisotropyBit",
    "textureFiltering",
    "maxFps",
    "improvedTransparency",
    "mipmapLevels",
    "particles",
    "renderClouds",
    "cloudRange",
    "renderDistance",
    "simulationDistance",
    "vignette",
    "weatherRadius",
    "graphicsPreset",
    "screenEffectScale",
    "fovEffectScale",
    "darknessEffectScale",
    "glintSpeed",
    "glintStrength",
    "gamma",
];

/// What this phone has: cores and memory in MiB (0 when unknown).
pub struct Device {
    pub cores: usize,
    pub memory_mib: u64,
}

pub fn device() -> Device {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let memory_mib = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|t| {
            t.lines()
                .find(|l| l.starts_with("MemTotal:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|kb| kb.parse::<u64>().ok())
        })
        .map(|kb| kb / 1024)
        .unwrap_or(0);
    Device { cores, memory_mib }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Tier {
    Low,
    Mid,
    High,
}

pub fn tier(d: &Device) -> Tier {
    if d.cores <= 4 || (d.memory_mib != 0 && d.memory_mib < 4800) {
        Tier::Low
    } else if d.memory_mib != 0 && d.memory_mib < 6000 {
        Tier::Mid
    } else {
        Tier::High
    }
}

fn settings(t: Tier) -> Vec<(&'static str, &'static str)> {
    match t {
        Tier::Low => vec![
            ("renderDistance", "3"),
            ("simulationDistance", "4"),
            ("maxFps", "60"),
            ("mipmapLevels", "0"),
            ("biomeBlendRadius", "0"),
            ("particles", "2"),
            ("entityShadows", "false"),
            ("ao", "false"),
            ("vignette", "false"),
            ("weatherRadius", "3"),
            ("cloudRange", "16"),
        ],
        Tier::Mid => vec![
            ("renderDistance", "6"),
            ("simulationDistance", "6"),
            ("maxFps", "60"),
            ("mipmapLevels", "2"),
            ("biomeBlendRadius", "1"),
            ("particles", "1"),
            ("entityShadows", "false"),
            ("ao", "true"),
            ("weatherRadius", "5"),
            ("cloudRange", "48"),
        ],
        Tier::High => vec![
            ("renderDistance", "10"),
            ("simulationDistance", "8"),
            ("maxFps", "90"),
            ("mipmapLevels", "4"),
            ("biomeBlendRadius", "2"),
            ("particles", "0"),
            ("entityShadows", "true"),
            ("ao", "true"),
        ],
    }
}

/// `text` without the lines of `drop`, then `set` appended. Other lines stay as they are.
pub fn edit(text: &str, drop: &[&str], set: &[(&str, &str)]) -> String {
    let mut out: Vec<String> = text
        .lines()
        .filter(|l| {
            let key = l.split(':').next().unwrap_or("");
            !drop.contains(&key) && !set.iter().any(|(k, _)| *k == key)
        })
        .map(str::to_owned)
        .collect();
    out.extend(set.iter().map(|(k, v)| format!("{k}:{v}")));
    let mut text = out.join("\n");
    text.push('\n');
    text
}

fn rewrite(game: &Path, drop: &[&str], set: &[(&str, &str)]) -> Result<(), String> {
    let file = game.join("options.txt");
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    if !old.is_empty() {
        let _ = std::fs::copy(&file, game.join("options.txt.tube-backup"));
    }
    std::fs::write(&file, edit(&old, drop, set)).map_err(|e| format!("Could not write options.txt: {e}"))
}

/// Gives every video option back to the game's defaults.
pub fn reset(game: &Path) -> String {
    match rewrite(game, VIDEO_KEYS, &[]) {
        Ok(()) => "Video settings reset to the game's defaults. Applies at the next game start.".to_owned(),
        Err(e) => e,
    }
}

/// Sets the video options for this phone's cores and memory.
pub fn optimize(game: &Path) -> String {
    let d = device();
    let t = tier(&d);
    let set = settings(t);
    match rewrite(game, &["graphicsPreset"], &set) {
        Ok(()) => format!(
            "Set for this phone ({} cores, {} MB): {}. Applies at the next game start.",
            d.cores,
            d.memory_mib,
            match t {
                Tier::Low => "low settings for speed",
                Tier::Mid => "balanced settings",
                Tier::High => "high settings",
            }
        ),
        Err(e) => e,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_drops_and_sets_without_touching_other_lines() {
        let out = edit("lang:en_us\nrenderDistance:32\nao:true\n", &["ao"], &[("renderDistance", "4")]);
        assert_eq!(out, "lang:en_us\nrenderDistance:4\n");
    }

    #[test]
    fn tiers_follow_cores_and_memory() {
        assert_eq!(tier(&Device { cores: 8, memory_mib: 3000 }), Tier::Low);
        assert_eq!(tier(&Device { cores: 8, memory_mib: 3800 }), Tier::Low);
        assert_eq!(tier(&Device { cores: 8, memory_mib: 5600 }), Tier::Mid);
        assert_eq!(tier(&Device { cores: 8, memory_mib: 8192 }), Tier::High);
        assert_eq!(tier(&Device { cores: 4, memory_mib: 8192 }), Tier::Low);
    }
}
