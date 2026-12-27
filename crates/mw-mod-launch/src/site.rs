//! 发射台和它的配套：谁归谁管、缺什么、要多少电，以及货物进出。

use std::collections::BTreeMap;

use mw_launch::{Launches, Model, Phase, Pos};
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 塔架离发射台最远多少格（水平，暂定）。
pub const TOWER_REACH: i32 = 20;
/// 转运坞离发射台最远多少格（水平，暂定）。
pub const DOCK_REACH: i32 = 256;
/// 控制台离发射台最远多少格（水平，暂定）。
pub const DESK_REACH: i32 = 256;
/// 平时每秒用多少电（暂定）。
pub const IDLE_POWER: u64 = 120;
/// 加注和倒计时每秒用多少电（暂定）。
pub const LAUNCH_POWER: u64 = 2_400;
/// 转运车每走一格要多少刻：每秒两格（暂定）。
const TICKS_PER_BLOCK: u64 = 10;

/// 各种方块的名字，不带 `base:`。
#[derive(Clone, Copy, Debug)]
pub struct Blocks<'a> {
    /// 发射台。
    pub pad: &'a str,
    /// 转运坞。
    pub dock: &'a str,
    /// 塔架。
    pub tower: &'a str,
    /// 发射控制台。
    pub desk: &'a str,
}

/// 一块方块在发射场里是什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Part {
    Pad,
    Dock,
    Tower,
    /// 控制台，电够不够。
    Desk(bool),
}

impl Part {
    /// 离发射台最远多少格还算它的配套。
    fn reach(self) -> i32 {
        match self {
            Part::Pad => 0,
            Part::Dock => DOCK_REACH,
            Part::Tower => TOWER_REACH,
            Part::Desk(_) => DESK_REACH,
        }
    }
}

/// 货物进出口：宿主接到管道能碰到的库存上。
pub trait LaunchIo {
    /// 从 `at` 的进货格取 `item` 至多 `n` 件，返回取到的件数。
    fn take(&mut self, at: BlockPos, item: u32, n: u64) -> u64;
    /// 往 `at` 的出货格放货，返回放下的件数。
    fn put(&mut self, at: BlockPos, item: u32, n: u64) -> u64;
}

/// 一座台的配套。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kit {
    pub dock: Option<Pos>,
    pub tower: Option<Pos>,
    pub desk: Option<(Pos, bool)>,
}

/// 一个世界里的全部发射场。
#[derive(Clone, Debug, Default)]
pub struct LaunchSite {
    pub(crate) blocks: BTreeMap<BlockId, (Part, u8)>,
    /// 推进剂罐的货物编号；物品表里没有时为 `None`。
    pub(crate) can: Option<u32>,
    /// 见过的方块和朝向。
    pub(crate) parts: BTreeMap<Pos, (Part, u8)>,
    pub(crate) kits: BTreeMap<Pos, Kit>,
    pub(crate) launches: Launches,
}

pub(crate) fn key(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

pub(crate) fn at(p: Pos) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

/// 水平距离的平方；坐标可以很远，用宽整数算。
fn far(a: Pos, b: Pos) -> i128 {
    let gap = |i: usize| i128::from(a[i]) - i128::from(b[i]);
    gap(0).pow(2) + gap(2).pow(2)
}

impl LaunchSite {
    /// 按方块表认出各种方块，没有的就认不出；`can` 是推进剂罐，`models` 是火箭型号表。
    pub fn new(
        blocks: &dyn BlockRegistry,
        names: Blocks<'_>,
        can: Option<u32>,
        models: Vec<Model>,
    ) -> Self {
        let kinds = [
            (names.pad, Part::Pad),
            (names.dock, Part::Dock),
            (names.tower, Part::Tower),
            (names.desk, Part::Desk(false)),
        ];
        let mut known = BTreeMap::new();
        for (name, part) in kinds {
            let Some(first) = blocks.lookup(&format!("base:{name}")) else {
                continue;
            };
            let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
            known.extend((0..turns).map(|t| (BlockId(first.0 + u32::from(t)), (part, t % 4))));
        }
        Self {
            blocks: known,
            can,
            launches: Launches::new(models),
            ..Self::default()
        }
    }

    /// 全部发射台。
    pub fn pads(&self) -> impl Iterator<Item = BlockPos> + '_ {
        self.launches.pads().map(at)
    }

    /// `pos` 处的方块归哪座发射台：台子自己，或者它的配套；都不是为 `None`。
    pub fn pad_of(&self, pos: BlockPos) -> Option<BlockPos> {
        let (part, _) = self.parts.get(&key(pos))?;
        self.owner(key(pos), *part).map(at)
    }

    /// `pos` 处是不是发射场的方块。
    pub fn is_part(&self, pos: BlockPos) -> bool {
        self.parts.contains_key(&key(pos))
    }

    fn owner(&self, pos: Pos, part: Part) -> Option<Pos> {
        if part == Part::Pad {
            return Some(pos);
        }
        let near = self.launches.pads().map(|p| (far(p, pos), p)).min()?;
        (near.0 <= i128::from(part.reach()).pow(2)).then_some(near.1)
    }

    /// 按现在的方块重新配套，并告诉发射规则。
    pub(crate) fn relink(&mut self) {
        let mut kits: BTreeMap<Pos, Kit> =
            self.launches.pads().map(|p| (p, Kit::default())).collect();
        let nearer = |pad: Pos, old: Option<Pos>, new: Pos| {
            old.is_none_or(|old| (far(new, pad), new) < (far(old, pad), old))
        };
        for (&pos, &(part, _)) in &self.parts {
            let Some(pad) = self.owner(pos, part) else {
                continue;
            };
            let Some(kit) = kits.get_mut(&pad) else {
                continue;
            };
            match part {
                Part::Dock if nearer(pad, kit.dock, pos) => kit.dock = Some(pos),
                Part::Tower if nearer(pad, kit.tower, pos) => kit.tower = Some(pos),
                Part::Desk(on) if nearer(pad, kit.desk.map(|d| d.0), pos) => {
                    kit.desk = Some((pos, on));
                }
                _ => {}
            }
        }
        for (&pad, kit) in &kits {
            let blocks = |dock| u64::try_from(far(dock, pad).isqrt()).unwrap_or(0);
            let road = kit.dock.map(|d| blocks(d) * TICKS_PER_BLOCK);
            let ready = kit.tower.is_some() && kit.desk.is_some_and(|d| d.1);
            self.launches.set_site(pad, road, ready);
        }
        self.kits = kits;
    }

    /// 每座控制台的位置、朝向（向右转了几次）和每秒要多少电；没管到发射台的不用电。
    pub fn demands(&self) -> Vec<(BlockPos, u8, u64)> {
        let desks = self.kits.iter().filter_map(|(pad, kit)| {
            let phase = self.launches.phase(*pad)?;
            let busy = matches!(phase, Phase::Fuel { .. } | Phase::Count { .. });
            let need = if busy { LAUNCH_POWER } else { IDLE_POWER };
            let (desk, _) = kit.desk?;
            let (_, turn) = self.parts.get(&desk)?;
            Some((at(desk), *turn, need))
        });
        desks.collect()
    }

    /// 告诉某座控制台这一段电够不够；不够时加注和倒计时停下，天上的照飞。
    pub fn set_power(&mut self, desk: BlockPos, on: bool) {
        if let Some((Part::Desk(was), _)) = self.parts.get_mut(&key(desk)) {
            if *was != on {
                *was = on;
                self.relink();
            }
        }
    }

    /// 改成等人按才发射，或者改回自动；`pos` 可以是台子或它的任一配套。
    pub fn set_hold(&mut self, pos: BlockPos, hold: bool) -> bool {
        let pad = self.pad_of(pos);
        pad.is_some_and(|p| self.launches.set_hold(key(p), hold))
    }

    /// 放行台上这一枚；还没加满返回 `false`。
    pub fn go(&mut self, pos: BlockPos) -> bool {
        let pad = self.pad_of(pos);
        pad.is_some_and(|p| self.launches.go(key(p)))
    }

    /// 不经火箭直接往轨道站交一批货；条件不足返回假。
    pub fn supply(&mut self, cargo: crate::Cargo) -> bool {
        self.launches.supply(cargo)
    }

    /// 按游戏时间推进：先收火箭和推进剂，再推进发射，最后把回来的东西放到转运坞。
    pub fn advance(&mut self, ms: u64, io: &mut dyn LaunchIo) {
        for (&pad, kit) in &self.kits {
            if let Some(can) = self.can {
                let room = self.launches.tank_room(pad);
                if room > 0 {
                    let got = io.take(at(pad), can, room);
                    self.launches.refill(pad, got);
                }
            }
            let Some(dock) = kit.dock.filter(|_| self.launches.wants_rocket(pad)) else {
                continue;
            };
            let mut kinds = self.launches.models().iter().map(|m| m.rocket);
            if let Some(rocket) = kinds.find(|r| io.take(at(dock), *r, 1) > 0) {
                self.launches.roll_out(pad, rocket);
            }
        }
        self.launches.advance(ms);
        for (&pad, kit) in &self.kits {
            let Some(dock) = kit.dock else {
                continue;
            };
            for (item, n) in self.launches.bay(pad) {
                let put = io.put(at(dock), item, n);
                self.launches.collect(pad, item, put);
            }
        }
    }
}
