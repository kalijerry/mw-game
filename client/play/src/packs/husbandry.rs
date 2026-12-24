//! 畜牧玩法包的准星读模型：注册方块、物品与牲畜种类，准星看着饲槽、栅栏或牲畜时给出只读说明。
//! 喂养、繁殖与产出规则在 `mw-mod-husbandry`，联机局由服务端裁决。

use crate::look_extra::LookLine;
use crate::pack::{ActorTypeReg, GameplayPack};
use crate::packs::husbandry_data::{actor_regs, HUSBANDRY_PACK_ID};
use crate::packs::husbandry_host::{format_look_actor, format_look_block};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_husbandry::host::HusbandryHost;
use mw_world::{BlockPos, Registry, World};

/// 畜牧包在共享注册表里的内容声明，与服务端同一份。
fn registered() -> &'static dyn mw_packs::PackContent {
    crate::packs::registered::content(mw_mod_husbandry::MANIFEST.id)
}

/// 构建一个默认的畜牧玩法包实例。
pub fn husbandry_pack() -> Box<dyn GameplayPack> {
    Box::new(HusbandryPack::new())
}

/// 可选畜牧玩法包的读模型。联机局的牧场状态不在本机推进，宿主保持为空，时钟停在 0。
pub struct HusbandryPack {
    host: HusbandryHost,
}

impl Default for HusbandryPack {
    fn default() -> Self {
        Self::new()
    }
}

impl HusbandryPack {
    /// 创建空的畜牧玩法包。
    pub fn new() -> Self {
        Self {
            host: HusbandryHost::new(),
        }
    }
}

impl GameplayPack for HusbandryPack {
    fn id(&self) -> &'static str {
        HUSBANDRY_PACK_ID
    }

    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        Some(crate::pack_manifest::HUSBANDRY_MANIFEST)
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        registered().register_blocks(registry)
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        registered().append_items(catalog)
    }

    fn register_actors(&self) -> Vec<ActorTypeReg> {
        actor_regs()
    }

    fn look_block(
        &self,
        pos: BlockPos,
        block_id: &str,
        _world: &World,
        _registry: &Registry,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        format_look_block(self.host.pasture(), pos, block_id)
    }

    fn look_actor(
        &self,
        actor_id: u64,
        kind_name: &str,
        _world: &World,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        format_look_actor(&self.host, actor_id, kind_name, 0)
    }
}
