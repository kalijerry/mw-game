//! 轴、电缆和管道朝哪些方块画臂：判定跟着工厂的接线登记走。

use crate::Industry;
use mw_world::{BlockId, BlockRegistry};

/// 管线上靠动力泵料的小型动力机。
const SMALL_DRIVER: &str = "base:small_driver";

/// 没有电口的箱子。
const CHESTS: [&str; 6] = [
    "base:chest",
    "base:chest_copper",
    "base:chest_iron",
    "base:chest_t1",
    "base:chest_t2",
    "base:chest_t3",
];

/// 连接臂的取舍。传动轴默认不接，只接列出的；电缆和管道默认接机器壳，列出的不接。
pub struct ArmRules {
    /// 接得了传动的方块。
    pub drive: Vec<BlockId>,
    /// 明显接不了电的方块。
    pub no_cable: Vec<BlockId>,
    /// 明显接不了物品和流体的方块。
    pub no_pipe: Vec<BlockId>,
}

/// 按工厂登记算出 `blocks` 的连接臂取舍。
pub fn arm_rules(blocks: &dyn BlockRegistry) -> Result<ArmRules, String> {
    let industry = Industry::new_quiet(blocks)?;
    let factory = &industry.shop.factory;
    let mut rules = ArmRules {
        drive: drive_takers(&industry, blocks),
        no_cable: CHESTS.iter().filter_map(|n| blocks.lookup(n)).collect(),
        no_pipe: Vec::new(),
    };
    for id in (0..blocks.len() as u32).map(BlockId) {
        let name = blocks.def(id).map(|d| d.name.as_str());
        let name = name.and_then(|n| n.strip_prefix("base:")).unwrap_or("");
        // 变速箱只传转动，厂房的墙和门只管密封。
        if factory.is_gearbox(id) || crate::plants::is_plain_shell(name.trim_end_matches("_open")) {
            rules.no_cable.push(id);
            rules.no_pipe.push(id);
        } else if factory.is_wheel(id) {
            rules.no_pipe.push(id);
        }
    }
    Ok(rules)
}

/// 能接传动的方块：传动件、机器、储能（见 [`mw_machine::Factory::takes_drive`]），
/// 加上宿主自己取电的炉子、能量口、传送带和小型动力机。发电机不在内。
fn drive_takers(industry: &Industry, blocks: &dyn BlockRegistry) -> Vec<BlockId> {
    let factory = &industry.shop.factory;
    let mut out: Vec<BlockId> = (0..blocks.len() as u32)
        .map(BlockId)
        .filter(|&id| factory.takes_drive(id))
        .collect();
    out.extend(industry.conveyor.driven_blocks());
    out.extend(mw_mod_machine::ThermalSite::terminal_blocks(blocks));
    out.extend(blocks.lookup(SMALL_DRIVER));
    out
}
