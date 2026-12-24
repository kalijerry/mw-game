//! 农耕玩法包的准星读模型：注册方块与物品，准星看着作物或野生植物时给出只读说明。
//! 成长、土壤与存档规则在 `mw-mod-farm`，联机局由服务端裁决。

use crate::look_extra::LookLine;
use crate::pack::GameplayPack;
use crate::packs::farm_data::FARMLAND_BLOCK;
use crate::packs::farm_ops::{crop_stage_of, format_look};
use crate::packs::farm_plants::look_plant;
use crate::packs::farm_wild::wild_hint;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_farm::host::{FarmHost, CROP_STICK_BLOCK};
use mw_world::{BlockPos, Registry, World};

pub use registered_ops::farm_pack;
use registered_ops::registered;
mod registered_ops;

/// 可选农耕玩法包：以 `mw-mod-farm` 为唯一状态持有者。
pub struct FarmPack {
    host: FarmHost,
}

impl GameplayPack for FarmPack {
    fn id(&self) -> &'static str {
        mw_mod_farm::host::FARM_PACK_ID
    }

    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        Some(crate::pack_manifest::FARM_MANIFEST)
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        registered().register_blocks(registry)
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        registered().append_items(catalog)
    }

    fn look_block(
        &self,
        pos: BlockPos,
        block_id: &str,
        _world: &World,
        _registry: &Registry,
        _items: &ItemRegistry,
    ) -> Vec<LookLine> {
        if let Some(key) = wild_hint(block_id) {
            return vec![LookLine::brief(crate::i18n::tr(key))];
        }
        if block_id == CROP_STICK_BLOCK {
            let hint = crate::i18n::tr("play.farm.stick_hint");
            return vec![LookLine::brief(hint)];
        }
        let cell_pos = if block_id == FARMLAND_BLOCK {
            pos
        } else if crop_stage_of(block_id).is_some() {
            pos.offset([0, -1, 0])
        } else {
            return look_plant(&self.host, pos, block_id);
        };
        self.host
            .cell(cell_pos)
            .map(|c| {
                let traits = self.host.traits_at(cell_pos);
                format_look(&c, self.host.crop_at(cell_pos), block_id, traits)
            })
            .unwrap_or_default()
    }
}
