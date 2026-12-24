//! 单机世界装配表：底座持有物品、箱子与掉落物，工厂、库网与自定义玩法包按需挂载。

use crate::base_state::BaseState;
use crate::pack::GameplayPack;

pub(crate) struct PlayState {
    pub base: BaseState,
    /// 动作宿主：外部队列、操作序号与地形域计数。
    pub actions: crate::actions::ActionHost,
    #[cfg(feature = "factory")]
    pub factory: Option<crate::factory_state::FactoryState>,
    /// 存档时提前结算、下一帧要接上的部分。
    pub settled: crate::save_settle::Settled,
    #[cfg(feature = "vault")]
    pub vault: Option<crate::vault::VaultNet>,
    pub packs: Vec<Box<dyn GameplayPack>>,
    /// 成形结构的整体模型登记表；注册表没有整板外观时为空。
    #[cfg(feature = "factory")]
    pub models: Option<crate::plates::Models>,
}

impl PlayState {
    pub fn unload_pack(&mut self, id: &str) -> bool {
        let before = self.packs.len();
        self.packs.retain(|p| p.id() != id);
        self.packs.len() != before
    }
}
