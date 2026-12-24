//! 在途货物独立于可卸载的区块。按有方向的整条路径保存，以免换线后串货。
use mw_logistics::belt::{LineState, SlotState};
use mw_logistics::fluid::{FluidLineState, FluidSegment, TICK_MS};
use mw_logistics::net::Chain;
use mw_logistics::tier::{Class, Material, PipeRules, Size, TierRules};
use mw_machine::Dropped;
use mw_runtime::{Reader, Writer};
use mw_world::{BlockAccess, BlockPos, World};
use std::collections::{BTreeMap, BTreeSet};
mod payload_fluid_line_state;
pub(super) use payload_fluid_line_state::load;
pub(super) use payload_fluid_line_state::release;
pub(super) use payload_fluid_line_state::save;

/// 路线里每格的档位字节：最高位表示宽管，低位是档位。旧存档没有这一位。
pub(super) const WIDE_BIT: u8 = 0x80;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Route {
    src: BlockPos,
    dst: BlockPos,
    pipe: Vec<(BlockPos, u8)>,
}

impl Route {
    pub fn of(c: &Chain) -> Self {
        Self {
            src: c.source,
            dst: c.target,
            pipe: c
                .cells
                .iter()
                .copied()
                .zip(c.tiers.iter().copied())
                .enumerate()
                .map(|(i, (p, t))| {
                    let wide = c.wide.get(i).copied().unwrap_or(false);
                    (p, if wide { t | WIDE_BIT } else { t })
                })
                .collect(),
        }
    }
    pub(super) fn first_cell(&self) -> BlockPos {
        self.pipe[0].0
    }
    pub(super) fn to_chain(
        &self,
        family: mw_logistics::conduit::Family,
        tag: mw_logistics::tag::Tag,
    ) -> Chain {
        Chain {
            family,
            tag,
            cells: self.pipe.iter().map(|&(p, _)| p).collect(),
            tiers: self.pipe.iter().map(|&(_, t)| t & !WIDE_BIT).collect(),
            wide: self.pipe.iter().map(|&(_, t)| t & WIDE_BIT != 0).collect(),
            source: self.src,
            target: self.dst,
        }
    }
    /// 整条路线换到新位置；有一格没有去处就是 `None`。
    pub(super) fn moved(&self, to: impl Fn(BlockPos) -> Option<BlockPos>) -> Option<Self> {
        let pipe = self.pipe.iter().map(|&(p, t)| Some((to(p)?, t)));
        Some(Self {
            src: to(self.src)?,
            dst: to(self.dst)?,
            pipe: pipe.collect::<Option<_>>()?,
        })
    }
    fn loaded(&self, world: &World) -> bool {
        world.block(self.src).is_some()
            && world.block(self.dst).is_some()
            && self.pipe.iter().all(|(p, _)| world.block(*p).is_some())
    }
}

pub(super) type Parked<S> = BTreeMap<Route, S>;

pub(super) trait Payload: Sized {
    fn encode(&self, w: &mut Writer, name: &dyn Fn(u32) -> Option<String>) -> Result<(), String>;
    fn decode(
        r: &mut Reader<'_>,
        row: &Route,
        id: &dyn Fn(&str) -> Option<u32>,
    ) -> Result<Self, String>;
    fn release(&self, pos: BlockPos) -> Dropped;
    fn count(&self) -> u32;
}

impl Payload for LineState {
    fn encode(&self, w: &mut Writer, name: &dyn Fn(u32) -> Option<String>) -> Result<(), String> {
        for slot in &self.slots {
            if let Some(s) = slot {
                w.u8(1)
                    .str(&name(s.item).ok_or("管中物品未登记")?)
                    .u32(s.count)
                    .u32(s.elapsed);
            } else {
                w.u8(0);
            }
        }
        Ok(())
    }
    fn decode(
        r: &mut Reader<'_>,
        row: &Route,
        id: &dyn Fn(&str) -> Option<u32>,
    ) -> Result<Self, String> {
        let mut slots = Vec::new();
        for &(_, tier) in &row.pipe {
            match r.u8()? {
                0 => slots.push(None),
                1 => {
                    let item = id(r.str()?).ok_or("无法还原管中物品")?;
                    let count = r.u32()?;
                    let elapsed = r.u32()?;
                    let limits = TierRules.item_segment(
                        Material {
                            class: Class::Metal,
                            tier: (tier & !WIDE_BIT).into(),
                        },
                        if tier & WIDE_BIT != 0 {
                            Size::Wide
                        } else {
                            Size::Standard
                        },
                    );
                    if count == 0 || count > limits.packet || elapsed > limits.service_ms {
                        return Err("管中包裹超限".into());
                    }
                    slots.push(Some(SlotState {
                        item,
                        count,
                        elapsed,
                    }));
                }
                _ => return Err("无效的物品管槽位".into()),
            }
        }
        Ok(Self {
            slots,
            now_ms: 0,
            whitelist: Vec::new(),
        })
    }
    fn release(&self, pos: BlockPos) -> Dropped {
        Dropped {
            pos,
            items: self
                .slots
                .iter()
                .flatten()
                .map(|s| (s.item, s.count))
                .collect(),
            fluids: vec![],
        }
    }
    fn count(&self) -> u32 {
        self.slots.iter().flatten().map(|s| s.count).sum()
    }
}
