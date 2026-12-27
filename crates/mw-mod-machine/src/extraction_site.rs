//! 多级萃取线：头槽旁边沿一个方向接混合澄清槽，接了几级决定能开哪道工序。
//!
//! 只看直线：四个水平方向里挨着头槽、连续不断的最长一排算数，拐弯和隔开的不算。
//! 每道工序要几级由内容方给（按出料物品认），级数不够的工序开不了新批次
//! （[`mw_machine::Machine::set_withheld`]），进出料、供电和配方仍是机器自己的事。
//! 数过的级数写进存档，读档后旁边区块还没载入时照样开工。

mod save;

use mw_items::ItemRegistry;
use mw_machine::{Factory, FluidId, ItemId, Product};
use mw_world::{delta, BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

/// 头槽的方块键。
pub const HEAD: &str = "base:extraction_head";
/// 混合澄清槽的方块键。
pub const STAGE: &str = "base:settler_stage";
/// 一排最多认几级。
pub const MAX_LINE: u16 = 60;

/// 世界里全部萃取线。
#[derive(Debug, Default)]
pub struct ExtractionSite {
    heads: BTreeSet<BlockId>,
    stages: BTreeSet<BlockId>,
    /// 出料与至少要的级数。
    needs: Vec<(Product, u16)>,
    /// 头槽位置与它接了几级。
    lines: BTreeMap<BlockPos, u16>,
}

fn variants(blocks: &dyn BlockRegistry, name: &str) -> BTreeSet<BlockId> {
    let Some(first) = blocks.lookup(name) else {
        return BTreeSet::new();
    };
    let n = blocks.state(first).map_or(1, |s| s.kind.variants());
    (0..n).map(|i| BlockId(first.0 + u32::from(i))).collect()
}

impl ExtractionSite {
    /// 按方块表认头槽和澄清槽，每道工序要几级取自内容方（[`mw_content::extraction`]）。
    ///
    /// 物品表或流体表里没有某道工序的出料（精简内容）时跳过那一道。
    pub fn new(
        blocks: &dyn BlockRegistry,
        items: &ItemRegistry,
        fluid: impl Fn(&str) -> Option<FluidId>,
    ) -> Result<Self, String> {
        let needs = mw_content::extraction::stage_needs().map_err(|e| e.0)?;
        let needs = needs.into_iter().filter_map(|need| {
            let outputs = need.outputs.iter();
            let ids: Option<Vec<ItemId>> = outputs.map(|k| items.id(k).map(|i| i.0)).collect();
            let fluids = need.fluids.iter();
            let fluids: Option<Vec<_>> = fluids.map(|(k, n)| Some((fluid(k)?, *n))).collect();
            let product = Product {
                items: ids?,
                fluids: fluids?,
            };
            Some((product, need.stages))
        });
        Ok(Self {
            heads: variants(blocks, HEAD),
            stages: variants(blocks, STAGE),
            needs: needs.collect(),
            lines: BTreeMap::new(),
        })
    }

    /// 头槽 `pos` 接了几级；不是头槽为 `None`。
    pub fn stages(&self, pos: BlockPos) -> Option<u16> {
        self.lines.get(&pos).copied()
    }

    /// 处理世界变化：只重数碰得到的头槽。数到没载入的区块时保持原样。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        let mut touched = Vec::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if self.heads.contains(&new) {
                        self.lines.entry(pos).or_insert(0);
                    } else if self.heads.contains(&old) {
                        self.lines.remove(&pos);
                    }
                    let part = |id| self.heads.contains(&id) || self.stages.contains(&id);
                    if part(old) || part(new) {
                        touched.push(pos);
                    }
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    let part = |id| self.heads.contains(&id) || self.stages.contains(&id);
                    if !chunk.present().any(part) {
                        continue;
                    }
                    for (p, id) in chunk.iter() {
                        if !part(id) {
                            continue;
                        }
                        let pos = at.origin().offset([p.x, p.y, p.z].map(i32::from));
                        if self.heads.contains(&id) {
                            self.lines.entry(pos).or_insert(0);
                        }
                        touched.push(pos);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if touched.is_empty() {
            return;
        }
        let near = |a: BlockPos, b: BlockPos| {
            a.y == b.y
                && delta(a.x, b.x)
                    .unsigned_abs()
                    .saturating_add(delta(a.z, b.z).unsigned_abs())
                    <= u32::from(MAX_LINE) + 1
        };
        let heads = self.lines.keys().copied();
        let heads = heads.filter(|h| touched.iter().any(|t| near(*h, *t)));
        for head in heads.collect::<Vec<_>>() {
            if let Some(n) = self.count(world, head) {
                self.lines.insert(head, n);
            }
        }
    }

    /// 四个方向里最长的一排；有一排数到没载入的地方且还说不准时为 `None`。
    fn count(&self, world: &World, head: BlockPos) -> Option<u16> {
        let mut best = 0;
        let mut unsure = false;
        for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            let mut n = 0;
            while n < MAX_LINE {
                let step = i32::from(n) + 1;
                let pos = head.offset([dx * step, 0, dz * step]);
                match world.block(pos) {
                    Some(id) if self.stages.contains(&id) => n += 1,
                    Some(_) => break,
                    None => {
                        unsure = true;
                        break;
                    }
                }
            }
            best = best.max(n);
        }
        let known = self.lines.get(&head).copied().unwrap_or(0);
        (!unsure || best >= known).then_some(best)
    }

    /// 接了 `have` 级时开不了的工序。
    fn withheld(&self, have: u16) -> Vec<Product> {
        let short = self.needs.iter().filter(|(_, need)| have < *need);
        short.map(|(product, _)| product.clone()).collect()
    }

    /// 头槽 `pos` 下了单但级数不够时，给出（已接，至少要）。
    pub fn short(&self, factory: &Factory, pos: BlockPos) -> Option<(u16, u16)> {
        let have = self.stages(pos)?;
        let id = factory.machines.machine_at(pos)?;
        let machine = factory.plant.machine(id);
        let ordered = machine.ordered()?;
        let found = self.needs.iter().find(|(p, _)| p.matches(ordered));
        let need = found?.1;
        (have < need).then_some((have, need))
    }

    /// 推进前调用：把每个头槽级数不够的工序停下，够了的放开。
    pub fn hold(&self, factory: &mut Factory) {
        for (&head, &have) in &self.lines {
            let Some(id) = factory.machines.machine_at(head) else {
                continue;
            };
            let withheld = self.withheld(have);
            if factory.plant.machine(id).withheld() != withheld {
                factory.plant.machine_mut(id).set_withheld(withheld);
            }
        }
    }
}
