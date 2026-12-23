//! 立体仓库：通电的操作台、一台堆垛机和两排货架，进货格里备着货，堆垛机正在上架。

use super::{at, fill, id, stand};
use mw_play::VoxelGame;
use mw_showcase::ctx::{put, settle};

/// 进货格里备的货：三样各一些，合起来不超过一台机器的进货格。
const STOCK: [(&str, u32); 3] = [("iron_plate", 128), ("copper_plate", 64), ("coal", 64)];

/// 巷道沿正北放的堆垛机身后往南伸，两侧各一排四层货架。进场站在操作台北边朝南看。
pub(crate) fn highbay(game: &mut VoxelGame) -> Result<(), String> {
    fill(game, -3..=-3, 1..=4, 4..=19, "high_rack_t4")?;
    fill(game, -1..=-1, 1..=4, 4..=19, "high_rack_t4")?;
    let row = [
        (1, "warehouse_desk_t4"),
        (2, "cable_t4"),
        (3, "creative_source"),
        (-2, "stacker_crane_t4"),
    ];
    for (x, name) in row {
        let block = id(game, name)?;
        put(game, at(x, 1, 3), block)?;
    }
    // 操作台和堆垛机之间不必接线：电从操作台这边进。
    settle(game, 5);
    let ind = game.industry().ok_or("工业未装配")?;
    for (item, n) in STOCK {
        let found = ind.items().id(item).ok_or(format!("缺少物品 {item}"))?.0;
        ind.with_machine(at(1, 1, 3), |m| m.input.insert(found, n))
            .ok_or("操作台不是机器")?;
    }
    stand(game, 1, -1)
}
