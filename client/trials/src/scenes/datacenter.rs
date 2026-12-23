//! 数据中心：按小机房图纸搭好，接电、灌水、备料，交换机柜旁贴着一块库网控制核。

use super::{at, id, reach, stand};
use mw_play::{VoxelGame, HALL_PRINTS};
use mw_showcase::ctx::{put, settle};
use mw_world::{BlockPos, AIR};

/// 终端在世界里的位置；机房从这里往东、往南铺。
const TERMINAL: (i32, i32) = (-11, -22);
/// 进料口里备的料。
const STOCK: [(&str, u32); 3] = [("control_board_t5", 32), ("ic_g3", 64), ("plate_steel", 64)];

pub(crate) fn datacenter(game: &mut VoxelGame) -> Result<(), String> {
    let print = HALL_PRINTS.iter().find(|p| p.id == "data_shop");
    let print = print.ok_or("缺数据机房图纸")?;
    let terminal = at(TERMINAL.0, 1, TERMINAL.1);
    // 图纸上的格子换到世界里。
    let cell = |c: [i32; 3]| {
        let from = [0, 1, 2].map(|i| c[i] - print.terminal[i]);
        terminal.offset(from)
    };
    for c in [[0, 0, 0], print.last] {
        reach(game, cell(c))?;
    }
    set(game, terminal, print.terminal_block)?;
    let air = |_| Some(AIR);
    let plan = print.plan(game.registry(), terminal, 0, air);
    for (pos, block) in plan.ok_or("图纸里有查不到的方块")?.gaps() {
        put(game, pos, block)?;
    }
    for z in [4, 8] {
        set(game, cell([25, 1, z]), "cable_t6")?;
        set(game, cell([26, 1, z]), "creative_source")?;
        // 整间机房的用电超过两台创造电源，每口再贴一台。
        set(game, cell([25, 2, z]), "creative_source")?;
    }
    set(game, cell([21, 1, 8]), "vault_hub_core")?;
    settle(game, 40);
    let ind = game.industry().ok_or("工业未装配")?;
    for (item, n) in STOCK {
        let found = ind.items().id(item).ok_or(format!("缺少物品 {item}"))?.0;
        ind.with_machine(cell([0, 1, 4]), |m| m.input.insert(found, n))
            .ok_or("进料口不是机器")?;
    }
    let water = ind.shop.fluid_id("distilled_water").ok_or("缺蒸馏水")?;
    let fill = ind.with_machine(cell([0, 1, 12]), |m| match m.tanks_in[0].write() {
        Ok(mut tank) => tank.fill(water, 8_000).is_ok(),
        Err(_) => false,
    });
    if fill != Some(true) {
        return Err("进液口灌不进水".into());
    }
    stand(game, 0, 0)
}

fn set(game: &mut VoxelGame, pos: BlockPos, name: &str) -> Result<(), String> {
    let block = id(game, name)?;
    put(game, pos, block)
}
