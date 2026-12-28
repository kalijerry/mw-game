//! 哪些方块接得了传动轴：画轴臂用，判定跟着工厂的接线登记走。

use crate::Industry;
use mw_world::{BlockId, BlockRegistry};

/// 管线上靠动力泵料的小型动力机。
const SMALL_DRIVER: &str = "base:small_driver";

/// `blocks` 里能接传动的方块：传动件、机器、储能（见 [`mw_machine::Factory::takes_drive`]），
/// 加上宿主自己取电的炉子、能量口、传送带和小型动力机。发电机不在内。
pub fn drive_takers(blocks: &dyn BlockRegistry) -> Result<Vec<BlockId>, String> {
    let industry = Industry::new(blocks)?;
    let factory = &industry.shop.factory;
    let mut out: Vec<BlockId> = (0..blocks.len() as u32)
        .map(BlockId)
        .filter(|&id| factory.takes_drive(id))
        .collect();
    out.extend(industry.conveyor.driven_blocks());
    out.extend(mw_mod_machine::ThermalSite::terminal_blocks(blocks));
    out.extend(blocks.lookup(SMALL_DRIVER));
    Ok(out)
}
