//! 仪式祭台：正前方一座祭台，外面摆好半径 7 的法阵，里面是花草和一片刚种下的小麦。

use crate::hosted::{at, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 祭台相对出生点往北几格。
const ALTAR_Z: i32 = -10;
/// 法阵半径。
const RADIUS: i32 = 7;
/// 祭台旁供储量评分的植物，每种一排六株。
const PLANTS: [(&str, i32); 4] = [
    ("flower_red", -2),
    ("flower_yellow", -1),
    ("flower_blue", 1),
    ("fern", 2),
];

pub(crate) fn build(scene: &mut Scene<'_>) -> Result<()> {
    // 先摆植物和刻线，祭台放下时第一轮扫描就看得到。
    for (name, z) in PLANTS {
        for x in (-4..=4).filter(|x| (2..=4).contains(&i32::abs(*x))) {
            scene.put(at(x, 1, ALTAR_Z + z), name)?;
        }
    }
    for x in -RADIUS..=RADIUS {
        for z in -RADIUS..=RADIUS {
            if f64::from(x * x + z * z).sqrt().round() == f64::from(RADIUS) {
                scene.put(at(x, 1, ALTAR_Z + z), "ritual_circle_mark")?;
            }
        }
    }
    for x in -3..=3 {
        for z in [-5, -4] {
            scene.put(at(x, 1, ALTAR_Z + z), "crop_wheat_s1")?;
        }
    }
    scene.put(at(0, 1, ALTAR_Z), "ritual_altar")?;
    settle(scene, 30)?;
    Ok(())
}
