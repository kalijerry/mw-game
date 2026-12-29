//! 一次改写同一区块里的许多格：挖掘和爆炸这类成片改动的写入口。
//!
//! 结果与逐格调用 [`World::set_block_with`] 相同（方块、事件次序、待重建的网格与光照、修改记录），
//! 只是区块只查一次，各种标记也只在最后落一次。

use std::sync::Arc;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::coords::{ChunkPos, LocalPos};
use crate::world::{World, WorldEvent};

/// 同级灯换色时亮度没有变化，不能等到光照写回才刷新色调。
pub(crate) fn recoloured(registry: &dyn BlockRegistry, old: BlockId, new: BlockId) -> bool {
    registry.has_coloured_light()
        && registry.emission(old) > 0
        && registry.emission(old) == registry.emission(new)
        && registry.emission_color(old) != registry.emission_color(new)
}

/// 落在区块边缘的格子会被哪些方向的相邻区块采样到，27 个方向各占一位。
#[derive(Default)]
pub(crate) struct Reach(u32);

impl Reach {
    pub(crate) fn all() -> Self {
        Self((1 << 27) - 1)
    }

    /// 低边、内部、高边：各轴上这一格够得到的方向，三位依次对应 -1、0、+1。
    fn axis(v: u8) -> u32 {
        match v {
            0 => 0b011,
            15 => 0b110,
            _ => 0b010,
        }
    }

    pub(crate) fn add(&mut self, p: LocalPos) {
        let (x, y, z) = (Self::axis(p.x), Self::axis(p.y), Self::axis(p.z));
        for dy in (0..3).filter(|d| (y >> d) & 1 == 1) {
            for dz in (0..3).filter(|d| (z >> d) & 1 == 1) {
                self.0 |= x << (dy * 9 + dz * 3);
            }
        }
    }

    pub(crate) fn chunks(
        self,
        c: ChunkPos,
        extra: impl Fn(ChunkPos) -> bool,
    ) -> impl Iterator<Item = ChunkPos> {
        (0..27).filter_map(move |i| {
            let p = c.offset([i % 3 - 1, i / 9 - 1, i / 3 % 3 - 1]);
            ((self.0 >> i) & 1 != 0 || extra(p)).then_some(p)
        })
    }
}

impl World {
    /// 把 `chunk` 里的各格依次改成给定方块，返回实际改变的格数。区块未加载时什么都不做。
    /// 有外部状态、宿主不许替换的格子跳过，见 [`World::set_edit_check`]。
    pub fn edit_chunk(
        &mut self,
        chunk: ChunkPos,
        edits: &[(LocalPos, BlockId)],
        registry: &dyn BlockRegistry,
    ) -> usize {
        let Some(slot) = self.chunks.get_mut(&chunk) else {
            return 0;
        };
        let origin = chunk.origin();
        let at = |p: LocalPos| origin.offset([i32::from(p.x), i32::from(p.y), i32::from(p.z)]);
        let check = self.edit_check.as_ref();
        let refused = |p, old| old != AIR && check.is_some_and(|check| !check(at(p)));
        // 写时复制只在确有改动时发生。
        let idle = |&(p, id): &(LocalPos, BlockId)| {
            let old = slot.get(p);
            old == id || refused(p, old)
        };
        if edits.iter().all(idle) {
            return 0;
        }
        let data = Arc::make_mut(slot);
        // 只有存着断面的区块才需要记下改了哪些格。
        let mut uncut = self.cuts.contains_key(&chunk).then(Vec::new);
        let mut wl_state: std::collections::BTreeMap<u16, Option<crate::fluid_def::FluidInfo>> =
            std::collections::BTreeMap::new();
        let (mut reach, mut changed) = (Reach::default(), 0);
        // 连续相同的一对新旧方块只比较一次光学属性。
        let (mut relight, mut last) = (false, None);
        let light = |b| {
            (
                registry.is_opaque(b),
                registry.emission(b),
                registry.light_filter(b),
            )
        };
        for &(p, id) in edits {
            let lin = p.index() as u16;
            let old = data.get(p);
            let old_wl = match wl_state.get(&lin).copied() {
                Some(v) => v,
                None => self.waterlog.get(&chunk).and_then(|m| m.get(&lin).copied()),
            };
            let target = if id == AIR {
                old_wl
                    .and_then(|f| registry.fluid_block(f.kind, f.level))
                    .unwrap_or(AIR)
            } else {
                id
            };
            if refused(p, old) {
                continue;
            }
            let next_wl = if id == AIR {
                None
            } else if old != target && old_wl.is_some() {
                old_wl.filter(|&f| registry.can_waterlog(target, f))
            } else if old != target && old_wl.is_none() {
                crate::waterlog::water_source_of(registry, old)
                    .filter(|&f| registry.can_waterlog(target, f))
            } else {
                old_wl
            };
            if old == target && next_wl == old_wl {
                continue;
            }
            if next_wl != old_wl {
                wl_state.insert(lin, next_wl);
                relight = true;
            }
            data.set(p, target);
            if old != target {
                self.events.push(WorldEvent::BlockChanged {
                    pos: at(p),
                    old,
                    new: target,
                });
            }
            if last != Some((old, target)) {
                relight = relight || light(old) != light(target);
                if recoloured(registry, old, target) {
                    reach = Reach::all();
                }
                last = Some((old, target));
            }
            reach.add(p);
            uncut.iter_mut().for_each(|list| list.push(at(p)));
            changed += 1;
        }
        if changed == 0 {
            return 0;
        }
        for (lin, wl) in wl_state {
            let lp = LocalPos::from_index(usize::from(lin));
            let pos = at(lp);
            match wl {
                Some(f) => self.set_waterlog_raw(pos, f),
                None => self.clear_waterlog_raw(pos),
            }
        }
        for pos in uncut.into_iter().flatten() {
            self.set_cut(pos, 0);
        }
        for n in reach.chunks(chunk, |_| false) {
            if self.chunks.contains_key(&n) {
                self.dirty.insert(n);
            }
        }
        if relight {
            self.light_dirty.insert(chunk);
            self.bump_light_revision(chunk);
        }
        self.modified.insert(chunk);
        changed
    }
}
