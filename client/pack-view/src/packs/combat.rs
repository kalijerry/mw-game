//! 战斗玩法包的准星读模型：注册物品与敌怪种类，准星看着敌怪或工作犬时给出只读信息，精英血条也从这里读。
//! 敌怪的生成、追击与战斗规则在 `mw-mod-combat`，联机局由服务端裁决。

use crate::pack::GameplayPack;
use mw_mod_combat::host::CombatHost;
mod gameplay_pack_combat_pack;

/// 构建一个默认的战斗玩法包实例。
pub fn combat_pack() -> Box<dyn GameplayPack> {
    Box::new(CombatPack::new())
}

/// 可选战斗玩法包的读模型。联机局的战斗状态不在本机推进，宿主保持为空。
#[derive(Default)]
pub struct CombatPack {
    host: Option<CombatHost>,
}

impl CombatPack {
    /// 创建空的战斗玩法包。
    pub fn new() -> Self {
        Self::default()
    }
}
