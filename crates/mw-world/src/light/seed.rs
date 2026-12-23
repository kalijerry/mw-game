//! 光照泛洪的边界取光与队列传播。

use super::{idx, spread, N};
use crate::coords::{BlockPos, Face, LocalPos, CHUNK_SIZE};
use crate::world::World;
use std::collections::VecDeque;

/// 六个方向：(坐标轴, 正向)。轴 1 是竖直，负向是向下。
pub(super) const DIRS: [(usize, bool); 6] = [
    (0, true),
    (0, false),
    (1, true),
    (1, false),
    (2, true),
    (2, false),
];
/// 沿各轴走一格的下标差。
pub(super) const STRIDE: [usize; 3] = [1, N * N, N];

/// 下标对应的范围内坐标 `[x, y, z]`。
pub(super) fn coords(i: usize) -> [usize; 3] {
    [i % N, i / (N * N), (i / N) % N]
}

/// 已加载区块里与外部相邻的格子从外部取光。外部指范围之外，或范围内尚未加载的区块。
/// 外部区块已加载时读它保存的光照；未加载时只有上方视为开阔天空。
/// 只需检查朝向“外部”的区块面：与已加载邻区相邻的格子由泛洪覆盖。
#[allow(clippy::too_many_arguments)]
pub(super) fn seed_from_outside(
    world: &World,
    opaque: &[bool],
    filter: &[u8],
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
            seed_face(world, opaque, filter, lv, sky, base, [cx, cy, cz], f, queue);
        }
    }
}

/// 区块 `chunk`（范围内下标）朝 `f` 方向的一层格子，从面外取光。
#[allow(clippy::too_many_arguments)]
pub(super) fn seed_face(
    world: &World,
    opaque: &[bool],
    filter: &[u8],
    lv: &mut [u8],
    sky: bool,
    base: BlockPos,
    chunk: [i32; 3],
    f: Face,
    queue: &mut VecDeque<usize>,
) {
    // 整个面只读同一邻块。已加载但尚无光照记录时全黑，只有缺失的上邻块给满天光。
    let neighbor = base.chunk().offset(chunk).neighbor(f);
    let light = if world.is_loaded(neighbor) {
        let Some(rows) = world.light_chunk(neighbor) else {
            return;
        };
        Some(rows)
    } else if sky && f == Face::PosY {
        None
    } else {
        return;
    };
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
            let out = if let Some(rows) = light {
                local[axis] = CHUNK_SIZE - 1 - layer;
                let [x, y, z] = local.map(|v| v as u8);
                let value = rows[LocalPos::new(x, y, z).index()];
                if sky {
                    value >> 4
                } else {
                    value & 15
                }
            } else {
                15
            };
            let level = spread(out, sky, f == Face::PosY, filter[i]);
            if level > lv[i] {
                lv[i] = level;
                queue.push_back(i);
            }
        }
    }
}

/// 把队列里各格的光传开。`LAZY` 为真时只允许读写 `ready` 标出的区块：要走进别的区块时
/// 停下，把当前格放回队首，返回那个区块在范围内的下标，调用方载入后再次调用即可接着算。
pub(super) fn flood<const LAZY: bool>(
    lv: &mut [u8],
    opaque: &[bool],
    filter: &[u8],
    sky: bool,
    ready: &[bool; 27],
    queue: &mut VecDeque<usize>,
) -> Option<usize> {
    while let Some(i) = queue.pop_front() {
        let level = lv[i];
        // 亮度 1 传出去就是 0。
        if level <= 1 {
            continue;
        }
        let c = coords(i);
        if LAZY {
            if let Some(n) = missing_neighbor(c, ready) {
                queue.push_front(i);
                return Some(n);
            }
        }
        // 过滤只会减光。先看邻格是否已经达到无过滤时的上限。
        let normal = level - 1;
        let down = if sky && level == 15 { 15 } else { normal };
        for (axis, positive) in DIRS {
            if (positive && c[axis] == N - 1) || (!positive && c[axis] == 0) {
                continue;
            }
            let j = if positive {
                i + STRIDE[axis]
            } else {
                i - STRIDE[axis]
            };
            let cap = if axis == 1 && !positive { down } else { normal };
            if lv[j] >= cap {
                continue;
            }
            let v = cap.saturating_sub(filter[j]);
            if v > lv[j] && !opaque[j] {
                lv[j] = v;
                queue.push_back(j);
            }
        }
    }
    None
}

/// 坐标 `c` 所在区块在范围内的下标。
pub(super) fn chunk_of(c: [usize; 3]) -> usize {
    c[0] / 16 + c[2] / 16 * 3 + c[1] / 16 * 9
}

/// 与格子 `c` 相邻、在范围内但还没载入的区块，返回其中一个的下标。
pub(super) fn missing_neighbor(c: [usize; 3], ready: &[bool; 27]) -> Option<usize> {
    DIRS.into_iter().find_map(|(axis, positive)| {
        let v = c[axis];
        let mut next = c;
        next[axis] = match positive {
            true if v % 16 == 15 && v < N - 1 => v + 1,
            false if v % 16 == 0 && v > 0 => v - 1,
            _ => return None,
        };
        let n = chunk_of(next);
        (!ready[n]).then_some(n)
    })
}

#[test]
fn face_seeds_match_individual_world_queries() {
    use super::N3;
    use crate::{BlockAccess, Chunk, ChunkPos, CHUNK_VOLUME};

    let base = ChunkPos::new(-5, -2, 3);
    let chunk = [2, 0, 1];
    let cp = base.offset(chunk);
    let [ox, oy, oz] = chunk.map(|c| (c * CHUNK_SIZE) as usize);
    let opaque: Vec<_> = (0..N3).map(|i| i % 7 == 0).collect();
    let filter: Vec<_> = (0..N3).map(|i| (i % 5) as u8).collect();
    for f in Face::ALL {
        let neighbor = cp.neighbor(f);
        let check = |world: &World| {
            for sky in [true, false] {
                let mut got = vec![0; N3];
                let mut queue = VecDeque::new();
                seed_face(
                    world,
                    &opaque,
                    &filter,
                    &mut got,
                    sky,
                    base.origin(),
                    chunk,
                    f,
                    &mut queue,
                );
                // 逐格跨面查世界，独立核对相邻面坐标、通道和缺块规则。
                let mut expected = vec![0; N3];
                for cell in 0..CHUNK_VOLUME {
                    let LocalPos { x, y, z } = LocalPos::from_index(cell);
                    let p = cp
                        .origin()
                        .offset([x.into(), y.into(), z.into()])
                        .neighbor(f);
                    if p.chunk() != neighbor {
                        continue;
                    }
                    let i = idx(ox + x as usize, oy + y as usize, oz + z as usize);
                    if opaque[i] {
                        continue;
                    }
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
                    expected[i] = spread(out, sky, f == Face::PosY, filter[i]);
                }
                assert!(got == expected, "面 {f:?} 天光 {sky}");
                assert_eq!(queue.len(), expected.iter().filter(|&&v| v > 0).count());
            }
        };
        let mut world = World::new();
        world.insert_chunk(cp, Chunk::default());
        check(&world);
        world.insert_chunk(neighbor, Chunk::default());
        check(&world);
        let cells = std::array::from_fn(|i| {
            let LocalPos { x, y, z } = LocalPos::from_index(i);
            let sky = (x + 2 * y + 3 * z) & 15;
            let block = (5 * x + 3 * y + z) & 15;
            (sky << 4) | block
        });
        world.set_light_chunk(neighbor, Box::new(cells));
        check(&world);
    }
}
