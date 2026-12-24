//! 农耕准星文字：野生植物的一句说明。判定在 `mw-mod-farm`。

use mw_mod_farm::host::{BERRY_BUSH, BERRY_BUSH_PICKED, FIBER_GRASS, FIBER_GRASS_CUT, RESIN_LOG};

/// 准星指着野生植物时的一句说明。
pub(crate) fn wild_hint(block: &str) -> Option<&'static str> {
    match block {
        BERRY_BUSH => Some("play.farm.bush_ripe"),
        BERRY_BUSH_PICKED => Some("play.farm.bush_picked"),
        FIBER_GRASS => Some("play.farm.fiber_ripe"),
        FIBER_GRASS_CUT => Some("play.farm.fiber_cut"),
        RESIN_LOG => Some("play.farm.resin"),
        _ => None,
    }
}
