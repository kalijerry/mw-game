//! 工业研究的搬运：研究台里的样品拿去开题，机房控制器产出的“算力单元”取走投给研究系统。
//!
//! 算力按完成批次计数，不按步长折算，所以推进频率不影响研究进度。单机与服务端的驱动入口都调用这里。

use std::collections::BTreeSet;

use mw_mod_research::{ResearchSnapshot, RESEARCH_ID};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, CHUNK_SIZE};

use crate::FactoryState;

/// 算力记号的物品键。
const UNIT: &str = "compute_unit";

/// 研究台的档位。开题前把所在研究台的档位报给研究系统，低档台开不了高档的题。
const BENCH_TIERS: [u8; 4] = [3, 5, 6, 7];

/// 按方块编号记下的一类机器位置。
#[derive(Default)]
struct Placed {
    blocks: BTreeSet<BlockId>,
    at: BTreeSet<BlockPos>,
}

/// 已放置的机房控制器与研究台位置。不存档：读档后随方块事件重建。
pub(crate) struct ComputeRooms {
    rooms: Placed,
    /// 按档分开记，顺序同 `BENCH_TIERS`。
    benches: [Placed; 4],
}

impl Placed {
    fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        if self.blocks.is_empty() {
            return;
        }
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    if self.blocks.contains(&new) {
                        self.at.insert(pos);
                    } else {
                        self.at.remove(&pos);
                    }
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| self.blocks.contains(&b)) =>
                {
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if world.block(p).is_some_and(|b| self.blocks.contains(&b)) {
                                    self.at.insert(p);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl ComputeRooms {
    pub(crate) fn new(registry: &dyn BlockRegistry) -> Self {
        let placed = |names: Vec<String>| Placed {
            blocks: names.iter().filter_map(|n| registry.lookup(n)).collect(),
            at: BTreeSet::new(),
        };
        Self {
            rooms: placed(
                (2..=5)
                    .map(|g| format!("base:server_room_controller_t{g}"))
                    .collect(),
            ),
            benches: BENCH_TIERS.map(|g| placed(vec![format!("base:research_bench_t{g}")])),
        }
    }

    pub(crate) fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        self.rooms.apply(world, events);
        for benches in &mut self.benches {
            benches.apply(world, events);
        }
    }
}

impl FactoryState {
    /// 研究台里有能开题的样品就取一件开题。用不上的样品原样留着，玩家可以取回。
    fn drain_samples(&mut self) {
        let Some(sites) = &mut self.sites else {
            return;
        };
        let benches = BENCH_TIERS.iter().zip(&self.compute.benches);
        for (tier, &pos) in benches.flat_map(|(&t, b)| b.at.iter().map(move |p| (t, p))) {
            let Some(wanted) = sites
                .snapshot::<ResearchSnapshot>()
                .map(|s| s.wanted.clone())
            else {
                return;
            };
            for w in wanted.into_iter().filter(|w| w.tier <= tier) {
                let Some(item) = self.industry.items().id(&w.sample).map(|i| i.0) else {
                    continue;
                };
                let taken = self
                    .industry
                    .with_machine(pos, |m| m.input.extract(item, 1));
                if taken != Some(1) {
                    continue;
                }
                let commands = [
                    format!("tier_set {tier}"),
                    format!("material_add {} 1", w.sample),
                    format!("enqueue {} {}", w.bench, w.research),
                ];
                for text in commands {
                    if let Err(e) = sites.system_command(RESEARCH_ID, 1, &text) {
                        eprintln!("研究开题失败：{e}");
                        break;
                    }
                }
                break;
            }
        }
    }

    /// 把研究完成的做法告诉工场，没完成的研究配方机器不做。
    fn open_researched(&mut self) {
        let Some(view) = self
            .sites
            .as_ref()
            .and_then(|s| s.snapshot::<ResearchSnapshot>())
        else {
            return;
        };
        let done = view
            .unlocked_recipes
            .iter()
            .filter_map(|key| key.strip_prefix("recipe."));
        self.industry.shop.set_researched(done);
    }

    /// 研究台样品开题，再把机房输出里的算力单元投给研究系统。没装研究系统时算力直接作废。
    pub(crate) fn drain_compute(&mut self) {
        self.open_researched();
        self.drain_samples();
        let Some(item) = self.industry.items().id(UNIT).map(|i| i.0) else {
            return;
        };
        let industry = &mut self.industry;
        let points: u64 = self
            .compute
            .rooms
            .at
            .iter()
            .filter_map(|&pos| {
                industry.with_machine(pos, |m| {
                    let n = m.output.count(item);
                    u64::from(m.output.extract(item, n))
                })
            })
            .sum();
        let points = points + self.quantum.take_points();
        if points == 0 {
            return;
        }
        if let Some(sites) = &mut self.sites {
            if let Err(e) = sites.system_command(RESEARCH_ID, 1, &format!("compute_feed {points}"))
            {
                eprintln!("算力投入失败：{e}");
            }
        }
    }
}
