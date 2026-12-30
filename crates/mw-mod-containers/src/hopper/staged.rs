//! 在 [`Containers`] 上跑一个漏斗周期或一批合成，结果写成暂存差量，供服务端记日志后提交。

use super::{step_observed, HopperWorld, TakeOutput, HOPPER_SLOTS};
use crate::crafter::craft_at;
use crate::dock::step_docks;
use crate::{Containers, ContainersStage, Memory, Write};
use mw_items::{ItemId, ItemStack, RecipeRegistry};
use mw_runtime::Coord;
use std::collections::{BTreeMap, BTreeSet};

/// 漏斗在单个周期内完成的一次搬运记录，仅用于画面展示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HopperMove {
    /// 搬运所在的漏斗格。
    pub hopper: [Coord; 3],
    /// 货的来源格。
    pub from: [Coord; 3],
    /// 货的去向格。
    pub to: [Coord; 3],
    /// 被搬运的物品。
    pub item: ItemId,
}

struct Overlay<'a, 'b, N, H> {
    state: &'a Containers,
    name: N,
    halted: H,
    playing_jukeboxes: &'b BTreeSet<[Coord; 3]>,
    changed: BTreeMap<[Coord; 3], Vec<Option<ItemStack>>>,
}

impl<'a, N: Fn([Coord; 3]) -> Option<&'a str>, H: Fn([Coord; 3]) -> bool> HopperWorld
    for Overlay<'a, '_, N, H>
{
    fn block_name(&self, pos: [Coord; 3]) -> Option<&str> {
        (self.name)(pos)
    }

    fn slots(&mut self, pos: [Coord; 3]) -> Option<Vec<Option<ItemStack>>> {
        match self.changed.get(&pos) {
            Some(slots) => Some(slots.clone()),
            None => Some(self.state.get(pos)?.slots().to_vec()),
        }
    }

    fn memory(&self, pos: [Coord; 3]) -> Option<Memory> {
        self.state.get(pos)?.memory().cloned()
    }

    fn set_slots(&mut self, pos: [Coord; 3], slots: Vec<Option<ItemStack>>) {
        self.changed.insert(pos, slots);
    }

    fn allows(&self, hopper: [Coord; 3], target: [Coord; 3]) -> bool {
        // 没有归属记录的漏斗只能碰没上锁的容器。
        let owner = self.state.locks.get(hopper).map_or(0, |a| a.owner());
        self.state.locks.allows(target, owner)
    }

    fn halted(&self, hopper: [Coord; 3]) -> bool {
        (self.halted)(hopper)
    }

    fn fuel_only(&self, item: &str) -> bool {
        self.state.fuel_only().contains(item)
    }

    fn jukebox_can_extract(&self, pos: [Coord; 3]) -> bool {
        !self.playing_jukeboxes.contains(&pos)
    }
}

/// 全部漏斗搬运一个周期、再让 `docks`（发货口，收货口）各送一批的差量。`name` 给出已加载格子的方块名，`halted` 给出被停住的漏斗。
pub fn hopper_stage<'a>(
    state: &'a Containers,
    name: impl Fn([Coord; 3]) -> Option<&'a str>,
    halted: impl Fn([Coord; 3]) -> bool,
    docks: &[([Coord; 3], [Coord; 3])],
) -> ContainersStage {
    hopper_stage_with_output(state, name, halted, docks, None, &mut |_, _| None)
}

/// 和 [`hopper_stage`] 相同，另外从宿主出货盘预留成品；宿主须把扣货与容器差量一同提交。
/// 给了 `recipes` 时，搬运之后料齐就做的合成器各做一份。
pub fn hopper_stage_with_output<'a>(
    state: &'a Containers,
    name: impl Fn([Coord; 3]) -> Option<&'a str>,
    halted: impl Fn([Coord; 3]) -> bool,
    docks: &[([Coord; 3], [Coord; 3])],
    recipes: Option<&RecipeRegistry>,
    take: &mut TakeOutput<'_>,
) -> ContainersStage {
    hopper_stage_observed(state, name, halted, docks, recipes, take).0
}

/// 和 [`hopper_stage_with_output`] 相同，并附带本周期实际完成的漏斗搬运记录（仅用于画面）。
pub fn hopper_stage_observed<'a>(
    state: &'a Containers,
    name: impl Fn([Coord; 3]) -> Option<&'a str>,
    halted: impl Fn([Coord; 3]) -> bool,
    docks: &[([Coord; 3], [Coord; 3])],
    recipes: Option<&RecipeRegistry>,
    take: &mut TakeOutput<'_>,
) -> (ContainersStage, Vec<HopperMove>) {
    let empty = BTreeSet::new();
    hopper_stage_observed_with_jukeboxes(state, name, halted, docks, recipes, &empty, take)
}

/// 同 [`hopper_stage_observed`]，但禁止漏斗从 `playing_jukeboxes` 中正在播放的唱片机抽走唱片。
pub fn hopper_stage_observed_with_jukeboxes<'a>(
    state: &'a Containers,
    name: impl Fn([Coord; 3]) -> Option<&'a str>,
    halted: impl Fn([Coord; 3]) -> bool,
    docks: &[([Coord; 3], [Coord; 3])],
    recipes: Option<&RecipeRegistry>,
    playing_jukeboxes: &BTreeSet<[Coord; 3]>,
    take: &mut TakeOutput<'_>,
) -> (ContainersStage, Vec<HopperMove>) {
    let hoppers: Vec<[Coord; 3]> = state
        .iter()
        .filter(|(_, c)| c.slots().len() == HOPPER_SLOTS)
        .map(|(p, _)| *p)
        .collect();
    let mut world = Overlay {
        state,
        name,
        halted,
        playing_jukeboxes,
        changed: BTreeMap::new(),
    };
    let mut moves = Vec::new();
    let items = state.items().clone();
    step_observed(&mut world, &hoppers, &items, take, &mut |m| moves.push(m));
    step_docks(&mut world, docks, &items);
    if let Some(recipes) = recipes {
        for pos in running_crafters(state) {
            if !(world.halted)(pos) {
                craft_at(&mut world, pos, &items, recipes);
            }
        }
    }
    (world.finish(), moves)
}

/// 记着配方、料齐就做（不等信号）的合成器。
pub fn running_crafters(state: &Containers) -> impl Iterator<Item = [Coord; 3]> + '_ {
    let running = |c: &crate::Chest| c.memory().is_some_and(|m| !m.pulse);
    state
        .iter()
        .filter(move |(_, c)| running(c))
        .map(|(p, _)| *p)
}

/// `cells` 里的合成器各做一份的差量。
pub fn craft_stage<'a>(
    state: &'a Containers,
    name: impl Fn([Coord; 3]) -> Option<&'a str>,
    cells: &[[Coord; 3]],
    recipes: &RecipeRegistry,
) -> ContainersStage {
    let empty = BTreeSet::new();
    let mut world = Overlay {
        state,
        name,
        halted: |_| false,
        playing_jukeboxes: &empty,
        changed: BTreeMap::new(),
    };
    let items = state.items().clone();
    for &pos in cells {
        craft_at(&mut world, pos, &items, recipes);
    }
    world.finish()
}

impl<N, H> Overlay<'_, '_, N, H> {
    fn finish(self) -> ContainersStage {
        let mut stage = ContainersStage::default();
        for (pos, slots) in self.changed {
            let Some(chest) = self.state.get(pos) else {
                continue;
            };
            let image = slots
                .iter()
                .map(|s| s.map(|s| (chest.key_of(&s), s.count)))
                .collect();
            stage.put(pos, Write::Image(image));
        }
        stage
    }
}
