//! 机器选定配方后的进料过滤：只放行当前配方用得到的物品。
//!
//! 每种机器方块共用一份 `recipe_id -> 已排序去重的原料物品列表` 查找表（不入档，由宿主
//! 安装）。`choice` 为 `None` 或表中没有该配方号（旧存档里已移除的配方）时不限进料；
//! 若配方在表中且原料列表为空（纯流体配方），则拒绝所有固体物品。

use crate::entities::BlockEntities;
use crate::machine::Machine;
use crate::recipe::ItemId;
use mw_world::BlockId;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 配方号到已排序去重原料物品编号的只读映射。
pub type RecipeInputs = BTreeMap<u32, Arc<[ItemId]>>;

impl BlockEntities {
    /// 给机器方块登记各配方的进料清单；新放下和读回的机器都按它过滤进料口。
    pub fn set_recipe_inputs(&mut self, block: BlockId, inputs: RecipeInputs) {
        self.recipe_inputs.insert(block, Arc::new(inputs));
    }
}

impl Machine {
    /// 方块机器查配方用的本局方块编号。由放置或加载事件绑定，独立机器没有此编号。
    /// 该编号不跨存档，恢复库存和在制批次时仍沿用新世界注册表中的编号。
    pub fn recipe_block(&self) -> Option<BlockId> {
        self.recipe_block
    }

    /// 挂接这类机器方块的配方进料清单，并按当前 `choice` 刷新缓存。
    pub fn with_recipe_inputs(mut self, map: Arc<RecipeInputs>) -> Self {
        self.recipe_inputs = map;
        self.refresh_allowed_inputs();
        self
    }

    /// 按当前 `choice` 重算进料口放行的物品集合。
    pub(crate) fn refresh_allowed_inputs(&mut self) {
        self.allowed_inputs = self
            .choice
            .and_then(|id| self.recipe_inputs.get(&id).cloned());
    }

    /// 进料口此刻是否接收 `item`。未选配方或配方号不在表内时返回 `true`。
    pub fn accepts_input(&self, item: ItemId) -> bool {
        allows_item(self.allowed_inputs.as_deref(), item)
    }
}

/// 供 `Machine` 与物流端口镜像共用的放行判定。
pub(crate) fn allows_item(allowed: Option<&[ItemId]>, item: ItemId) -> bool {
    allowed.is_none_or(|list| list.binary_search(&item).is_ok())
}
