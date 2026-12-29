//! 演示场景使用的真实规则集封装：方块注册表、物品键表、设备定义与可变配方表。

use crate::error::SceneError;
use crate::scene::RecipeRef;
use mw_content::Content;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_machine::{CableKind, Factory, GeneratorKind, ItemId, MachineKind, Recipe, StorageKind};
use mw_world::{BlockId, BlockRegistry, Registry, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

type Installer = Arc<dyn Fn(&mut Factory) + Send + Sync>;

/// 演示小世界所需的完整规则集，每次重置或倒退都用同一份规则重新搭建工厂。
#[derive(Clone)]
pub struct SceneRules {
    registry: Arc<Registry>,
    item_ids: BTreeMap<String, ItemId>,
    item_keys: BTreeMap<ItemId, String>,
    recipes: BTreeMap<BlockId, Vec<Recipe>>,
    recipe_keys: BTreeMap<String, u32>,
    installer: Installer,
}

impl SceneRules {
    /// 装配默认游戏的基础方块、物品、机器与配方规则（直接复用真实 `mw-content` 数据）。
    pub fn default_game() -> Result<Self, SceneError> {
        let mut registry = Registry::new();
        mw_machine::register_machine_blocks(&mut registry).map_err(SceneError::Sim)?;
        let (items, recipes) =
            mw_content::default_items().map_err(|e| SceneError::Sim(format!("{e:?}")))?;
        Self::from_content(registry, &items, &recipes)
    }

    /// 根据给定的方块表、物品表与配方表装配真实规则集。
    ///
    /// 调用方可在传入前修改 `recipes` 里的耗时、能耗或输入输出数量，演示模拟会同步变化。
    pub fn from_content(
        registry: Registry,
        items: &ItemRegistry,
        recipe_registry: &RecipeRegistry,
    ) -> Result<Self, SceneError> {
        let mut tier1 =
            Content::load(items, recipe_registry, &registry).map_err(|e| SceneError::Sim(e.0))?;
        let mut chem = Content::load_chem(items, recipe_registry, &registry)
            .map_err(|e| SceneError::Sim(e.0))?;
        let mut recipes = tier1.take_recipes();
        for (block, list) in chem.take_recipes() {
            recipes.entry(block).or_default().extend(list);
        }
        let tier1 = Arc::new(tier1);
        let chem = Arc::new(chem);
        let installer: Installer = Arc::new(move |factory| {
            tier1.install(factory);
            chem.install(factory);
        });
        let (item_ids, item_keys) = index_items(items);
        let recipe_keys = index_recipe_keys(recipe_registry);
        Ok(Self {
            registry: Arc::new(registry),
            item_ids,
            item_keys,
            recipes,
            recipe_keys,
            installer,
        })
    }

    /// 用自定义方块与机器参数装配最小规则集，便于测试隔离验证。
    #[allow(clippy::too_many_arguments)]
    pub fn from_parts(
        registry: Registry,
        items: impl IntoIterator<Item = (ItemId, String)>,
        cables: Vec<(BlockId, CableKind)>,
        machines: Vec<(BlockId, MachineKind)>,
        generators: Vec<(BlockId, GeneratorKind)>,
        storages: Vec<(BlockId, StorageKind)>,
        recipes: BTreeMap<BlockId, Vec<Recipe>>,
        recipe_keys: BTreeMap<String, u32>,
    ) -> Self {
        let mut item_ids = BTreeMap::new();
        let mut item_keys = BTreeMap::new();
        for (id, key) in items {
            item_ids.insert(key.clone(), id);
            item_keys.insert(id, key);
        }
        let installer: Installer = Arc::new(move |factory| {
            for &(b, kind) in &cables {
                factory.cables.register(b, kind);
            }
            for (b, kind) in &machines {
                factory.machines.register(*b, kind.clone());
            }
            for (b, kind) in &generators {
                factory.power.register_generator(*b, kind.clone());
            }
            for &(b, kind) in &storages {
                factory.power.register_storage(b, kind);
            }
        });
        Self {
            registry: Arc::new(registry),
            item_ids,
            item_keys,
            recipes,
            recipe_keys,
            installer,
        }
    }

    /// 读取方块注册表。
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// 把设备、电网规则安装到全新的 [`Factory`] 上。
    pub(crate) fn install(&self, factory: &mut Factory) {
        (self.installer)(factory);
    }

    /// 按名称解析方块编号；支持 `air` 与 `base:air`。
    pub(crate) fn block_id(&self, name: &str) -> Result<BlockId, SceneError> {
        if name == "air" || name == "base:air" {
            return Ok(AIR);
        }
        self.registry
            .lookup(name)
            .ok_or_else(|| SceneError::UnknownBlock(name.to_owned()))
    }

    /// 读取方块编号对应的注册名。
    pub(crate) fn block_name(&self, id: BlockId) -> String {
        self.registry
            .def(id)
            .map_or_else(|| format!("block:{}", id.0), |d| d.name.clone())
    }

    /// 按物品键解析物品编号。
    pub(crate) fn item_id(&self, key: &str) -> Result<ItemId, SceneError> {
        self.item_ids
            .get(key)
            .copied()
            .ok_or_else(|| SceneError::UnknownItem(key.to_owned()))
    }

    /// 按物品编号读取物品键。
    pub(crate) fn item_key(&self, id: ItemId) -> String {
        self.item_keys
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("item:{id}"))
    }

    /// 查找某个方块上与 [`RecipeRef`] 匹配的配方副本。
    pub fn resolve_recipe(
        &self,
        block: BlockId,
        recipe_ref: &RecipeRef,
    ) -> Result<Recipe, SceneError> {
        let block_name = self.block_name(block);
        let list = self.recipes.get(&block).map(Vec::as_slice).unwrap_or(&[]);
        let found = match recipe_ref {
            RecipeRef::Id(id) => list.iter().find(|r| r.id == *id),
            RecipeRef::Key(key) => self
                .recipe_keys
                .get(key)
                .and_then(|id| list.iter().find(|r| r.id == *id)),
            RecipeRef::Output(item_key) => {
                let item = self.item_id(item_key)?;
                list.iter()
                    .find(|r| r.outputs.iter().any(|&(out_id, _)| out_id == item))
            }
        };
        found.cloned().ok_or_else(|| SceneError::UnknownRecipe {
            block: block_name,
            recipe: format!("{recipe_ref:?}"),
        })
    }

    /// 返回某方块全部配方可能产出的物品编号，便于采集输出槽预留量。
    pub(crate) fn output_item_ids(&self, block: BlockId) -> Vec<ItemId> {
        let mut out = Vec::new();
        if let Some(list) = self.recipes.get(&block) {
            for r in list {
                for &(id, _) in &r.outputs {
                    out.push(id);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// 获取指定方块上某个配方的可变引用，用于在不改动全局数据的前提下调整配方数值。
    pub fn recipe_mut(
        &mut self,
        block_name: &str,
        recipe_ref: &RecipeRef,
    ) -> Result<&mut Recipe, SceneError> {
        let block = self.block_id(block_name)?;
        let target_id = self.resolve_recipe(block, recipe_ref)?.id;
        self.recipes
            .get_mut(&block)
            .and_then(|list| list.iter_mut().find(|r| r.id == target_id))
            .ok_or_else(|| SceneError::UnknownRecipe {
                block: block_name.to_owned(),
                recipe: format!("{recipe_ref:?}"),
            })
    }
}

fn index_items(items: &ItemRegistry) -> (BTreeMap<String, ItemId>, BTreeMap<ItemId, String>) {
    let mut by_key = BTreeMap::new();
    let mut by_id = BTreeMap::new();
    for raw in 0..items.len() {
        let id = mw_items::ItemId(raw as u32);
        let key = items.get(id).key.clone();
        by_key.insert(key.clone(), id.0);
        by_id.insert(id.0, key);
    }
    (by_key, by_id)
}

fn index_recipe_keys(recipes: &RecipeRegistry) -> BTreeMap<String, u32> {
    recipes
        .all()
        .iter()
        .enumerate()
        .map(|(idx, r)| (r.id.clone(), idx as u32))
        .collect()
}
