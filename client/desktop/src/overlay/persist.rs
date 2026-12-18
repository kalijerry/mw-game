//! 路标与家的存取：世界目录下的 `waypoints.txt`。没有世界目录时不存。

use mw_map::Waypoints;
use std::path::{Path, PathBuf};

fn file(world: Option<&Path>) -> Option<PathBuf> {
    world.map(|w| w.join("waypoints.txt"))
}

pub fn load(world: Option<&Path>) -> Waypoints {
    file(world)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| Waypoints::from_text(&t))
        .unwrap_or_default()
}

pub fn save(world: Option<&Path>, points: &Waypoints) {
    if let Some(f) = file(world) {
        if let Err(e) = std::fs::write(&f, points.to_text()) {
            eprintln!("路标写不进 {}：{e}", f.display());
        }
    }
}
