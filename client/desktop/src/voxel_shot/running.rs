//! 要世界走拍的 `MW_DEMO` 布景：在本进程服务端上搭，画面这边照常收区块。

use super::{circuit, demos, machines, stage::Stage};
use mw_net_glue::Scene;
use mw_world::{coord, BlockPos, Coord};

pub(super) type Cell = [Coord; 3];

pub(super) fn offset(at: Cell, d: [i32; 3]) -> Cell {
    std::array::from_fn(|i| at[i] + coord(d[i]))
}

pub(super) fn pos([x, y, z]: Cell) -> BlockPos {
    BlockPos::new(x, y, z)
}

/// 摆一格；没有这种方块就说一声。
pub(super) fn put(scene: &mut Scene<'_>, at: Cell, name: &str) {
    if let Err(e) = scene.put(at, name) {
        eprintln!("{e:#}");
    }
}

pub(super) fn beats(scene: &mut Scene<'_>, n: usize) {
    if let Err(e) = scene.beats(n) {
        eprintln!("走拍失败：{e:#}");
    }
}

/// `kind` 是服务端布景就搭好返回 `true`，位置相对玩家脚下。
pub(super) fn build(kind: &str, stage: &mut Stage) -> Result<bool, String> {
    let run: fn(&mut Scene<'_>, Cell) = match kind {
        "stream" => demos::demo_stream,
        "bend" => demos::demo_bend,
        "tank" => demos::demo_tank,
        "circuit" => circuit::build,
        "machines" => machines::build,
        "early" => machines::early,
        "assembly" => machines::assembly,
        "plate_line" => machines::plate_line,
        "steelworks" => machines::steelworks,
        _ => return Ok(false),
    };
    let Stage::Hosted(world) = stage else {
        return Err(format!("MW_DEMO={kind} 要带机位（MW_SPOTS）"));
    };
    let stood = world.game.player().body.pos;
    let feet = mw_player::cell_at(stood);
    let feet = [feet.x, feet.y, feet.z];
    world.stage(move |scene| run(scene, feet))?;
    // 区块换新的那一下画面这边可能脚下落空，摆回原处。
    world.game.player_mut().teleport(stood.as_vec3());
    Ok(true)
}
