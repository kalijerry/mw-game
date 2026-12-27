//! 引力压机站点：跟踪压机、四周锚桩和场缓冲器，登记电网端子，按游戏时间把压实炉灰压成三级简并料。
//!
//! 规则在 `mw_endgame::gravity`。压机方块 `base:gravity_press` 同时是一台没有配方的单格机器，
//! 料、约束环从它的进料口取，产物进它的出料口。锚桩放在同一层离压机 2 格的八个位置，
//! 成对才算；场缓冲器放在压机正下方。失稳只退料停机，不毁方块。

use crate::gravity_charges::GravityIds;
use crate::gravity_row::{GravityWait, Presses, Row};
use mw_endgame::gravity::{interferes, Grade, Press, ANCHOR_PAIRS};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::ChargeMode;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// 引力压机方块。
pub const GRAVITY_PRESS: &str = "base:gravity_press";
/// 两档锚桩方块，力分别是 1 和 2。
pub const GRAVITY_ANCHORS: [&str; 2] = ["base:gravity_anchor", "base:gravity_anchor_t2"];
/// 场缓冲器方块，放在压机正下方。
pub const FIELD_BUFFER: &str = "base:field_buffer";
/// 本模块在电网端子里的名字。
const OWNER: &str = "gravity_press";
/// 端子额定最高档位，接 5 至 7 档电网。
const ANCHOR_TIER: u8 = 7;

/// 一台压机的读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GravityReading {
    /// 所选等级、进度、约束环、应变与失稳次数。
    pub press: Press,
    /// 现在的约束强度。
    pub strength: u8,
    /// 拉扯它的压机数。
    pub neighbours: u32,
    /// 脚下有没有场缓冲器。
    pub buffered: bool,
    /// 没开压的原因；在压、泄压和停机时没有。
    pub wait: Option<GravityWait>,
    /// 当前拿没拿足电。
    pub powered: bool,
}

/// 全部引力压机，单机与独立服务端共用。
pub struct GravitySite {
    press: Option<BlockId>,
    anchors: [Option<BlockId>; 2],
    buffer: Option<BlockId>,
    tracked: BTreeSet<BlockPos>,
    pub(crate) presses: Presses,
    /// 读档后或拆掉后等方块来认领的状态。
    pub(crate) pending: BTreeMap<BlockPos, (Press, BTreeMap<u32, u32>)>,
}

impl GravitySite {
    /// 把压机客户端装进同一座工厂。方块表里没有压机时站点不起作用。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry, ids: GravityIds) -> Self {
        let presses = Presses {
            rows: Arc::new(RwLock::new(BTreeMap::new())),
            ids: Arc::new(ids),
        };
        factory.plant.add_client(Box::new(presses.clone()));
        Self {
            press: blocks.lookup(GRAVITY_PRESS),
            anchors: GRAVITY_ANCHORS.map(|name| blocks.lookup(name)),
            buffer: blocks.lookup(FIELD_BUFFER),
            tracked: BTreeSet::new(),
            presses,
            pending: BTreeMap::new(),
        }
    }

    fn part(&self, block: BlockId) -> bool {
        let known = [self.press, self.anchors[0], self.anchors[1], self.buffer];
        known.contains(&Some(block))
    }

    /// 喂世界事件：压机放下就入网，锚桩、缓冲器和旁边压机一变就重算场。
    pub fn apply(&mut self, factory: &mut Factory, world: &dyn BlockAccess, events: &[WorldEvent]) {
        let Some(press) = self.press else { return };
        let mut changed = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    changed |= old != new && (self.part(old) || self.part(new));
                    if old == press && new != press {
                        self.tracked.remove(&pos);
                    }
                    if new == press {
                        self.tracked.insert(pos);
                    }
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| self.part(b)) =>
                {
                    changed = true;
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if world.block(p) == Some(press) {
                                    self.tracked.insert(p);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if changed {
            self.refresh(factory, world);
        }
    }

    fn refresh(&mut self, factory: &mut Factory, world: &dyn BlockAccess) {
        let now = factory.plant.now_ms();
        let mut rows = self.presses.rows.write().unwrap_or_else(|e| e.into_inner());
        let gone: Vec<BlockPos> = rows
            .keys()
            .copied()
            .filter(|p| !self.tracked.contains(p))
            .collect();
        for pos in gone {
            if let Some(row) = rows.remove(&pos) {
                self.pending.insert(pos, (row.press, row.owed));
            }
        }
        for &pos in &self.tracked {
            let row = rows.entry(pos).or_insert_with(|| {
                let (press, owed) = self.pending.remove(&pos).unwrap_or_default();
                Row {
                    press,
                    owed,
                    last_ms: now,
                    ..Row::default()
                }
            });
            // 场变之前的时间按原来的场走完。
            row.elapse(now, &self.presses.ids);
            for (pair, force) in ANCHOR_PAIRS.iter().zip(&mut row.anchors) {
                for (offset, force) in pair.iter().zip(force) {
                    // 区块流出时读不到，保留原来记下的。
                    if let Some(block) = world.block(pos.offset(*offset)) {
                        let at = self.anchors.iter().position(|&a| a == Some(block));
                        *force = at.map_or(0, |i| i as u8 + 1);
                    }
                }
            }
            if let Some(block) = world.block(pos.offset([0, -1, 0])) {
                row.buffered = Some(block) == self.buffer;
            }
            let near = |p: &&BlockPos| interferes([p.x, p.y, p.z], [pos.x, pos.y, pos.z]);
            row.neighbours = self.tracked.iter().filter(near).count() as u32;
        }
        // 零容量、不漏电的储能当锚点，压机自己只做负载。
        let spec = SiteSpec {
            tier: ANCHOR_TIER,
            width: 1,
            priority: 0,
            kind: SiteKind::Store {
                capacity: 0,
                leak: 0,
                charge: ChargeMode::FreeOnly,
            },
        };
        let want: Vec<(BlockPos, SiteSpec)> = rows.keys().map(|&p| (p, spec)).collect();
        factory.set_site_terminals_for(OWNER, &want);
        for (&pos, row) in rows.iter_mut() {
            row.index = factory.power.site_store(pos);
        }
    }

    /// 补接晚于站点出现的机器句柄。
    pub fn relink(&mut self, factory: &Factory) {
        let mut rows = self.presses.rows.write().unwrap_or_else(|e| e.into_inner());
        for (&pos, row) in rows.iter_mut() {
            if row.machine.as_ref().is_none_or(|w| w.strong_count() == 0) {
                let id = factory.machines.machine_at(pos);
                row.machine = id.and_then(|id| factory.plant.machine_handle(id));
            }
        }
    }

    /// `pos` 处压机的读数。
    pub fn reading(&self, pos: BlockPos) -> Option<GravityReading> {
        let rows = self.presses.rows.read().unwrap_or_else(|e| e.into_inner());
        let row = rows.get(&pos)?;
        Some(GravityReading {
            press: row.press,
            strength: row.strength(),
            neighbours: row.neighbours,
            buffered: row.buffered,
            wait: row.wait,
            powered: row.powered,
        })
    }

    /// 换下一批要压的等级；在压的这批不受影响。没有压机或没变时返回假。
    pub fn set_grade(&mut self, pos: BlockPos, grade: Grade) -> bool {
        self.edit(pos, |p| {
            let changed = p.grade != grade;
            p.grade = grade;
            changed
        })
    }

    /// 连着失稳停机后复位。
    pub fn reset(&mut self, pos: BlockPos) -> bool {
        self.edit(pos, Press::reset)
    }

    fn edit(&mut self, pos: BlockPos, f: impl FnOnce(&mut Press) -> bool) -> bool {
        let mut rows = self.presses.rows.write().unwrap_or_else(|e| e.into_inner());
        rows.get_mut(&pos).is_some_and(|r| f(&mut r.press))
    }
}
