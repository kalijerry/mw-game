//! 世界变化：轨道和车站的放下、拆掉与区块载入。

use mw_runtime::{coord, Coord};
use mw_world::{BlockAccess, BlockId, BlockPos, World, WorldEvent, CHUNK_SIZE};

use mw_railway::Rail;

use crate::site::{at, key, Part, RailSite, Shed};

impl RailSite {
    /// 喂世界变化，返回拆掉的车站名下的货和车辆。区块流出时沿用最后的样子。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Shed> {
        let mut shed = Vec::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    self.put(world, pos, new, &mut shed);
                    // 头顶的轨道跟着道砟变。
                    let above = pos.offset([0, 1, 0]);
                    if self.railway.track().get(key(above)).is_some() {
                        if let Some(id) = world.block(above) {
                            self.put(world, above, id, &mut shed);
                        }
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    let known = self.seen.get(&c).into_iter().flatten();
                    for pos in known.map(|p| at(*p)).collect::<Vec<_>>() {
                        if let Some(id) = world.block(pos) {
                            self.put(world, pos, id, &mut shed);
                        }
                    }
                    if !chunk.present().any(|id| self.parts.contains_key(&id)) {
                        continue;
                    }
                    let cell = |c: Coord, l: u8| c * coord(CHUNK_SIZE) + Coord::from(l);
                    let found: Vec<(BlockPos, BlockId)> = chunk
                        .iter()
                        .filter(|(_, id)| self.parts.contains_key(id))
                        .map(|(p, id)| {
                            let (x, y, z) = (cell(c.x, p.x), cell(c.y, p.y), cell(c.z, p.z));
                            (BlockPos::new(x, y, z), id)
                        })
                        .collect();
                    for (pos, id) in found {
                        self.put(world, pos, id, &mut shed);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        shed
    }

    /// `pos` 现在是 `block`。
    fn put(&mut self, world: &World, pos: BlockPos, block: BlockId, shed: &mut Vec<Shed>) {
        let p = key(pos);
        let part = self.parts.get(&block).copied();
        if part.is_none() {
            let known = self.seen.get_mut(&pos.chunk());
            if !known.is_some_and(|set| set.remove(&p)) {
                return;
            }
        } else {
            self.seen.entry(pos.chunk()).or_default().insert(p);
        }
        // 原来是别的东西时先拆掉。
        if !matches!(part, Some(Part::Track { .. })) {
            self.railway.remove_rail(p);
        }
        if part != Some(Part::Station) && self.railway.view(p).is_some() {
            let back = self.railway.remove_station(p);
            if !back.is_empty() {
                shed.push((pos, back));
            }
        }
        if !matches!(part, Some(Part::Equipment(_) | Part::Substation)) {
            self.railway.remove_fixture(p);
        }
        match part {
            Some(Part::Track {
                signal,
                siding,
                wired,
            }) => {
                let below = world.block(pos.offset([0, -1, 0]));
                // 下面的区块没载入时沿用上次的结论。
                let bedded = match below {
                    Some(id) => Some(id) == self.gravel,
                    None => self.railway.track().get(p).is_some_and(|r| r.bedded),
                };
                let rail = Rail {
                    signal,
                    siding,
                    wired,
                    bedded,
                };
                self.railway.set_rail(p, rail);
            }
            Some(Part::Station) => self.railway.add_station(p),
            Some(Part::Equipment(kind)) => self.railway.add_equipment(p, kind),
            Some(Part::Substation) => self.railway.add_substation(p),
            None => {}
        }
    }
}
