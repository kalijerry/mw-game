//! 经济玩法包的准星读模型：只登记包标识与清单。奖励袋的开出与账本在 `mw_mod_economy::host`，联机局由服务端裁决。

use crate::pack::GameplayPack;

/// 单机玩法包标识，与清单标识相同。
pub const ECONOMY_PACK_ID: &str = mw_mod_economy::MANIFEST.id;

/// 构建一个默认的经济玩法包实例。
pub fn economy_pack() -> Box<dyn GameplayPack> {
    Box::new(EconomyPack)
}

/// 可选经济玩法包的读模型，没有本机状态。
pub struct EconomyPack;

impl GameplayPack for EconomyPack {
    fn id(&self) -> &'static str {
        ECONOMY_PACK_ID
    }

    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        Some(mw_mod_economy::MANIFEST)
    }
}
