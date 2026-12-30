//! 库网终端联合料池（`VaultStock + PlayerInv`）与 `+` / `Shift+` 配方填料预览及虚影状态。

use std::collections::{BTreeMap, BTreeSet};

use mw_items::bom::{IngredientPool, StockSource};
use mw_items::fill_plan::{recipe_layout, ContainerSnap, FillMode, SlotDeficit};
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv, Recipe};

use super::{VaultPreview, VaultRow, VaultScreen};
use crate::action::UiAction;
use crate::inventory_screen::fill::{FillPreview, FillState};
use crate::ui::Data;
use crate::ui_audio::UiSound;

/// 供 `craft_plan` 规划器识别库网虚拟仓源使用的占位坐标。
const VAULT_VIRTUAL_POS: [mw_coord::Coord; 3] = [0, 0, 0];

pub(super) fn catalog_from_rows(rows: &[VaultRow]) -> (BTreeMap<u32, u64>, BTreeSet<u32>) {
    let mut stock = BTreeMap::new();
    let mut craftables = BTreeSet::new();
    for r in rows {
        if r.fluid {
            continue;
        }
        if r.count > 0 {
            stock.insert(r.key, r.count);
        }
        if r.craftable {
            craftables.insert(r.key);
        }
    }
    (stock, craftables)
}

impl VaultScreen {
    /// 同步完整未过滤的库网现货与已登记蓝图集合（避免搜索过滤遮挡填料与派单判断）。
    pub fn set_catalog(&mut self, stock: BTreeMap<u32, u64>, craftables: BTreeSet<u32>) {
        self.catalog_stock = stock;
        self.catalog_craftables = craftables;
    }

    /// 构造汇总「库网库存 + 玩家背包 + 行囊 + 副手」的只读 [`IngredientPool`]。
    pub fn ingredient_pool(&self, items: &ItemRegistry, player: &PlayerInv) -> IngredientPool {
        let mut pool = IngredientPool::from_player(items, player);
        for (&id, &count) in &self.catalog_stock {
            if count > 0 && (id as usize) < items.len() {
                pool.add_item(
                    StockSource::VaultStock,
                    items.get(ItemId(id)).key.clone(),
                    count,
                );
            }
        }
        for r in &self.rows {
            if r.fluid && r.count > 0 {
                pool.add_fluid(StockSource::VaultStock, &r.name, r.count);
            }
        }
        pool
    }

    /// 返回当前库网已登记 `CardBook` 蓝图的产物稳定键集合。
    pub fn pattern_output_keys(&self, items: &ItemRegistry) -> BTreeSet<String> {
        self.catalog_craftables
            .iter()
            .filter(|&&id| (id as usize) < items.len())
            .map(|&id| items.get(ItemId(id)).key.clone())
            .collect()
    }

    /// 返回当前库网完整现货快照（按物品稳定键）。
    pub fn vault_stock_keys(&self, items: &ItemRegistry) -> BTreeMap<String, u64> {
        self.catalog_stock
            .iter()
            .filter(|(&id, &cnt)| cnt > 0 && (id as usize) < items.len())
            .map(|(&id, &cnt)| (items.get(ItemId(id)).key.clone(), cnt))
            .collect()
    }

    /// 将库网现货封装为供 `craft_plan` 连锁合成规划使用的只读虚拟仓快照。
    pub(crate) fn vault_container_snap(&self, items: &ItemRegistry) -> ContainerSnap {
        let mut slots = Vec::new();
        for (&id, &count) in &self.catalog_stock {
            if count == 0 || (id as usize) >= items.len() {
                continue;
            }
            let item = ItemId(id);
            let cap = u64::from(items.max_stack(item).max(1));
            // 规划阶段每类最多封顶 4096 件以控快照体积。
            let mut left = count.min(4096);
            while left > 0 {
                let take = left.min(cap) as u32;
                slots.push(Some(ItemStack::new(item, take)));
                left -= u64::from(take);
            }
        }
        ContainerSnap {
            pos: VAULT_VIRTUAL_POS,
            slots,
        }
    }

    pub(crate) fn joint_counts(&self, player: &PlayerInv) -> BTreeMap<ItemId, u64> {
        let mut map = BTreeMap::new();
        for (&id, &cnt) in &self.catalog_stock {
            if cnt > 0 {
                *map.entry(ItemId(id)).or_insert(0) += cnt;
            }
        }
        for inv in [&player.inv, &player.pack, &player.off] {
            for s in inv.slots().iter().flatten().filter(|s| s.data.is_none()) {
                *map.entry(s.item).or_insert(0) += u64::from(s.count);
            }
        }
        map
    }

    /// 悬停配方卡 `+` 时，汇总库网库存 + 背包/行囊/副手计算填料预览与缺料槽位高亮。
    pub fn fill_preview(
        &self,
        data: &Data,
        player: &PlayerInv,
        recipe: &Recipe,
    ) -> Option<FillPreview> {
        let layout = recipe_layout(recipe, 3)?;
        let avail = self.joint_counts(player);
        let reqs = recipe.ingredients();
        if reqs.is_empty() {
            return None;
        }
        let mut batches = u64::MAX;
        let mut need_by_item: BTreeMap<ItemId, u32> = BTreeMap::new();
        for s in &reqs {
            let have = avail.get(&s.item).copied().unwrap_or(0);
            batches = batches.min(have / u64::from(s.count.max(1)));
            need_by_item.insert(s.item, s.count);
        }
        if batches == u64::MAX {
            batches = 0;
        }
        let mut slot_deficits = Vec::new();
        for (grid_slot, item) in &layout {
            let need = need_by_item.get(item).copied().unwrap_or(1);
            let have = avail.get(item).copied().unwrap_or(0);
            if have < u64::from(need) {
                slot_deficits.push(SlotDeficit {
                    grid_slot: *grid_slot,
                    item: *item,
                    have: have.min(u64::from(u32::MAX)) as u32,
                    need,
                });
            }
        }
        if slot_deficits.is_empty() {
            return Some(FillPreview {
                state: FillState::Ready,
                batches: batches.min(u64::from(u32::MAX)) as u32,
                slot_deficits: Vec::new(),
                chain_craftable_slots: Vec::new(),
                machine_selected: None,
            });
        }
        let partial_ok = reqs
            .iter()
            .any(|s| avail.get(&s.item).copied().unwrap_or(0) > 0);
        let chain_craftable_slots = slot_deficits
            .iter()
            .filter(|d| {
                data.recipes.makers(d.item).into_iter().any(|sub| {
                    sub.is_grid()
                        && !sub.ingredients().is_empty()
                        && sub
                            .ingredients()
                            .iter()
                            .all(|n| avail.get(&n.item).copied().unwrap_or(0) >= u64::from(n.count))
                })
            })
            .map(|d| d.grid_slot)
            .collect();
        Some(FillPreview {
            state: if partial_ok {
                FillState::Partial
            } else {
                FillState::Blocked
            },
            batches: 0,
            slot_deficits,
            chain_craftable_slots,
            machine_selected: None,
        })
    }

    /// 点击 `+` 或 `Shift+` 将配方填入库网合成区，并在缺料时记录虚影缺口槽位与提示。
    pub fn fill_recipe(
        &mut self,
        data: &Data,
        player: &PlayerInv,
        recipe: &Recipe,
        mode: FillMode,
    ) -> Vec<UiAction> {
        let Some(layout) = recipe_layout(recipe, 3) else {
            self.push_sound(UiSound::Denied);
            return Vec::new();
        };
        let mut pat = [None; 9];
        for (slot, item) in layout {
            pat[slot] = Some(item.0);
        }
        self.pattern = pat;
        self.ghost = None;
        let preview = self.fill_preview(data, player, recipe);
        self.fill_deficits = preview
            .as_ref()
            .map(|p| p.slot_deficits.clone())
            .unwrap_or_default();
        let batches = preview.as_ref().map_or(0, |p| p.batches);
        self.pending_batches = (mode == FillMode::MaxBatch && batches > 1).then_some(batches);
        self.preview = Some(VaultPreview {
            item: recipe.output.item.0,
            count: recipe.output.count,
            ready: batches >= 1,
        });
        self.push_sound(UiSound::Click);
        vec![UiAction::VaultPattern(self.pattern)]
    }

    /// 当前合成区由 `+` 填料记录的缺料虚影槽位。
    pub fn fill_deficits(&self) -> &[SlotDeficit] {
        &self.fill_deficits
    }
}
