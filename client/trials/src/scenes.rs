//! 超平坦地面上的场景。坐标以出生点为原点，`-z` 是北，也就是进场时面朝的方向。

mod catalyst;
mod datacenter;
mod highbay;
mod plants;
mod voyage;
pub(crate) use catalyst::catalyst;
pub(crate) use datacenter::datacenter;
pub(crate) use highbay::highbay;
pub(crate) use plants::*;
pub(crate) use voyage::voyage;

use glam::Vec3;
use mw_play::VoxelGame;
use mw_showcase::ctx::{goto, put, settle, wait_loaded};
use mw_world::{coord, BlockId, BlockPos, BlockRegistry};
use mw_worldgen::FLAT_SURFACE;
use std::ops::RangeInclusive;

/// 地面最上面一层实心方块的 y。
const GROUND: i32 = FLAT_SURFACE as i32;
/// 地不平时载具最多往上抬多少格。
const LIFT: i32 = 16;

pub(crate) fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), coord(GROUND + y), coord(z))
}

pub(crate) fn id(game: &VoxelGame, name: &str) -> Result<BlockId, String> {
    let full = format!("base:{name}");
    let found = game.registry().lookup(&full);
    found.ok_or_else(|| format!("没有方块 {full}"))
}

pub(crate) fn fill(
    game: &mut VoxelGame,
    xs: RangeInclusive<i32>,
    ys: RangeInclusive<i32>,
    zs: RangeInclusive<i32>,
    name: &str,
) -> Result<(), String> {
    let block = id(game, name)?;
    for x in xs {
        for z in zs.clone() {
            for y in ys.clone() {
                reach(game, at(x, y, z))?;
                put(game, at(x, y, z), block)?;
            }
        }
    }
    Ok(())
}

/// 目标区块没载入就先飞过去，离得远的地方不会自己流进来。
fn reach(game: &mut VoxelGame, at: BlockPos) -> Result<(), String> {
    if game.block(at).is_none() {
        goto(game, at)?;
    }
    Ok(())
}

/// 把玩家放到地面上的 `(x, z)`。
pub(crate) fn stand(game: &mut VoxelGame, x: i32, z: i32) -> Result<(), String> {
    goto(game, at(x, 1, z))?;
    let feet = Vec3::new(x as f32 + 0.5, GROUND as f32 + 1.05, z as f32 + 0.5);
    game.teleport(feet);
    settle(game, 10);
    Ok(())
}

/// 载具连同抬高余量占到的范围都载入才搭得下来。区块是后台陆续到的，逐块等。
/// 按区块边长取点（最长的飞艇前后各伸出十几格、高近二十格）；超出竖直视距的区块永远不会到。
fn wait_around(game: &mut VoxelGame, x: i32, z: i32) -> Result<(), String> {
    for dx in (-16..=16).step_by(8) {
        for dz in (-16..=16).step_by(8) {
            for up in (0..=24).step_by(8) {
                wait_loaded(game, at(x + dx, up, z + dz))?;
            }
        }
    }
    Ok(())
}

/// 车、飞艇、飞机停在地上，船停在水池里；卡车前方有一座装卸货的站台。
pub(crate) fn vehicles(game: &mut VoxelGame) -> Result<(), String> {
    stand(game, 0, 0)?;
    // 各停各的，前面都空着。跑道用天然石头铺，和地面一样不会被当成载具的一部分。
    fill(game, -52..=-34, -1..=0, -34..=-10, "water")?;
    fill(game, 37..=43, 0..=0, -110..=-4, "stone")?;
    let parked = [
        ("car", -14, -14),
        ("boat", -43, -19),
        ("airship", 6, -44),
        ("plane", 40, -14),
        ("truck", crate::dock::TRUCK[0], crate::dock::TRUCK[1]),
    ];
    for (kind, x, z) in parked {
        goto(game, at(x, 4, z))?;
        wait_around(game, x, z)?;
        let mut built = Err(String::new());
        for up in 1..=LIFT {
            built = game.build_vehicle(kind, at(x, up, z));
            if built.is_ok() {
                break;
            }
        }
        built.map_err(|e| format!("{kind}：{e}"))?;
        settle(game, 5);
    }
    crate::dock::station(game)?;
    stand(game, -2, 0)
}

/// 双塔天桥。进场站在南面空地上抬头看，往前走进左边的塔就是升降台。
pub(crate) fn sky_towers(game: &mut VoxelGame) -> Result<(), String> {
    mw_showcase::sky_towers::build(game)?;
    stand(game, -52, 120)
}

/// 核电站样板厂区，灌好料正在发电。
pub(crate) fn nuclear(game: &mut VoxelGame) -> Result<(), String> {
    let report = mw_showcase::nuclear::build(game)?;
    if report.failed() {
        return Err(report.lines.join("\n"));
    }
    let [x, y, z] = report.center;
    let gate = BlockPos::new(x, y + 6, z);
    mw_showcase::ctx::revive(game);
    goto(game, gate)?;
    settle(game, 5);
    Ok(())
}
