//! 一个方块名对身体、准星和放置意味着什么，按与客户端同一套登记认。

use super::{is_selectable, packs, reference};
use anyhow::Result;
use mw_world::{BlockRegistry, AIR};

/// 服务端认定的方块属性。
pub(super) struct Physical {
    pub solid: bool,
    pub selectable: bool,
    pub replaceable: bool,
    pub liquid: bool,
}

/// 第 `index` 号、名为 `name` 的方块。完整登记里没有的看参考表，都没有按整格实心。
pub(super) fn physical(index: usize, name: &str) -> Result<Physical> {
    let full = packs()?;
    let (table, known) = match full.lookup(name) {
        Some(id) => (full, Some(id)),
        None => (reference()?, reference()?.lookup(name)),
    };
    let air = index == AIR.0 as usize;
    let small = mw_mod_blocks::is_small(name);
    let def = known.and_then(|id| table.def(id));
    Ok(Physical {
        solid: !air && !small && known.is_none_or(|id| table.is_solid(id)),
        selectable: is_selectable(table, index, known),
        replaceable: !air && def.is_some_and(|d| !d.solid && !d.liquid && d.break_ms == 0),
        liquid: def.is_some_and(|d| d.liquid),
    })
}

#[cfg(test)]
mod tests;
