//! 把算好的光照写回世界，并让受边界变化影响的外侧区块重算。

use std::sync::Arc;

use super::{chunk_at, RegionLight};
use crate::block::{BlockRegistry, WHITE};
use crate::bulk_edit::Reach;
use crate::coords::{ChunkPos, Face, LocalPos};
use crate::light_rows::LightRows;
use crate::rows::{ROW, ROWS};
use crate::world::World;

/// 把 [`super::compute_region`] 的结果原子写回已加载的区块，返回光照实际改变的区块。
/// 写入前先校验范围内全部 27 个区块的修订号均与当前世界匹配；任何一个过期就整份丢弃，
/// 不产生部分写入，并把 `center` 重新标为待算。
/// 与世界里现有光照比较：范围边界上的格子若有变化，外侧区块也要重算（天光向下接力）。
/// 范围里已卸载的区块直接忽略。
pub fn apply_region(world: &mut World, center: ChunkPos, levels: RegionLight) -> Vec<ChunkPos> {
    apply(world, center, levels, |_, _, _, _| {})
}

/// 与 [`apply_region`] 同样原子写回，并标记需要重建的网格。
/// `wide` 标识可能读取边界一格以外的网格或曾用估光的网格。
pub fn apply_region_with_mesh(
    world: &mut World,
    registry: &dyn BlockRegistry,
    center: ChunkPos,
    levels: RegionLight,
    wide: impl Fn(ChunkPos) -> bool,
) -> Vec<ChunkPos> {
    apply(world, center, levels, |world, cp, old, data| {
        let reach = match (old, data) {
            _ if tint_uncertain(world, registry, cp) => Reach::all(),
            (_, None) => return,
            (Some(old), Some(data)) if world.light_settled(cp) => boundary(old, data),
            _ => Reach::all(),
        };
        for n in reach.chunks(cp, &wide) {
            world.mark_mesh_dirty(n);
        }
    })
}

// 色调还取决于附近的光源，即使隔墙处的标量亮度不变。换灯或拆灯时保留整圈。
fn tint_uncertain(world: &World, registry: &dyn BlockRegistry, p: ChunkPos) -> bool {
    if !registry.has_coloured_light() {
        return false;
    }
    let (Some(old), Some(now)) = (world.lit_chunk(p), world.chunk_arc(p)) else {
        return false;
    };
    if Arc::ptr_eq(old, now) {
        return false;
    }
    let mut emitter = false;
    for b in old.present().chain(now.present()) {
        if registry.emission(b) > 0 {
            if registry.emission_color(b) != WHITE {
                return true;
            }
            emitter = true;
        }
    }
    // 白光也会稀释邻近彩灯的色调。相邻网格最多再向外读一圈。
    emitter
        && (-2..=2).any(|y| {
            (-2..=2).any(|z| {
                (-2..=2).any(|x| {
                    world.chunk_arc(p.offset([x, y, z])).is_some_and(|c| {
                        c.present().any(|b| {
                            registry.emission(b) > 0 && registry.emission_color(b) != WHITE
                        })
                    })
                })
            })
        })
}

/// 只比较外壳。行端决定 x 方向，端点一旦变了就已覆盖行内变化能触及的所有邻块。
fn boundary(old: &LightRows, data: &LightRows) -> Reach {
    let mut reach = Reach::default();
    reach.add(LocalPos::new(1, 1, 1));
    for r in 0..ROWS {
        let (a, b) = (old.row(r), data.row(r));
        let (y, z) = (r / ROW, r % ROW);
        let last = ROW - 1;
        let low = a[0] != b[0];
        let high = a[last] != b[last];
        if low {
            reach.add(LocalPos::from_index(r * ROW));
        }
        if high {
            reach.add(LocalPos::from_index(r * ROW + last));
        }
        if !low && !high && (y == 0 || y == last || z == 0 || z == last) && a != b {
            reach.add(LocalPos::from_index(r * ROW + 1));
        }
    }
    reach
}

fn apply(
    world: &mut World,
    center: ChunkPos,
    levels: RegionLight,
    mut mark: impl FnMut(&mut World, ChunkPos, Option<&LightRows>, Option<&LightRows>),
) -> Vec<ChunkPos> {
    let base = ChunkPos::new(center.x - 1, center.y - 1, center.z - 1);
    for (n, &rev) in levels.revisions.iter().enumerate() {
        let cp = chunk_at(base, n);
        if world.is_loaded(cp) && world.light_revision(cp) != rev {
            world.retry_light_dirty(center);
            return Vec::new();
        }
    }
    let mut changed = Vec::new();
    let mut outside: Vec<ChunkPos> = Vec::new();
    for (n, data) in levels.levels.into_iter().enumerate() {
        let cp = chunk_at(base, n);
        let Some(data) = data else {
            // set_block 不带注册表，同亮度换色也可能只有旧基线能辨认。
            mark(world, cp, None, None);
            continue;
        };
        let old = world.light.get(&cp).cloned();
        if !world.is_loaded(cp) || old.as_deref() == Some(&data) {
            continue;
        }
        mark(world, cp, old.as_deref(), Some(&data));
        changed.push(cp);
        for f in Face::ALL {
            let out = cp.neighbor(f);
            let d = [out.x - base.x, out.y - base.y, out.z - base.z];
            // 只有范围最外层的外表面格子变化，才会波及范围外。
            if d.iter().any(|c| !(0..3).contains(c))
                && surface_changed(f, |r, x| {
                    old.as_ref().is_none_or(|o| o.row(r)[x] != data.row(r)[x])
                })
            {
                outside.push(out);
            }
        }
        world.store_light(cp, Arc::new(data));
    }
    // 全部校验通过：此刻的方块就是这份光照对应的方块，记作下次增量的基线。
    for n in 0..27 {
        world.refresh_lit(chunk_at(base, n), n == 13);
    }
    for cp in outside {
        world.mark_light_dirty(cp);
    }
    changed
}

/// 区块朝 `f` 的一层格子里是否有变化。`differs(行, x)` 报告单格是否变了。
fn surface_changed(f: Face, differs: impl Fn(usize, usize) -> bool) -> bool {
    let last = ROW - 1;
    match f {
        Face::PosX => (0..ROWS).any(|r| differs(r, last)),
        Face::NegX => (0..ROWS).any(|r| differs(r, 0)),
        Face::PosY => (last * ROW..ROWS).any(|r| (0..ROW).any(|x| differs(r, x))),
        Face::NegY => (0..ROW).any(|r| (0..ROW).any(|x| differs(r, x))),
        Face::PosZ => (0..ROW).any(|y| (0..ROW).any(|x| differs(y * ROW + last, x))),
        Face::NegZ => (0..ROW).any(|y| (0..ROW).any(|x| differs(y * ROW, x))),
    }
}
