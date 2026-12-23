//! 成形后整台换造型画的结构：给它的控制器和外壳登记 `_whole` 变体（见 [`mw_world::glow`]）。

use crate::endgame_recipes::BULK_FURNACE_KEYS;
use mw_world::glow::WHOLE_SUFFIX;
use mw_world::{BlockId, BlockRegistry, Registry, StateKind};

/// 登记 `_whole` 变体，返回新登记的编号（控制器只列朝北的）。
///
/// 控制器的带四个朝向，造型照它转；外壳的只有一个。变体不挡光，点哪一格都能用；
/// 贴图照抄本名，材质包里没有对应造型时就照旧逐格画。
pub fn register_whole_twins(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut out = Vec::new();
    for key in BULK_FURNACE_KEYS {
        let (name, turns) = (format!("base:{key}"), !key.ends_with("_casing"));
        let twin = format!("{name}{WHOLE_SUFFIX}");
        let own = reg.lookup(&name).and_then(|id| reg.def(id)).cloned();
        let Some(mut def) = own.filter(|_| reg.lookup(&twin).is_none()) else {
            continue;
        };
        (def.name, def.opaque, def.usable) = (twin, false, true);
        out.push(match turns {
            true => reg.register_stateful(def, StateKind::Facing4)?,
            false => reg.register(def)?,
        });
    }
    Ok(out)
}
