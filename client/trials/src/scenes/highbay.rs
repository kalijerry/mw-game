//! 立体仓库：通电的操作台、一台堆垛机和两排货架，进货格里备着货，堆垛机正在上架。

use crate::hosted::{at, fill, settle};
use anyhow::Result;
use mw_network::authority::Scene;

/// 进货格里备的货：三样各一些，合起来不超过一台机器的进货格。
const STOCK: [(&str, u32); 3] = [("iron_plate", 128), ("copper_plate", 64), ("coal", 64)];

/// 巷道沿正北放的堆垛机身后往南伸，两侧各一排四层货架。进场站在操作台北边朝南看。
pub(crate) fn highbay(scene: &mut Scene<'_>) -> Result<()> {
    fill(scene, -3..=-3, 1..=4, 4..=19, "high_rack_t4")?;
    fill(scene, -1..=-1, 1..=4, 4..=19, "high_rack_t4")?;
    let row = [
        (1, "warehouse_desk_t4"),
        (2, "cable_t4"),
        (3, "creative_source"),
        (-2, "stacker_crane_t4"),
    ];
    for (x, name) in row {
        scene.put(at(x, 1, 3), name)?;
    }
    // 操作台和堆垛机之间不必接线：电从操作台这边进。
    settle(scene, 5)?;
    for (item, n) in STOCK {
        scene.feed(at(1, 1, 3), item, n)?;
    }
    Ok(())
}
