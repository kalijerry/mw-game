//! 看监控屏的场景：一个围着牲畜的院子装着一只探头，出生点前面两面屏墙，一面看院子，一面看自己。

use crate::hosted::{at, fill, settle};
use anyhow::Result;
use mw_network::authority::Scene;
use mw_play::{ANIMAL_DAIRY_KIND, ANIMAL_FOWL_KIND};

/// 监控屏站点系统的标识。
const SCREEN_SYSTEM: &str = "base:monitor";

/// 院子：围墙里养几头牲畜，西墙上的探头朝东看进去。
fn pen(scene: &mut Scene<'_>) -> Result<()> {
    fill(scene, 8..=16, 1..=5, -12..=-2, "cobble")?;
    fill(scene, 9..=15, 1..=5, -11..=-3, "air")?;
    // 南墙开一道矮窗，走过去能直接对照画面。
    fill(scene, 10..=14, 2..=3, -2..=-2, "glass")?;
    for (kind, x, z) in [
        (ANIMAL_DAIRY_KIND, 12, -8),
        (ANIMAL_DAIRY_KIND, 13, -5),
        (ANIMAL_FOWL_KIND, 11, -7),
        (ANIMAL_FOWL_KIND, 14, -7),
    ] {
        let p = at(x, 1, z);
        let feet = [p[0] * 1_000 + 500, p[1] * 1_000, p[2] * 1_000 + 500];
        scene.summon(kind, feet)?;
    }
    Ok(())
}

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    pen(scene)?;
    // 屏前铺一块水泥地，免得高草挡住屏。
    fill(scene, -4..=4, 0..=0, -6..=1, "concrete")?;
    // 院子探头嵌在西墙里：背后贴线缆，线缆顺墙外下到电源。
    fill(scene, 7..=7, 4..=4, -7..=-7, "cable_t4")?;
    fill(scene, 7..=7, 1..=3, -7..=-7, "cable_t4")?;
    fill(scene, 7..=7, 1..=1, -6..=-6, "creative_source")?;
    scene.put(at(8, 4, -7), "camera_probe:east")?;
    // 屏墙背后的探头：回头看出生点。
    fill(scene, 0..=0, 1..=3, -7..=-7, "cable_t4")?;
    fill(scene, 0..=0, 1..=1, -8..=-8, "creative_source")?;
    scene.put(at(0, 3, -6), "camera_probe:south")?;
    // 两面屏墙，中间隔一列；各点一块，其余的跟着它。
    for (xs, clicked, camera) in [(-3..=-1, -2, at(8, 4, -7)), (1..=3, 2, at(0, 3, -6))] {
        for x in xs {
            for y in 1..=2 {
                scene.put(at(x, y, -6), "monitor_screen:south")?;
            }
        }
        settle(scene, 10)?;
        let spec = format!("{} {} {}", camera[0], camera[1], camera[2]);
        scene.command(SCREEN_SYSTEM, "bind", at(clicked, 1, -6), &spec)?;
    }
    settle(scene, 30)?;
    Ok(())
}
