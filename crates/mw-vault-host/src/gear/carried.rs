//! 盘和卡操作里携带的物品与摆放，只认登记键，不认运行期编号。

use crate::PatternDraft;
use mw_items::{ItemData, ItemRegistry, ItemStack};

/// 在背包和库网之间搬的一件物品：登记键加附加数据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    /// 物品登记键。
    pub item: String,
    /// 附加数据，按键升序。
    pub data: Vec<(String, Vec<u8>)>,
}

impl Carried {
    /// 没有附加数据的物品。
    pub fn plain(item: &str) -> Self {
        Self {
            item: item.into(),
            data: Vec::new(),
        }
    }

    /// 从运行期物品堆取出内容。
    pub fn of(items: &ItemRegistry, stack: ItemStack) -> Self {
        let data = stack.data.and_then(|d| items.try_item_data(d));
        Self {
            item: items.get(stack.item).key.clone(),
            data: data.map_or_else(Vec::new, |m| {
                m.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
            }),
        }
    }

    /// 还原为一件物品；物品不存在时为 `None`。
    pub fn stack(&self, items: &ItemRegistry) -> Option<ItemStack> {
        let data: ItemData = self.data.iter().cloned().collect();
        let mut out = ItemStack::new(items.id(&self.item)?, 1);
        out.data = items.intern_data(data);
        Some(out)
    }
}

/// 按物品登记键描述的编码摆放。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftNames {
    /// 加工模式。
    pub processing: bool,
    /// 九个输入格。
    pub inputs: [Option<(String, u32)>; 9],
    /// 加工模式的产物。
    pub outputs: [Option<(String, u32)>; 3],
}

impl DraftNames {
    pub(super) fn resolve(&self, items: &ItemRegistry) -> Option<PatternDraft> {
        let cell = |c: &Option<(String, u32)>| match c {
            None => Some(None),
            Some((name, n)) => items.id(name).map(|id| Some((id.0, *n))),
        };
        let mut out = PatternDraft {
            processing: self.processing,
            ..PatternDraft::default()
        };
        for (to, from) in out.inputs.iter_mut().zip(&self.inputs) {
            *to = cell(from)?;
        }
        for (to, from) in out.outputs.iter_mut().zip(&self.outputs) {
            *to = cell(from)?;
        }
        Some(out)
    }
}
