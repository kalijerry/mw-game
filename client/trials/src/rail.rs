//! 铁路分线的场景：一座起点站给两座目的地送砾石，两头设了缺货量，送够就停。

use crate::hosted::{at, fill, settle};
use anyhow::{ensure, Context, Result};
use mw_network::authority::Scene;
use mw_world::BlockPos;

/// 起点站、近处和远处目的地的 `x`。
const STATIONS: [i32; 3] = [-6, 8, 22];
/// 近处和远处目的地的缺货量。
const NEED: [u16; 2] = [128, 64];

fn set(scene: &mut Scene<'_>, x: i32, spec: &str) -> Result<()> {
    let p = at(x, 1, -7);
    let setting = mw_play::parse_rail(spec).context("不是车站设置")?;
    let done = scene
        .factory()?
        .set_rail(BlockPos::new(p[0], p[1], p[2]), setting);
    ensure!(done, "车站没认下 {spec}");
    Ok(())
}

pub(crate) fn lines(scene: &mut Scene<'_>) -> Result<()> {
    fill(scene, -14..=30, 0..=0, -12..=1, "stone")?;
    for x in -12..=28 {
        scene.put(at(x, 1, -8), "rail_track:east")?;
    }
    for x in STATIONS {
        scene.put(at(x, 1, -7), "rail_station")?;
    }
    scene.put(at(STATIONS[0] + 1, 1, -6), "rail_chute")?;
    for x in &STATIONS[1..] {
        scene.put(at(x + 1, 1, -6), "rail_tippler")?;
    }
    settle(scene, 30)?;
    // 车站设置用的是玩家按钮发出的同一段文字。
    for x in STATIONS {
        set(scene, x, "rline:1")?;
    }
    for (x, need) in STATIONS[1..].iter().zip(NEED) {
        set(scene, *x, &format!("rneed:{need}"))?;
    }
    let home = at(STATIONS[0], 1, -7);
    scene.pour(home, "water", 16_000)?;
    for (key, n) in [
        ("rail_loco_steam", 1),
        ("rail_wagon_bulk", 2),
        ("coal", 64),
        ("gravel", 600),
    ] {
        scene.feed(home, key, n)?;
    }
    Ok(())
}
