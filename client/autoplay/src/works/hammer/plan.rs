//! 蒸汽锤台位的纯几何规划与等待上限计算（不依赖世界与玩家状态）。

use mw_world::{BlockPos, Coord};
use std::collections::BTreeSet;

/// 锅炉升温（100 秒）加低供汽倍率（4 倍），再留出余量。
const WARM_UP: f64 = 120.0;
const SLOW: f64 = 4.0;
const PATIENCE: f64 = 6.0;

/// 相对于蒸汽机主格的摆放规划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HammerRig {
    /// 蒸汽锤主格。
    pub(super) hammer: [i32; 3],
    /// 蒸汽机主格（原点 `[0, 0, 0]`）。
    pub(super) engine: [i32; 3],
    /// 小锅炉位置。
    pub(super) boiler: [i32; 3],
    /// 取水机位置（脚下一格挖坑倒水）。
    pub(super) pump: [i32; 3],
    /// 按摆放先后排列的全部单格及主格。
    pub(super) pieces: Vec<(&'static str, [i32; 3])>,
}

/// 根据蒸汽机朝北占地（含主格）生成无重叠、管线从西向东流的蒸汽锤台位。
pub(super) fn plan_rig(engine_cells: &[[i32; 3]]) -> Result<HammerRig, String> {
    if engine_cells.is_empty() {
        return Err("蒸汽机占地为空".into());
    }
    let min_x = engine_cells.iter().map(|c| c[0]).min().unwrap_or(0);
    let min_z = engine_cells.iter().map(|c| c[2]).min().unwrap_or(0);
    let gearbox = [0, 0, min_z - 1];
    let hammer = [0, 0, min_z - 2];
    let steam_pipe = [min_x - 1, 0, 0];
    let boiler = [min_x - 2, 0, 0];
    let water_pipe = [min_x - 3, 0, 0];
    let pump = [min_x - 4, 0, 0];
    let pieces = vec![
        ("steam_engine_t2", [0, 0, 0]),
        ("gearbox", gearbox),
        ("steam_hammer_t2", hammer),
        ("fluid_pipe", steam_pipe),
        ("boiler_small_t0", boiler),
        ("fluid_pipe", water_pipe),
        ("water_pump_t0", pump),
    ];
    let mut used: BTreeSet<[i32; 3]> = engine_cells.iter().copied().collect();
    for &(name, pos) in &pieces[1..] {
        if !used.insert(pos) {
            return Err(format!("蒸汽锤台位 {name} 在 {pos:?} 发生重叠"));
        }
    }
    Ok(HammerRig {
        hammer,
        engine: [0, 0, 0],
        boiler,
        pump,
        pieces,
    })
}

/// 蒸汽锤单步等待上限（游戏秒）。
pub(super) fn step_limit(secs: f64, lots: u32) -> f64 {
    WARM_UP + secs * f64::from(lots) * SLOW * PATIENCE + 60.0
}

/// 基于 64 位世界原点按格偏移计算目标坐标。
pub(super) fn cell_of(origin: BlockPos, d: [i32; 3]) -> BlockPos {
    BlockPos::new(
        origin.x + Coord::from(d[0]),
        origin.y + Coord::from(d[1]),
        origin.z + Coord::from(d[2]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_multiblock_engine_hammer_rig_without_overlap() {
        let mut cells = Vec::new();
        for x in -1..=1 {
            for y in 0..=1 {
                for z in 0..=1 {
                    cells.push([x, y, z]);
                }
            }
        }
        let rig = plan_rig(&cells).expect("valid 3x2x2 engine rig");
        assert!(rig.pieces.contains(&("gearbox", [0, 0, -1])));
        assert_eq!(rig.hammer, [0, 0, -2]);
        assert!(rig.pieces.contains(&("fluid_pipe", [-2, 0, 0])));
        assert_eq!(rig.boiler, [-3, 0, 0]);
        assert!(rig.pieces.contains(&("fluid_pipe", [-4, 0, 0])));
        assert_eq!(rig.pump, [-5, 0, 0]);
        assert_eq!(
            cell_of(
                BlockPos::new(1_000_000_000_000, 65, -2_000_000_000_000),
                rig.pump
            ),
            BlockPos::new(999_999_999_995, 65, -2_000_000_000_000)
        );
        assert!(plan_rig(&[]).is_err());
    }

    #[test]
    fn step_limit_covers_warmup_and_low_steam_rate() {
        let limit = step_limit(2.0, 1);
        assert!(limit > 220.0 && limit < 240.0, "limit={limit}");
        assert!(step_limit(1.0, 8) > step_limit(1.0, 1));
    }
}
