//! 服务端熔炉的燃烧补算：不逐刻推进，只在读写某座熔炉时按游戏时间补算到“现在”。
//!
//! 补算与步长无关（见 `mw_mod_containers::step_furnace`），所以在命令执行时补算、
//! 崩溃重放时按记录里的时间补算、存档前统一补算，得到同一个结果。每座熔炉记着自己已算到的时间；
//! 装载时一律从装载那一刻起算（存档前已统一补算过）。补算不改容器修订：命令按内容核对，
//! 读取方拿到的是补算后的内容。

pub(in crate::authority) mod furnace_kind;
mod kinds;
mod xp_lit;
pub(super) use kinds::KINDS_STATE;
pub(super) use xp_lit::XP_STATE;

use self::furnace_kind::FurnaceKind;
use super::chests::ChestHost;
use super::chests_view::ChestSnap;
use mw_coord::Coord;
use mw_fleet::pocketed;
use mw_items::{ItemRegistry, Kind as RecipeKind, Recipe, RecipeRegistry};
use mw_mod_containers::{ContainersStage, Write};
use mw_space_store::SpaceKey;
use mw_world::BlockPos;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// 熔炉的存档域名，与客户端存档一致（`furnaces` v2）。
pub(super) const FURNACES_STATE: &str = "furnaces";

/// 一条漏斗搬运记录的键：（漏斗格，来源格，去向格）。
pub(super) type HopperMoveKey = ([Coord; 3], [Coord; 3], [Coord; 3]);

/// 熔炉补算的状态。没有配方表（测试里的空宿主）就不补算。
#[derive(Default)]
pub(super) struct FurnaceSim {
    recipes: Option<Arc<RecipeRegistry>>,
    blast_recipes: Option<Arc<RecipeRegistry>>,
    smoker_recipes: Option<Arc<RecipeRegistry>>,
    /// 各炉已算到的游戏时间；没登记的炉子按 `epoch` 起算。
    clock: BTreeMap<[Coord; 3], u64>,
    /// 各炉的方块炉型；未登记的默认按 [`FurnaceKind::Standard`] 处理。
    /// 放置路径只拿得到只读宿主，所以用锁。
    kinds: Mutex<BTreeMap<[Coord; 3], FurnaceKind>>,
    /// 各炉待结算的熔炼历练值（取出成品或拆毁时发放）。
    xp: BTreeMap<[Coord; 3], u64>,
    epoch: u64,
    /// 漏斗已经跑到的周期号；装载后第一刻只记下，不补跑停服期间。
    pub(super) hopper_slot: Option<u64>,
    /// 最近一个周期漏斗搬运记录（颜色，游戏毫秒），仅用于画面，不存档。
    pub(super) hopper_moves: BTreeMap<HopperMoveKey, (u32, u64)>,
    /// 补算改过熔炉内容，下次存档要写。
    pub(super) dirty: bool,
}

impl FurnaceSim {
    /// 装上的配方表。
    pub(super) fn recipes(&self) -> Option<&RecipeRegistry> {
        self.recipes.as_deref()
    }

    fn recipes_for(&self, kind: FurnaceKind) -> Option<&Arc<RecipeRegistry>> {
        match kind {
            FurnaceKind::Standard => self.recipes.as_ref(),
            FurnaceKind::Blast => self.blast_recipes.as_ref(),
            FurnaceKind::Smoker => self.smoker_recipes.as_ref(),
        }
    }
}

fn filtered_recipes(
    items: &ItemRegistry,
    base: &RecipeRegistry,
    kind: FurnaceKind,
) -> Arc<RecipeRegistry> {
    let mut reg = RecipeRegistry::default();
    for r in base.at_station("furnace") {
        let RecipeKind::Process {
            inputs,
            time_ms,
            energy,
        } = &r.kind
        else {
            continue;
        };
        if inputs.is_empty()
            || !inputs
                .iter()
                .all(|s| kind.accepts_input(&items.get(s.item).key))
        {
            continue;
        }
        let time_ms = u32::try_from(kind.cook_duration_ms(u64::from(*time_ms))).unwrap_or(u32::MAX);
        let kind = RecipeKind::Process {
            inputs: inputs.clone(),
            time_ms,
            energy: *energy,
        };
        let _ = reg.add(Recipe {
            id: r.id.clone(),
            station: r.station.clone(),
            kind,
            output: r.output,
        });
    }
    Arc::new(reg)
}

impl ChestHost {
    /// 装上配方表，并把已有熔炉的起算时间定在 `now_ms`。
    pub(super) fn with_sim(mut self, recipes: Arc<RecipeRegistry>, now_ms: u64) -> Self {
        self.containers
            .set_pairs(mw_mod_containers::pairs(&recipes));
        let items = self.containers.items().clone();
        self.containers
            .set_fuel_only(mw_mod_containers::fuel_only_items(&items, &recipes));
        let items = &items;
        self.sim.blast_recipes = Some(filtered_recipes(items, &recipes, FurnaceKind::Blast));
        self.sim.smoker_recipes = Some(filtered_recipes(items, &recipes, FurnaceKind::Smoker));
        self.sim.recipes = Some(recipes);
        self.sim.epoch = now_ms;
        self
    }

    fn behind(&self, pos: [Coord; 3], now_ms: u64) -> u64 {
        let from = self.sim.clock.get(&pos).copied().unwrap_or(self.sim.epoch);
        now_ms.saturating_sub(from)
    }

    /// 把 `pos` 处的熔炉补算到 `now_ms`。
    pub(super) fn catch_up(&mut self, pos: [Coord; 3], now_ms: u64) {
        let kind = self.furnace_kind(pos);
        let Some(recipes) = self.sim.recipes_for(kind).cloned() else {
            return;
        };
        if !self.containers.get(pos).is_some_and(|c| c.is_furnace()) {
            return;
        }
        self.containers.set_furnace_kind(pos, kind);
        let dt = self.behind(pos, now_ms);
        let (changed, made) =
            self.containers
                .advance_furnace_at_rate(pos, &recipes, dt, kind.fuel_rate());
        if changed {
            self.sim.dirty = true;
        }
        self.sim
            .record_produced(pos, self.containers.items(), &made);
        let at = self.sim.clock.entry(pos).or_insert(self.sim.epoch);
        *at = (*at).max(now_ms);
    }

    /// 提交前：差量碰到的熔炉先补算到 `now_ms`，燃烧状态才与命令核对时看到的一致。
    pub(super) fn catch_up_written(&mut self, stage: &ContainersStage, now_ms: u64) {
        let moved = stage.moves().iter().map(|(from, _)| from);
        for pos in stage.writes().map(|(p, _)| p).chain(moved) {
            self.catch_up(*pos, now_ms);
        }
    }

    /// 存档前：全部熔炉补算到 `now_ms`。
    pub(super) fn catch_up_all(&mut self, now_ms: u64) {
        let it = self.containers.iter().filter(|(_, c)| c.is_furnace());
        let all: Vec<_> = it.map(|(p, _)| *p).collect();
        for pos in all {
            self.catch_up(pos, now_ms);
        }
    }

    /// 空间拆掉前：里面的熔炉补算到 `now_ms`，还给人的是烧到这一刻的东西。
    pub(super) fn catch_up_in(&mut self, space: SpaceKey, now_ms: u64) {
        let inside = |&[x, y, z]: &[Coord; 3]| {
            pocketed(BlockPos::new(x, y, z)).is_some_and(|(key, _)| key == space)
        };
        let all: Vec<_> = self
            .containers
            .iter()
            .map(|(p, _)| *p)
            .filter(inside)
            .collect();
        for pos in all {
            self.catch_up(pos, now_ms);
        }
    }

    /// 提交后：新建的熔炉从 `now_ms` 起算，移除的忘掉。
    pub(super) fn after_commit(&mut self, written: &[([Coord; 3], Write)], now_ms: u64) {
        for (pos, write) in written {
            match write {
                Write::Furnace(_) => {
                    let kind = self.furnace_kind(*pos);
                    self.containers.set_furnace_kind(*pos, kind);
                    self.sim.clock.insert(*pos, now_ms);
                }
                Write::Remove => {
                    self.sim.clock.remove(pos);
                    self.sim.kinds_mut().remove(pos);
                    self.sim.xp_map_mut().remove(pos);
                }
                Write::Image(_)
                | Write::Drawer(..)
                | Write::Disposal(_)
                | Write::Program(..)
                | Write::Reprogram(..) => {}
            }
        }
    }

    /// 搬了家的熔炉接着原来的时间算。
    pub(super) fn after_moves(&mut self, moves: &[mw_mod_containers::Move]) {
        fn shift<V>(m: &mut BTreeMap<[Coord; 3], V>, moves: &[mw_mod_containers::Move]) {
            let v: Vec<_> = moves
                .iter()
                .filter_map(|(a, b)| Some((*b, m.remove(a)?)))
                .collect();
            m.extend(v);
        }
        shift(&mut self.sim.clock, moves);
        shift(self.sim.kinds_mut(), moves);
        shift(self.sim.xp_map_mut(), moves);
    }

    /// `real` 处容器的副本，当成在 `shown`；熔炉已补算到 `now_ms`。
    pub(super) fn snap_as(&self, real: [Coord; 3], shown: [Coord; 3], now_ms: u64) -> ChestSnap {
        let mut snap = ChestSnap::copy_as(&self.containers, &[(real, shown)]);
        let kind = self.furnace_kind(real);
        snap.set_kind(shown, kind);
        if let Some(recipes) = self.sim.recipes_for(kind) {
            snap.advance_at_rate(shown, recipes, self.behind(real, now_ms), kind.fuel_rate());
        }
        snap
    }

    /// 只含 `cells` 处容器的副本，其中的熔炉已补算到 `now_ms`。
    pub(super) fn snap_at(&self, cells: &[[Coord; 3]], now_ms: u64) -> ChestSnap {
        let mut snap = self.snap(cells);
        for &pos in cells {
            let kind = self.furnace_kind(pos);
            snap.set_kind(pos, kind);
            if let Some(recipes) = self.sim.recipes_for(kind) {
                snap.advance_at_rate(pos, recipes, self.behind(pos, now_ms), kind.fuel_rate());
            }
        }
        snap
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::ItemStack;
    use mw_mod_containers::{Burn, Chest, ContainersRead, FURNACE_OUTPUT_SLOT};

    #[test]
    fn furnace_kind_routes_recipes_and_scales_speed_on_host() {
        let (items, recipes) = mw_sandbox::builtin().unwrap();
        let (items, recipes) = (Arc::new(items), Arc::new(recipes));
        let p: [Coord; 3] = [0, 1, 0];
        let (f, b) = (Some("base:furnace"), Some("base:blast_furnace"));
        let s = Some("base:smoker");
        let cases = [
            (f, "iron_ore", "iron_ingot", 2_000, 4_000, 0, 1),
            (None, "raw_fish", "cooked_fish", 1_500, 3_000, 0, 1),
            (b, "iron_ore", "iron_ingot", 2_000, 4_000, 1, 1),
            (b, "raw_fish", "cooked_fish", 1_500, 3_000, 0, 0),
            (s, "raw_fish", "cooked_fish", 1_500, 3_000, 1, 1),
            (s, "iron_ore", "iron_ingot", 2_000, 4_000, 0, 0),
        ];
        for (block, input, output, t_half, t_full, at_half, at_full) in cases {
            let mut h = ChestHost::new(items.clone()).with_sim(recipes.clone(), 0);
            let inp = Some(ItemStack::new(items.id(input).unwrap(), 1));
            let fuel = Some(ItemStack::new(items.id("coal").unwrap(), 1));
            let slots = vec![inp, None, fuel, None];
            h.containers
                .insert(p, Chest::furnace(slots, Burn::default(), items.clone()));
            if let Some(name) = block {
                assert!(h.register_furnace_block(p, name).is_some());
            }
            let out = items.id(output).unwrap();
            let cnt = |c: Option<&Chest>| {
                c.and_then(|x| x.slots()[FURNACE_OUTPUT_SLOT as usize])
                    .filter(|s| s.item == out)
                    .map_or(0, |s| s.count)
            };
            let s1 = h.snap_at(&[p], t_half);
            let s2 = h.snap_as(p, [9, 9, 9], t_half);
            assert_eq!(cnt(s1.chest(p)), at_half, "{block:?} {input}");
            assert_eq!(cnt(s2.chest([9, 9, 9])), at_half);
            h.catch_up(p, t_half);
            assert_eq!(cnt(h.containers.get(p)), at_half);
            h.catch_up(p, t_full);
            assert_eq!(cnt(h.containers.get(p)), at_full);
        }
    }
}
