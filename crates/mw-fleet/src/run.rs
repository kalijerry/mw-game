//! 推进：走物理步，把撞碎和断开落到方块上，按加载情况冻结和解冻。
use crate::catalog::Catalog;
use crate::fleet::{Berth, Fleet, Lost, State, RATE};
use crate::ground::{cell, loaded, pos, WorldRef};
use crate::heading::Heading;
use crate::launch::{bounds, grid_of};
use crate::regions::Body;
use mw_motion::Pose;
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::{Cell3, Event};
use mw_world::{BlockAccess, BlockPos, AIR};
use std::collections::BTreeMap;
mod divide;

/// 一次最多补几步，再多就丢掉，免得越卡越慢。
const CATCH_UP: u64 = 6;

/// 推进时发生的、宿主要处理的事。
#[derive(Default)]
pub struct Outcome {
    /// 掉下来的方块。
    pub lost: Vec<Lost>,
    /// 撞坏的地形，宿主负责拆掉并决定掉落。只在允许撞坏地形时才有。
    pub ground: Vec<BlockPos>,
    /// 不再存在的载具。
    pub gone: Vec<SpaceKey>,
    /// 新断出来的载具：从哪辆，断成哪辆。
    pub split: Vec<(SpaceKey, SpaceKey)>,
}

impl Fleet {
    /// 推进到游戏时间 `now_ms`。`world` 要能按区块取到方块，取不到的当没加载。
    pub fn step<W: BlockAccess + ?Sized>(
        &mut self,
        world: &W,
        spaces: &mut Spaces,
        catalog: &Catalog,
        now_ms: u64,
    ) -> Outcome {
        self.step_with(&WorldRef(world), spaces, catalog, now_ms)
    }

    fn step_with(
        &mut self,
        world: &dyn BlockAccess,
        spaces: &mut Spaces,
        catalog: &Catalog,
        now_ms: u64,
    ) -> Outcome {
        let ticks = now_ms.saturating_mul(RATE);
        let (target, part) = (ticks / 1000, ticks % 1000);
        let done = self.done.unwrap_or(target).min(target);
        self.done = Some(target);
        self.blend = part as f64 / 1000.0;
        let mut out = Outcome::default();
        if self.berths.is_empty() {
            return out;
        }
        let catch = (target - done).min(CATCH_UP);
        for i in 0..catch {
            self.settle(world, spaces, catalog);
            self.fit_armor(spaces, catalog);
            self.land_shells(spaces, catalog, &mut out);
            self.rehome();
            let poses: Vec<_> = self
                .berths
                .iter()
                .map(|(k, b)| (*k, self.pose_of(b)))
                .collect();
            for (k, p) in poses {
                self.berths.entry(k).and_modify(|b| b.before = p);
            }
            let step = target - catch + i + 1;
            self.turn_helms(step);
            let ms = step * 1000 / RATE;
            for (region, events) in self.physics.step(world, catalog, ms) {
                self.apply(spaces, catalog, (region, &events), &mut out);
            }
            self.sync_live_armor();
        }
        out
    }

    /// 周围没加载齐的冻结，加载齐了的放回物理世界。
    fn settle(&mut self, world: &dyn BlockAccess, spaces: &Spaces, catalog: &Catalog) {
        let keys: Vec<SpaceKey> = self.berths.keys().copied().collect();
        for key in keys {
            let Some(b) = self.berths.get(&key) else {
                continue;
            };
            let pose = self.pose_of(b);
            let ready = loaded(world, &pose, b.bounds);
            match (&b.state, ready) {
                (State::Live(id), false) => {
                    let id = *id;
                    let memory = self.physics.memory(id).unwrap_or_default();
                    self.physics.remove(id);
                    self.put(key, State::Frozen(pose, memory));
                }
                (State::Frozen(_, memory), true) => {
                    let (heading, loose, memory) = (b.heading, b.loose, memory.clone());
                    let Some(space) = spaces.get(key) else {
                        continue;
                    };
                    let grid = grid_of(space, catalog, heading);
                    let target = heading.to_grid(&pose);
                    if let Ok(id) = self.physics.add(grid, &target, loose) {
                        self.physics.recall(id, &memory);
                        self.put(key, State::Live(id));
                    }
                }
                _ => {}
            }
        }
    }

    fn put(&mut self, key: SpaceKey, state: State) {
        self.berths.entry(key).and_modify(|b| b.state = state);
    }

    /// 把一片区域一步里的事落到方块上。
    pub(crate) fn apply(
        &mut self,
        spaces: &mut Spaces,
        catalog: &Catalog,
        (region, events): (u32, &[Event]),
        out: &mut Outcome,
    ) {
        let mut keys: BTreeMap<Body, SpaceKey> = self
            .berths
            .iter()
            .filter_map(|(k, b)| match b.state {
                State::Live(id) => Some((id, *k)),
                State::Frozen(..) | State::Mirrored(..) => None,
            })
            .collect();
        let body = |craft| Body { region, craft };
        let mut hit = Vec::new();
        for e in events {
            match *e {
                Event::GroundBroken(at) => out.ground.extend(self.physics.block(region, at)),
                Event::CellBroken {
                    craft, cell, at, ..
                } => {
                    if let Some(&key) = keys.get(&body(craft)) {
                        let at = self.physics.outward(region, at);
                        self.on_armor_cell_broken(key, cell);
                        self.lose(spaces, key, cell, at, out);
                        hit.push(key);
                    }
                }
                Event::Split { from, into } => {
                    let (from, into) = (body(from), body(into));
                    let Some(&key) = keys.get(&from) else {
                        continue;
                    };
                    hit.push(key);
                    if let Some(new) = self.divide(spaces, key, into) {
                        keys.insert(into, new);
                        out.split.push((key, new));
                        hit.push(new);
                    } else {
                        // 断下来就没了的那部分，碎掉的格子仍记在原来那辆名下。
                        keys.insert(into, key);
                    }
                }
                Event::Gone(id) => {
                    let id = body(id);
                    let still = keys.remove(&id).filter(|k| self.is(*k, id));
                    if let Some(key) = still {
                        self.berths.remove(&key);
                        self.on_armor_gone(key);
                        spaces.remove(key);
                        out.gone.push(key);
                    }
                }
            }
        }
        hit.sort_unstable();
        hit.dedup();
        for key in hit {
            self.fitted.remove(&key);
            self.reconcile(spaces, catalog, key, out);
        }
    }

    fn is(&self, key: SpaceKey, id: Body) -> bool {
        self.berths
            .get(&key)
            .is_some_and(|b| matches!(b.state, State::Live(i) if i == id))
    }

    fn lose(
        &mut self,
        spaces: &mut Spaces,
        key: SpaceKey,
        grid_cell: Cell3,
        at: [f64; 3],
        out: &mut Outcome,
    ) {
        let Some(heading) = self.berths.get(&key).map(|b| b.heading) else {
            return;
        };
        let p = pos(heading.back(grid_cell));
        if let Some(block) = spaces.get_mut(key).and_then(|s| s.set(p, AIR)) {
            if block != AIR {
                out.lost.push(Lost {
                    block,
                    at,
                    from: (key, p),
                });
            }
        }
    }
}
