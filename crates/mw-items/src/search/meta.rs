//! 物品只读派生检索元数据（命名空间、标签、工位与提示文本），不修改 `ItemDef` 结构。

use crate::armor::ArmorSlot;
use crate::item::{ItemDef, ItemId};
use crate::recipe::RecipeRegistry;
use crate::stations::FluidRecipe;
use crate::tool::ToolKind;

/// 默认内容包命名空间。
pub const DEFAULT_PACK: &str = "base";

/// 单个物品参与检索时的只读派生元数据。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemSearchMeta {
    /// 已解析的本地化展示名。
    pub display_name: String,
    /// 所属内容包或命名空间（缺省为 `base`）。
    pub pack: String,
    /// 类别与扩展标签集合。
    pub tags: Vec<String>,
    /// 物品描述与属性提示文本。
    pub tooltip: String,
    /// 能产出该物品的加工工位标识及本地化名。
    pub stations: Vec<String>,
}

impl ItemSearchMeta {
    /// 由物品定义派生基础检索元数据（不改动 `ItemDef` 存储结构）。
    pub fn from_def(def: &ItemDef) -> Self {
        Self {
            display_name: def.name.clone(),
            pack: pack_of(&def.key).to_owned(),
            tags: derived_tags(def),
            tooltip: String::new(),
            stations: Vec::new(),
        }
    }

    /// 结合配方表、流体配方、本地化显示名与提示文本组装完整元数据。
    pub fn from_context(
        def: &ItemDef,
        id: ItemId,
        recipes: &RecipeRegistry,
        fluids: &[FluidRecipe],
        display_name: String,
        tooltip: String,
    ) -> Self {
        let mut meta = Self::from_def(def);
        if !display_name.is_empty() {
            meta.display_name = display_name;
        }
        meta.tooltip = tooltip;
        for r in recipes.makers(id) {
            push_unique(&mut meta.stations, &r.station);
        }
        for f in fluids {
            if f.items_out.iter().any(|(k, _)| k == &def.key) {
                push_unique(&mut meta.stations, &f.station);
            }
        }
        meta
    }
}

/// 从物品键推导内容包命名空间；无冒号前缀时回退 [`DEFAULT_PACK`]。
pub fn pack_of(key: &str) -> &str {
    key.split_once(':').map_or(DEFAULT_PACK, |(pack, _)| pack)
}

fn push_unique(list: &mut Vec<String>, value: &str) {
    if !value.is_empty() && !list.iter().any(|v| v == value) {
        list.push(value.to_owned());
    }
}

fn derived_tags(def: &ItemDef) -> Vec<String> {
    let mut tags = vec![def.category.id().to_owned()];
    if let Some(tool) = def.tool {
        push_unique(&mut tags, "tool");
        let kind = match tool.kind {
            ToolKind::Pickaxe => "pickaxe",
            ToolKind::Axe => "axe",
            ToolKind::Shovel => "shovel",
            ToolKind::Shears => "shears",
            ToolKind::Mattock => "mattock",
            ToolKind::Multi => "multi",
        };
        push_unique(&mut tags, kind);
    }
    if let Some(armor) = def.armor {
        push_unique(&mut tags, "armor");
        let slot = match armor.slot {
            ArmorSlot::Head => "head",
            ArmorSlot::Chest => "chest",
            ArmorSlot::Legs => "legs",
            ArmorSlot::Boots => "boots",
        };
        push_unique(&mut tags, slot);
    }
    if let Some(food) = &def.food {
        push_unique(&mut tags, "food");
        for g in &food.groups {
            push_unique(&mut tags, g);
        }
    }
    if def.expand.is_some() {
        push_unique(&mut tags, "expand");
        push_unique(&mut tags, "backpack");
    }
    if def.durability.is_some() {
        push_unique(&mut tags, "durable");
    }
    tags
}
