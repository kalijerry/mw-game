//! 实时可合成筛选（现料直接可做 / 连锁可做）与基于背包指纹的增量缓存。

use std::collections::{HashMap, HashSet};

use crate::inventory::Inventory;
use crate::item::ItemId;
use crate::lookup::availability;
use crate::recipe::{Recipe, RecipeRegistry};

/// 连锁可合成求解最大递归深度。
const MAX_CHAIN_DEPTH: usize = 12;
/// 单次物品连锁可合成求解最大节点访问次数，避免复杂环图拖慢界面。
const MAX_CHAIN_VISITS: usize = 256;

/// 右侧目录的可合成筛选模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CraftableFilter {
    /// 显示全部物品。
    #[default]
    All,
    /// 仅显示现有背包原料一步直接可制作的物品。
    DirectOnly,
    /// 显示直接可做或经多步中间产物连锁可制作的物品。
    ChainOnly,
}

impl CraftableFilter {
    /// 按固定顺序轮换筛选模式。
    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::DirectOnly,
            Self::DirectOnly => Self::ChainOnly,
            Self::ChainOnly => Self::All,
        }
    }
}

type RecipeSig = (usize, usize);

fn recipe_sig(recipes: &RecipeRegistry) -> RecipeSig {
    (std::ptr::from_ref(recipes) as usize, recipes.all().len())
}

fn inventory_fingerprint(inv: &Inventory) -> Vec<(ItemId, u32)> {
    let mut totals: HashMap<ItemId, u32> = HashMap::new();
    for slot in inv.slots().iter().flatten() {
        *totals.entry(slot.item).or_insert(0) += slot.count;
    }
    let mut pairs: Vec<(ItemId, u32)> = totals.into_iter().collect();
    pairs.sort_by_key(|(id, _)| *id);
    pairs
}

/// 背包原料指纹驱动的可合成结果缓存：背包未变时不重复求解。
#[derive(Clone, Debug, Default)]
pub struct CraftabilityCache {
    recipes: Option<RecipeSig>,
    fingerprint: Vec<(ItemId, u32)>,
    direct: HashSet<ItemId>,
    chain: Option<HashSet<ItemId>>,
    recomputes: u64,
    version: u64,
}

impl CraftabilityCache {
    /// 同步缓存；背包与配方表均未变化时直接复用，仅按需补算连锁集合。
    pub fn sync(&mut self, recipes: &RecipeRegistry, inv: &Inventory, need_chain: bool) {
        let sig = recipe_sig(recipes);
        let fp = inventory_fingerprint(inv);
        let same = self.recipes == Some(sig) && self.fingerprint == fp;
        if same {
            if need_chain && self.chain.is_none() {
                self.chain = Some(compute_chain(recipes, &fp, &self.direct));
                self.recomputes += 1;
                self.version += 1;
            }
            return;
        }
        self.recipes = Some(sig);
        self.fingerprint = fp;
        self.direct = compute_direct(recipes, inv);
        self.chain = need_chain.then(|| compute_chain(recipes, &self.fingerprint, &self.direct));
        self.recomputes += 1;
        self.version += 1;
    }

    /// 该物品当前是否可一步直接制作。
    pub fn is_direct(&self, id: ItemId) -> bool {
        self.direct.contains(&id)
    }

    /// 该物品当前是否可一步或连锁制作。
    pub fn is_chain(&self, id: ItemId) -> bool {
        self.direct.contains(&id) || self.chain.as_ref().is_some_and(|set| set.contains(&id))
    }

    /// 按筛选模式判断物品是否应保留。
    pub fn matches(&self, id: ItemId, filter: CraftableFilter) -> bool {
        match filter {
            CraftableFilter::All => true,
            CraftableFilter::DirectOnly => self.is_direct(id),
            CraftableFilter::ChainOnly => self.is_chain(id),
        }
    }

    /// 排序优先级：0 = 直接可做，1 = 连锁可做，2 = 暂不可做。
    pub fn craft_rank(&self, id: ItemId) -> u8 {
        if self.is_direct(id) {
            0
        } else if self.is_chain(id) {
            1
        } else {
            2
        }
    }

    /// 已触发重算的次数（用于验证未变化时复用缓存）。
    pub fn recomputes(&self) -> u64 {
        self.recomputes
    }

    /// 缓存版本号，每次内容刷新递增。
    pub fn version(&self) -> u64 {
        self.version
    }
}

fn compute_direct(recipes: &RecipeRegistry, inv: &Inventory) -> HashSet<ItemId> {
    let mut out = HashSet::new();
    for recipe in recipes.all() {
        let item = recipe.output.item;
        if !out.contains(&item) && availability(recipe, inv).craftable {
            out.insert(item);
        }
    }
    out
}

fn compute_chain(
    recipes: &RecipeRegistry,
    fp: &[(ItemId, u32)],
    direct: &HashSet<ItemId>,
) -> HashSet<ItemId> {
    let mut out = direct.clone();
    let base_stock: HashMap<ItemId, u32> = fp.iter().copied().collect();
    let mut targets: Vec<ItemId> = recipes.all().iter().map(|r| r.output.item).collect();
    targets.sort();
    targets.dedup();
    for item in targets {
        if out.contains(&item) {
            continue;
        }
        if can_chain_craft(recipes, item, &base_stock) {
            out.insert(item);
        }
    }
    out
}

fn can_chain_craft(
    recipes: &RecipeRegistry,
    item: ItemId,
    base_stock: &HashMap<ItemId, u32>,
) -> bool {
    let mut visiting = HashSet::new();
    visiting.insert(item);
    for recipe in recipes.makers(item) {
        let mut stock = base_stock.clone();
        let mut visits = 0usize;
        if satisfy_recipe(
            recipes,
            recipe,
            1,
            &mut stock,
            &mut visiting,
            0,
            &mut visits,
        ) {
            return true;
        }
    }
    false
}

fn satisfy_recipe(
    recipes: &RecipeRegistry,
    recipe: &Recipe,
    batches: u32,
    stock: &mut HashMap<ItemId, u32>,
    visiting: &mut HashSet<ItemId>,
    depth: usize,
    visits: &mut usize,
) -> bool {
    *visits += 1;
    if depth >= MAX_CHAIN_DEPTH || *visits > MAX_CHAIN_VISITS {
        return false;
    }
    for ing in recipe.ingredients() {
        let Some(need) = ing.count.checked_mul(batches) else {
            return false;
        };
        if !consume_or_craft(recipes, ing.item, need, stock, visiting, depth + 1, visits) {
            return false;
        }
    }
    true
}

fn consume_or_craft(
    recipes: &RecipeRegistry,
    item: ItemId,
    need: u32,
    stock: &mut HashMap<ItemId, u32>,
    visiting: &mut HashSet<ItemId>,
    depth: usize,
    visits: &mut usize,
) -> bool {
    let have = stock.get(&item).copied().unwrap_or(0);
    if have >= need {
        stock.insert(item, have - need);
        return true;
    }
    if depth >= MAX_CHAIN_DEPTH || visiting.contains(&item) {
        return false;
    }
    let shortfall = need - have;
    stock.insert(item, 0);
    visiting.insert(item);
    for recipe in recipes.makers(item) {
        let per_batch = recipe.output.count.max(1);
        let batches = shortfall.div_ceil(per_batch);
        let mut trial = stock.clone();
        if satisfy_recipe(
            recipes, recipe, batches, &mut trial, visiting, depth, visits,
        ) {
            let produced = batches.saturating_mul(per_batch);
            let surplus = produced.saturating_sub(shortfall);
            if surplus > 0 {
                *trial.entry(item).or_insert(0) += surplus;
            }
            *stock = trial;
            visiting.remove(&item);
            return true;
        }
    }
    visiting.remove(&item);
    false
}
