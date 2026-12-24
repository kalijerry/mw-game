//! 从 `farm` 拆出：`registered`、`farm_pack`、`default_farm_pack` 等。

use super::*;

/// 农耕包在共享注册表里的内容声明，与服务端同一份。
pub(super) fn registered() -> &'static dyn mw_packs::PackContent {
    crate::packs::registered::content(mw_mod_farm::MANIFEST.id)
}

/// 构建一个默认的农耕玩法包实例。
pub fn farm_pack() -> Box<dyn GameplayPack> {
    Box::new(FarmPack::new())
}

impl Default for FarmPack {
    fn default() -> Self {
        Self::new()
    }
}

impl FarmPack {
    /// 创建空的农耕玩法包，加载内置小麦品种表。
    pub fn new() -> Self {
        Self {
            host: FarmHost::new(),
        }
    }
}
