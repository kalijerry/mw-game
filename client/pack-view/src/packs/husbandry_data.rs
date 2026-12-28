//! 畜牧玩法包的常量与生物登记形式。物品与配方声明来自 `mw-mod-husbandry` 的共享宿主。

use crate::pack::ActorTypeReg;
pub use mw_mod_husbandry::host::{
    ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND, ANIMAL_FOWL_KIND, FODDER_ITEM, HUSBANDRY_PACK_ID,
    PEN_FENCE_BLOCK, TROUGH_BLOCK,
};

/// 缺专门造型时各物种借用的贴图方块，按登记顺序轮着取。
const TILE_BLOCKS: [&str; 3] = ["base:clay", "base:sand", "base:snow"];

pub(crate) fn actor_regs() -> Vec<ActorTypeReg> {
    crate::packs::registered::content(mw_mod_husbandry::MANIFEST.id)
        .actor_kinds()
        .into_iter()
        .zip(TILE_BLOCKS.into_iter().cycle())
        .map(|(k, tile_block)| ActorTypeReg {
            kind: k.kind,
            spec: k.spec,
            tile_block,
        })
        .collect()
}

/// 牲畜或野生动物的本地化名称，无法识别时返回空。
pub fn display_name(kind: &str) -> Option<String> {
    let key = match kind {
        ANIMAL_DAIRY_KIND => "play.husbandry.dairy",
        ANIMAL_FOWL_KIND => "play.husbandry.fowl",
        ANIMAL_FLEECE_KIND => "play.husbandry.fleece",
        _ => mw_mod_husbandry::host::wild_label_key(kind)?,
    };
    Some(crate::i18n::tr(key))
}
