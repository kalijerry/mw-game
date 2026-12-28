//! 世界变化：锚点的放下、拆掉和区块载入。

use mw_tether::Anchor;
use mw_world::{BlockAccess, BlockId, BlockPos, Coord, World, WorldEvent};

use crate::climb::{one_way, Down};
use crate::site::{at, key, Scrapped, State, TetherSite};

/// 到这个高度算山顶（暂定）。
const PEAK: Coord = 110;
/// 水平这么多格以内有水算海上平台。
const SHORE: i32 = 3;

impl TetherSite {
    /// 喂世界变化；返回拆掉的锚点名下的东西。区块流出时沿用最后的样子。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Scrapped> {
        let mut dropped = Vec::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    self.put(world, pos, new, &mut dropped);
                }
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    let here: Vec<BlockPos> = self
                        .anchors
                        .keys()
                        .map(|p| at(*p))
                        .filter(|p| p.chunk() == c)
                        .collect();
                    for pos in here {
                        if let Some(id) = world.block(pos) {
                            self.put(world, pos, id, &mut dropped);
                        }
                    }
                    if !chunk.present().any(|id| self.anchor_blocks.contains(&id)) {
                        continue;
                    }
                    let found: Vec<(BlockPos, BlockId)> = chunk
                        .iter()
                        .filter(|(_, id)| self.anchor_blocks.contains(id))
                        .map(|(p, id)| (c.origin().offset([p.x, p.y, p.z].map(i32::from)), id))
                        .collect();
                    for (pos, id) in found {
                        self.put(world, pos, id, &mut dropped);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        dropped
    }

    /// `pos` 现在是 `block`。
    fn put(&mut self, world: &World, pos: BlockPos, block: BlockId, out: &mut Vec<Scrapped>) {
        if !self.anchor_blocks.contains(&block) {
            if let Some(gone) = self.anchors.remove(&key(pos)) {
                let held = u32::from(gone.running.is_some());
                let top = one_way(gone.cable.anchor().segments());
                out.push(Scrapped {
                    pos,
                    segments: gone.cable.lowered() + held,
                    climbers: gone.climbers,
                    stations: gone.stations,
                    core: gone.core,
                    dock: gone.dock,
                    pods: gone.cars.map(|c| {
                        c.filter(|h| h.ms < top || h.back == Some(Down::Pod))
                            .map(|h| h.pod)
                    }),
                    goods: gone
                        .cars
                        .map(|c| c.filter(|h| h.back == Some(Down::Goods)).map(|h| h.pod)),
                });
            }
        } else if !self.anchors.contains_key(&key(pos)) {
            let state = State::new(self.site_of(world, pos));
            self.anchors.insert(key(pos), state);
        }
    }

    fn site_of(&self, world: &World, pos: BlockPos) -> Anchor {
        let wet = (-SHORE..=SHORE).any(|x| {
            (-SHORE..=SHORE).any(|z| {
                let near = world.block(pos.offset([x, -1, z]));
                near.is_some_and(|id| self.water.contains(&id))
            })
        });
        if wet {
            Anchor::Sea
        } else if pos.y >= PEAK {
            Anchor::Mountain
        } else {
            Anchor::Plain
        }
    }
}
