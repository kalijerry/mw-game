//! 光照泛洪的边界取光与队列传播。

use super::{idx, spread, N};
use crate::coords::{BlockPos, Face, CHUNK_SIZE};
use crate::world::{BlockAccess, World};
use std::collections::VecDeque;

/// 已加载区块里与外部相邻的格子从外部取光。外部指范围之外，或范围内尚未加载的区块。
/// 外部区块已加载时读它保存的光照；未加载时只有上方视为开阔天空。
/// 只需检查朝向“外部”的区块面：与已加载邻区相邻的格子由泛洪覆盖。
pub(super) fn seed_from_outside(
    world: &World,
    opaque: &[bool],
    lv: &mut [u8],
    sky: bool,
    base: BlockPos,
    loaded: &[bool; 27],
    queue: &mut VecDeque<usize>,
) {
    for n in (0..27usize).filter(|&n| loaded[n]) {
        let (cx, cy, cz) = ((n % 3) as i32, (n / 9) as i32, ((n / 3) % 3) as i32);
        for f in Face::ALL {
            let d = f.normal();
            let (nx, ny, nz) = (cx + d[0], cy + d[1], cz + d[2]);
            let inside = [nx, ny, nz].iter().all(|v| (0..3).contains(v));
            if inside && loaded[(nx + nz * 3 + ny * 9) as usize] {
                continue;
            }
            seed_face(world, opaque, lv, sky, base, [cx, cy, cz], f, queue);
        }
    }
}

/// 区块 `chunk`（范围内下标）朝 `f` 方向的一层格子，从面外取光。
#[allow(clippy::too_many_arguments)]
pub(super) fn seed_face(
    world: &World,
    opaque: &[bool],
    lv: &mut [u8],
    sky: bool,
    base: BlockPos,
    chunk: [i32; 3],
    f: Face,
    queue: &mut VecDeque<usize>,
) {
    let d = f.normal();
    let axis = (0..3).find(|&a| d[a] != 0).expect("面有一个法线轴");
    let layer = if d[axis] > 0 { CHUNK_SIZE - 1 } else { 0 };
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    for a in 0..CHUNK_SIZE {
        for b in 0..CHUNK_SIZE {
            let mut local = [0i32; 3];
            (local[axis], local[u], local[v]) = (layer, a, b);
            let g = [0, 1, 2].map(|i| chunk[i] * CHUNK_SIZE + local[i]);
            let i = idx(g[0] as usize, g[1] as usize, g[2] as usize);
            if opaque[i] {
                continue;
            }
            let p = base.offset([g[0] + d[0], g[1] + d[1], g[2] + d[2]]);
            let out = if world.is_loaded(p.chunk()) {
                let l = world.light(p);
                if sky {
                    l.sky
                } else {
                    l.block
                }
            } else if sky && f == Face::PosY {
                15
            } else {
                0
            };
            let level = spread(out, sky, f == Face::PosY);
            if level > lv[i] {
                lv[i] = level;
                queue.push_back(i);
            }
        }
    }
}

pub(super) fn flood(lv: &mut [u8], opaque: &[bool], sky: bool, queue: &mut VecDeque<usize>) {
    while let Some(i) = queue.pop_front() {
        let (x, z, y) = (i % N, (i / N) % N, i / (N * N));
        for f in Face::ALL {
            let n = f.normal();
            let (nx, ny, nz) = (x as i32 + n[0], y as i32 + n[1], z as i32 + n[2]);
            if ![nx, ny, nz].iter().all(|v| (0..N as i32).contains(v)) {
                continue;
            }
            let j = idx(nx as usize, ny as usize, nz as usize);
            let v = spread(lv[i], sky, f == Face::NegY);
            if !opaque[j] && v > lv[j] {
                lv[j] = v;
                queue.push_back(j);
            }
        }
    }
}
