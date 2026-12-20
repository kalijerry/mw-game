//! 工厂线五个包的内容声明：机器、物流、结构、电力、流体场。
//!
//! 内容数据与登记函数都在共享库（`mw-machine`、`mw-content`、`mw-mod-structure`）里，
//! 这里只按历史登记顺序转接，不含规则。编号顺序见 `docs/design/foundation/pack-wiring.md`。

use crate::registry::{BlockStage, PackContent};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_world::Registry;

/// 机器包：机器方块与物品，以及全部旧方块之后的分片物品与电力机器壳。
pub(crate) struct Machine;
/// 物流包：接在机器壳之后的物流方块。
pub(crate) struct Logistics;
/// 结构包：窑炉结构方块，在底座门、床之后登记。
pub(crate) struct Structure;
/// 电力包：内容随机器分片，本身没有独立登记项。
pub(crate) struct Power;
/// 流体场包：内容随机器分片，本身没有独立登记项。
pub(crate) struct FluidField;

impl PackContent for Machine {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Foundation => mw_machine::register_machine_blocks(registry).map(drop),
            BlockStage::Tail => mw_content::shard_blocks::register_shell_blocks(registry).map(drop),
            _ => Ok(()),
        }
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        mw_content::append_region_items(catalog)?;
        mw_machine::append_items(catalog)
    }

    fn append_late_items(
        &self,
        catalog: &mut Catalog,
        known: &ItemRegistry,
    ) -> Result<(), DataError> {
        mw_content::shard_items::append_shard_items(
            catalog,
            known,
            mw_content::shard_items::INDUSTRY_GROUPS,
        )
        .map(drop)
    }
}

impl PackContent for Logistics {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        match stage {
            BlockStage::Tail => {
                mw_content::logistics_blocks::register_logistics_blocks(registry).map(drop)
            }
            _ => Ok(()),
        }
    }
}

impl PackContent for Structure {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        if stage == BlockStage::Structures {
            for name in mw_mod_structure::KILN_BLOCKS {
                registry.register(mw_world::BlockDef::solid(name, 0))?;
            }
        }
        Ok(())
    }
}

impl PackContent for Power {}
impl PackContent for FluidField {}
