//! 蓝图缺料清单联动：结合当前预览原点已放方块、背包与库网库存计算结构化缺料清单。
//!
//! 复用 `mw_gear::tools_blueprint_later::{material_rows, purchase_list, Transform}`，
//! 并按物品键聚合多朝向变体，避免同一物品在背包与库网中被重复计算。

use crate::game::VoxelGame;
use crate::survival::{Mode, Survival};
use mw_gear::tools_blueprint_later::{material_rows, purchase_list, Blueprint, Transform};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Coord};
use std::collections::BTreeMap;

/// 蓝图材料清单的单行（按方块注册名排序）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintMaterialRow {
    /// 蓝图中的方块注册名。
    pub block: String,
    /// 对应的物品键（供跳查来源或发起库网下单）；无物品映射时为 `None`。
    pub item_key: Option<String>,
    /// 展示名（本地化物品名，无映射时退回方块注册名）。
    pub label: String,
    /// 蓝图总需求数量。
    pub need: u32,
    /// 预览原点处已经放对的方块数量。
    pub placed: u32,
    /// 玩家背包中的数量（创造或未提供生存态时为 0）。
    pub in_backpack: u32,
    /// 调用方传入的库网/仓库库存数量。
    pub in_warehouse: u32,
    /// 单行口径缺口：`need - (placed + in_backpack + in_warehouse)`（饱和减法）。
    pub shortfall: u32,
}

/// 蓝图缺料清单查询结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlueprintShortfall {
    /// 参与比对世界已放方块的预览原点；`None` 表示未比对世界（`placed` 全为 0）。
    pub origin: Option<BlockPos>,
    /// 按方块注册名排序的四列材料行。
    pub rows: Vec<BlueprintMaterialRow>,
    /// 按方块注册名统计的缺口列表（直接来自 `purchase_list`）。
    pub missing: Vec<(String, u32)>,
    /// 按物品键聚合多朝向变体后的实际缺口（直接供配方来源跳转与库网下单使用）。
    pub missing_items: Vec<(String, u32)>,
}

/// 已解析的方块对应物品信息：`(item_key, label, in_backpack)`。
type ItemMeta = (String, String, u32);

pub(super) fn compute_shortfall<W, R>(
    bp: &Blueprint,
    origin: Option<BlockPos>,
    world_name_at: W,
    resolve_item: R,
    warehouse: &BTreeMap<String, u32>,
) -> BlueprintShortfall
where
    W: Fn([Coord; 3]) -> Option<String>,
    R: Fn(&str) -> Option<ItemMeta>,
{
    let offset = origin.map_or([0; 3], |p| [p.x, p.y, p.z]);
    let plan = Transform {
        quarter_turns: 0,
        mirror: false,
        offset,
    }
    .place(bp);
    let mut meta: BTreeMap<String, Option<ItemMeta>> = BTreeMap::new();
    let mut backpack_by_block: BTreeMap<String, u32> = BTreeMap::new();
    let mut warehouse_by_block: BTreeMap<String, u32> = BTreeMap::new();
    for block in &bp.palette {
        if meta.contains_key(block) {
            continue;
        }
        let info = resolve_item(block);
        let (have_bag, have_house) = match &info {
            Some((key, _, bag)) => (*bag, warehouse.get(key).copied().unwrap_or(0)),
            None => (0, warehouse.get(block).copied().unwrap_or(0)),
        };
        backpack_by_block.insert(block.clone(), have_bag);
        warehouse_by_block.insert(block.clone(), have_house);
        meta.insert(block.clone(), info);
    }
    let gear_rows = material_rows(
        &plan,
        |pos| origin.and_then(|_| world_name_at(pos)),
        &backpack_by_block,
        &warehouse_by_block,
    );
    let missing = purchase_list(&gear_rows);
    let mut item_unplaced: BTreeMap<String, (u32, u32)> = BTreeMap::new();
    let mut rows = Vec::with_capacity(gear_rows.len());
    for r in gear_rows {
        let info = meta.get(&r.block).and_then(|o| o.as_ref());
        let have = r
            .placed
            .saturating_add(r.in_backpack)
            .saturating_add(r.in_warehouse);
        let shortfall = r.need.saturating_sub(have);
        let (item_key, label) = match info {
            Some((key, label, bag)) => {
                let unplaced = r.need.saturating_sub(r.placed);
                let e = item_unplaced.entry(key.clone()).or_insert((0, *bag));
                e.0 = e.0.saturating_add(unplaced);
                (Some(key.clone()), label.clone())
            }
            None => (None, r.block.clone()),
        };
        rows.push(BlueprintMaterialRow {
            block: r.block,
            item_key,
            label,
            need: r.need,
            placed: r.placed,
            in_backpack: r.in_backpack,
            in_warehouse: r.in_warehouse,
            shortfall,
        });
    }
    let missing_items = item_unplaced
        .into_iter()
        .filter_map(|(key, (unplaced, bag))| {
            let house = warehouse.get(&key).copied().unwrap_or(0);
            let gap = unplaced.saturating_sub(bag.saturating_add(house));
            (gap > 0).then_some((key, gap))
        })
        .collect();
    BlueprintShortfall {
        origin,
        rows,
        missing,
        missing_items,
    }
}

impl VoxelGame {
    /// 基于当前准星预览原点统计手里蓝图的缺料清单。未持有蓝图返回 `None`。
    ///
    /// `warehouse` 以物品键为索引（无物品映射的方块退回方块注册名）。
    pub fn blueprint_shortfall(
        &self,
        survival: Option<&Survival<'_>>,
        warehouse: &BTreeMap<String, u32>,
    ) -> Option<BlueprintShortfall> {
        self.blueprint_shortfall_at(self.build.place_at, survival, warehouse)
    }

    /// 基于指定原点统计手里蓝图的缺料清单。`origin` 为 `None` 时不比对世界已放方块。
    pub fn blueprint_shortfall_at(
        &self,
        origin: Option<BlockPos>,
        survival: Option<&Survival<'_>>,
        warehouse: &BTreeMap<String, u32>,
    ) -> Option<BlueprintShortfall> {
        let bp = self.build.blueprint.as_ref()?;
        let active_survival = survival.filter(|s| s.mode == Mode::Survival);
        let world = self.dim.streamer.world();
        let registry = &*self.registry;
        let out = compute_shortfall(
            bp,
            origin,
            |[x, y, z]| {
                world
                    .block(BlockPos::new(x, y, z))
                    .and_then(|id| registry.def(id).map(|d| d.name.clone()))
            },
            |block_name| {
                let id = registry.lookup(block_name)?;
                let item = self.bindings.item_of(id)?;
                match active_survival {
                    Some(s) => {
                        let def = s.items.get(item);
                        Some((
                            def.key.clone(),
                            crate::i18n::item_def_name(def),
                            s.inv.inv.count(item),
                        ))
                    }
                    None => {
                        let def = self.dim.simulation.state().base.items.get(item);
                        Some((def.key.clone(), crate::i18n::item_def_name(def), 0))
                    }
                }
            },
            warehouse,
        );
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_bp(palette: Vec<&str>, cells: Vec<u16>, size: [u32; 3]) -> Blueprint {
        let n = cells.len();
        Blueprint {
            version: 1,
            name: "test".into(),
            author: String::new(),
            size,
            palette: palette.into_iter().map(String::from).collect(),
            cells,
            facings: vec![0; n],
            configs: BTreeMap::new(),
        }
    }

    #[test]
    fn deducts_placed_blocks_and_warehouse_stock_without_overflow() {
        let bp = sample_bp(vec!["base:stone", "base:iron"], vec![1, 1, 1, 2], [4, 1, 1]);
        let origin = BlockPos::new(10, 5, 20);
        let world = |pos: [Coord; 3]| match pos {
            [10, 5, 20] | [11, 5, 20] => Some("base:stone".into()),
            _ => None,
        };
        let resolve = |name: &str| match name {
            "base:stone" => Some(("stone".into(), "石头".into(), 1)),
            "base:iron" => Some(("iron".into(), "铁块".into(), 0)),
            _ => None,
        };
        let warehouse = BTreeMap::from([("stone".into(), 0), ("iron".into(), u32::MAX)]);
        let out = compute_shortfall(&bp, Some(origin), world, resolve, &warehouse);
        assert_eq!(out.rows.len(), 2);
        // 铁块：需要 1、背包 0、仓库 u32::MAX（不能溢出），缺口 0。
        assert_eq!((out.rows[0].placed, out.rows[0].shortfall), (0, 0));
        // 石块：需要 3、已放 2、背包 1、仓库 0，缺口 0。
        assert_eq!((out.rows[1].placed, out.rows[1].shortfall), (2, 0));
        assert!(out.missing.is_empty());
        assert!(out.missing_items.is_empty());

        // 未给预览原点时，不扣减世界已放方块：石块还差 3 - 1 = 2。
        let no_origin = compute_shortfall(&bp, None, world, resolve, &warehouse);
        assert_eq!(no_origin.rows[1].placed, 0);
        assert_eq!(no_origin.rows[1].shortfall, 2);
        assert_eq!(no_origin.missing, vec![("base:stone".into(), 2)]);
        assert_eq!(no_origin.missing_items, vec![("stone".into(), 2)]);
    }

    #[test]
    fn aggregates_variants_sharing_the_same_item_key() {
        let bp = sample_bp(
            vec!["base:stairs_n", "base:stairs_e"],
            vec![1, 1, 1, 2, 2],
            [5, 1, 1],
        );
        // 北向 3 + 东向 2 都消耗同一种 item_key="stairs"，背包只有 4。
        let resolve = |_: &str| Some(("stairs".into(), "楼梯".into(), 4));
        let out = compute_shortfall(&bp, None, |_| None, resolve, &BTreeMap::new());
        // 按单行看两行各自都 <= 4，但按物品键聚合后实际缺 1。
        assert_eq!(out.missing_items, vec![("stairs".into(), 1)]);
    }
}
