//! 整体搬迁器手里拿着什么：记在物品数据里的只是“停放在哪、是什么方块”。
//! 机器里的库存、进度和储液一直留在工厂里停放，不进物品，所以复制物品复制不出东西。

use mw_items::{ItemRegistry, ItemStack};
use mw_world::{BlockPos, Coord};

/// 搬迁器的物品键（不带 `base:`）。
pub const MOVER_ITEM: &str = "machine_mover";
const LOAD_KEY: &str = "machine.mover";

/// 这件物品是不是整体搬迁器。
pub fn is_mover(item: &str) -> bool {
    item.strip_prefix("base:").unwrap_or(item) == MOVER_ITEM
}

/// 拿在手里的那台机器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Load {
    /// 工厂替它停放内容的位置，世界永远不会载入那里。
    pub hold: BlockPos,
    /// 放下时要摆出的方块名。
    pub block: String,
}

/// 搬迁器里现在装着的机器；空的为 `None`。
pub fn load(reg: &ItemRegistry, stack: ItemStack) -> Option<Load> {
    let text = String::from_utf8(reg.entry(stack, LOAD_KEY)?).ok()?;
    let (at, block) = text.split_once('|')?;
    let mut at = at.split(' ').map(|v| v.parse::<Coord>().ok());
    let hold = BlockPos::new(at.next()??, at.next()??, at.next()??);
    Some(Load {
        hold,
        block: block.to_owned(),
    })
}

/// 装上或卸下机器后的同一把搬迁器。
pub fn with_load(reg: &ItemRegistry, stack: ItemStack, load: Option<&Load>) -> ItemStack {
    let data = load.map(|l| {
        let p = l.hold;
        format!("{} {} {}|{}", p.x, p.y, p.z, l.block).into_bytes()
    });
    reg.with_entry(stack, LOAD_KEY, data)
}
