//! 样板厂区的截图：载入 `mw-showcase --vista campus-…` 生成的存档，按存档里 `campus-views.txt` 的机位逐张拍。
//!
//! 每行一个机位：名称、眼睛坐标（y 从地面算起）、偏航、俯仰（度）、时刻（小时）。
//! `MW_VIEW=17,8` 换水平与垂直视距（区块）。

use super::vista::{shoot, World};
use mw_graphics::voxel::pack::Tier;
use mw_play::VistaView;
use std::path::Path;

pub(crate) mod light_bench;

/// 超平坦预设的地面高度。
const GROUND: f32 = 64.;

pub fn run(path: &Path, world: &Path, compat: bool, tier: Tier) -> Result<(), String> {
    let only = std::env::var("MW_ONLY").ok();
    let reach: Vec<i32> = std::env::var("MW_VIEW")
        .unwrap_or_default()
        .split(',')
        .filter_map(|n| n.trim().parse().ok())
        .collect();
    let chunks = match reach[..] {
        [h, v] => (h, v),
        _ => (17, 7),
    };
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    for (name, at) in views(world, chunks)? {
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let file = path.with_file_name(format!("{stem}-{name}.png"));
        shoot(&file, World::Saved(world), &at, true, compat, tier)?;
        eprintln!("机位 {name} → {}", file.display());
    }
    Ok(())
}

/// 机位是以地面为基准的坐标，名称和六个数字由厂区生成器保存。
fn views(world: &Path, chunks: (i32, i32)) -> Result<Vec<(String, VistaView)>, String> {
    let file = world.join("campus-views.txt");
    let list = std::fs::read_to_string(&file)
        .map_err(|e| format!("读不到机位 {}：{e}", file.display()))?;
    list.lines()
        .map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next().ok_or("空的厂区机位")?;
            let n: Vec<f32> = parts
                .map(str::parse)
                .collect::<Result<_, _>>()
                .map_err(|_| format!("看不懂的机位：{line}"))?;
            let [x, y, z, yaw, pitch, hours] = n[..] else {
                return Err(format!("看不懂的机位：{line}"));
            };
            if n.iter().any(|v| !v.is_finite()) {
                return Err(format!("机位含有非有限数值：{line}"));
            }
            let at = VistaView {
                eye: [x + 0.5, y + GROUND + 0.5, z + 0.5],
                yaw,
                pitch,
                hours,
                weather: "clear",
                dry: false,
                mood: [0., 0.5, 0.5],
                clouds: 0.,
                moon: 0.5,
                chunks,
            };
            Ok((name.to_owned(), at))
        })
        .collect()
}
