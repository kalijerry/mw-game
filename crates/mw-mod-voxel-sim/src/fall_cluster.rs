//! 重力方块的环境重力方向解析、列级悬空判定与有界悬空子簇切分。
//!
//! 沙与砂砾没有水平抗剪强度：一格是否悬空仅取决于它所在重力列最底端重力方块
//! 沿重力方向的下一格是否为空气或液体；聚类只在真正悬空的格子之间按 6 邻接扩张，
//! 并同步约束单簇格数、单轴跨度与包围盒体积，超限时切分为多个合法有界子簇。

use crate::cells::{arr, Cells, Pos};
use crate::fall::{key, pos_of, Key};
use mw_world::{BlockId, BlockPos, Coord, Face, AIR};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 默认环境重力向量（主世界 `-Y`，格/秒²，与 `mw_physics::DEFAULT_BASE_GRAVITY` 一致）。
pub const DEFAULT_GRAVITY: [f64; 3] = [0.0, -20.0, 0.0];

/// 环境重力模长低于此阈值（格/秒²）视作零重力，不触发重力方块下落。
pub const MIN_GRAVITY: f64 = 0.05;

/// 单个待移交悬空连通簇的格子数上限（与车队单簇上限 `mw_fleet::LOOSE_CELLS` 对齐）。
pub const MAX_CLUSTER_CELLS: usize = 4096;

/// 单个待移交悬空连通簇的任一轴最大跨度（与刚体单边上限 `mw_vehicle::LONGEST` 对齐）。
pub const MAX_CLUSTER_SPAN: i64 = 192;

/// 单个待移交悬空连通簇的包围盒体积上限（与刚体包围盒上限 `mw_vehicle::ROOMIEST` 对齐）。
pub const MAX_CLUSTER_VOLUME: i64 = 1 << 21;

/// 列级支撑向下穿透查找的最大步数，避免异常长列无界扫描。
const MAX_COLUMN_SCAN: usize = 4096;

/// 按位规范化保存的环境重力向量，使 `FallQueue` / `PhysicsState` 保持 `Eq`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GravityVec([u64; 3]);

impl Default for GravityVec {
    fn default() -> Self {
        Self::from_vec(DEFAULT_GRAVITY)
    }
}

impl GravityVec {
    /// 规范化构造：非有限值统一归零（视为零重力），`-0.0` 归为 `+0.0`。
    pub(crate) fn from_vec(g: [f64; 3]) -> Self {
        if !g.iter().all(|v| v.is_finite()) {
            return Self([0.0f64.to_bits(); 3]);
        }
        Self(g.map(|v| {
            if v == 0.0 {
                0.0f64.to_bits()
            } else {
                v.to_bits()
            }
        }))
    }

    pub(crate) fn as_vec(self) -> [f64; 3] {
        self.0.map(f64::from_bits)
    }

    /// 按主导轴解析当前体素下落步进方向；`|g| < MIN_GRAVITY` 时返回 `None`。
    pub(crate) fn fall_dir(self) -> Option<[i32; 3]> {
        let [gx, gy, gz] = self.as_vec();
        let mag_sq = gx * gx + gy * gy + gz * gz;
        if !mag_sq.is_finite() || mag_sq < MIN_GRAVITY * MIN_GRAVITY {
            return None;
        }
        let (ax, ay, az) = (gx.abs(), gy.abs(), gz.abs());
        if ay >= ax && ay >= az {
            Some(if gy <= 0.0 { [0, -1, 0] } else { [0, 1, 0] })
        } else if ax >= az {
            Some(if gx <= 0.0 { [-1, 0, 0] } else { [1, 0, 0] })
        } else {
            Some(if gz <= 0.0 { [0, 0, -1] } else { [0, 0, 1] })
        }
    }
}

/// 给定下落步进方向，返回其反方向（上游支撑被移除时受影响的邻面）。
pub(crate) fn up_face(down: [i32; 3]) -> Face {
    match down {
        [0, -1, 0] => Face::PosY,
        [0, 1, 0] => Face::NegY,
        [1, 0, 0] => Face::NegX,
        [-1, 0, 0] => Face::PosX,
        [0, 0, 1] => Face::NegZ,
        [0, 0, -1] => Face::PosZ,
        _ => Face::PosY,
    }
}

/// 沿 `down` 方向的下游优先排序键：值越小越靠近下游（越先处理）。
pub(crate) fn downstream_order(k: Key, down: [i32; 3]) -> (i128, Key) {
    let p = pos_of(k);
    let dot = i128::from(p[0]) * i128::from(down[0])
        + i128::from(p[1]) * i128::from(down[1])
        + i128::from(p[2]) * i128::from(down[2]);
    (-dot, k)
}

/// 一次有界悬空子簇收集结果。
pub(crate) struct CollectedCluster {
    /// 合法有界、6 邻接连通的悬空重力方块列表（按坐标升序）。
    pub(crate) cells: Vec<(Pos, BlockId)>,
    /// 与本子簇相邻、同样悬空但因达到上限而暂未纳入的悬空邻居格，留待继续切分。
    pub(crate) overflow: Vec<Key>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ClusterBounds {
    lo: [Coord; 3],
    hi: [Coord; 3],
}

impl ClusterBounds {
    pub(crate) fn single(p: Pos) -> Self {
        Self { lo: p, hi: p }
    }

    /// 包围盒向外多看一格（承重搜索还读取相邻的锚点与空格）。
    pub(crate) fn touches_chunk(&self, chunk: Pos) -> bool {
        (0..3).all(|i| {
            let size = mw_world::coord(mw_world::CHUNK_SIZE);
            let lo = self.lo[i].saturating_sub(1).div_euclid(size);
            let hi = self.hi[i].saturating_add(1).div_euclid(size);
            (lo..=hi).contains(&chunk[i])
        })
    }

    pub(crate) fn try_extend(&mut self, p: Pos) -> bool {
        let lo = [0, 1, 2].map(|i| self.lo[i].min(p[i]));
        let hi = [0, 1, 2].map(|i| self.hi[i].max(p[i]));
        let mut vol: i64 = 1;
        for i in 0..3 {
            let Some(diff) = hi[i].checked_sub(lo[i]) else {
                return false;
            };
            let Some(span) = diff.checked_add(1) else {
                return false;
            };
            if span > MAX_CLUSTER_SPAN {
                return false;
            }
            let Some(next_vol) = vol.checked_mul(span) else {
                return false;
            };
            if next_vol > MAX_CLUSTER_VOLUME {
                return false;
            }
            vol = next_vol;
        }
        self.lo = lo;
        self.hi = hi;
        true
    }
}

/// 判定重力方块 `pos` 所在重力列是否悬空：沿 `down` 穿过连续重力方块，
/// 仅当底端格的下一格为空气或液体（或已进入 `handed` 即将离场）时返回 `true`。
/// 结果按格记忆化到 `cache`，避免在大型沙漠/沙坡上重复扫描同一列。
pub(crate) fn is_column_floating(
    cells: &Cells,
    pos: BlockPos,
    down: [i32; 3],
    handed: &BTreeSet<Key>,
    grid_only: &BTreeSet<Key>,
    cache: &mut BTreeMap<Key, bool>,
) -> bool {
    let reg = cells.reg();
    let mut path = Vec::new();
    let mut cur = pos;
    let floating = loop {
        let k = key(cur);
        if let Some(&cached) = cache.get(&k) {
            break cached;
        }
        if handed.contains(&k) {
            break true;
        }
        if grid_only.contains(&k)
            || cells
                .block(cur)
                .and_then(|b| cells.water_contact_product(b))
                .is_some()
            || path.len() >= MAX_COLUMN_SCAN
        {
            break false;
        }
        path.push(k);
        let next = cur.offset(down);
        let Some(under) = cells.block(next) else {
            break false;
        };
        if under == AIR || reg.is_liquid(under) {
            break true;
        }
        if reg.def(under).is_some_and(|d| d.falling) {
            cur = next;
            continue;
        }
        // 非空气、非液体、非重力方块（整格实心或非整格方块）：
        // 整格实心直接托住；非整格方块由底端格先走 `broke` 碎裂，上方暂不提前抬走。
        break false;
    };
    for k in path {
        cache.insert(k, floating);
    }
    floating
}

/// 从 `start` 出发，仅在列级悬空的重力方块之间按 6 邻接收集一个合法有界子簇。
///
/// 若整片悬空区域超过格数、单轴跨度或包围盒体积上限，则在边界处截断为合法子簇，
/// 并通过 `overflow` 返回尚未纳入的相邻悬空格以便继续切分，绝不退回逐格离散下落。
pub(crate) fn collect_floating_cluster(
    cells: &Cells,
    start: BlockPos,
    down: [i32; 3],
    handed: &BTreeSet<Key>,
    grid_only: &BTreeSet<Key>,
) -> Option<CollectedCluster> {
    let reg = cells.reg();
    let start_key = key(start);
    if handed.contains(&start_key) || grid_only.contains(&start_key) {
        return None;
    }
    let start_block = cells
        .block(start)
        .filter(|&b| reg.def(b).is_some_and(|d| d.falling))?;
    let mut cache = BTreeMap::new();
    if !is_column_floating(cells, start, down, handed, grid_only, &mut cache) {
        return None;
    }

    let start_pos = arr(start);
    let mut bounds = ClusterBounds::single(start_pos);
    let mut in_cluster = BTreeSet::from([start_key]);
    let mut queue = VecDeque::from([start]);
    let mut out = vec![(start_pos, start_block)];
    let mut overflow = BTreeSet::new();

    while let Some(pos) = queue.pop_front() {
        for f in Face::ALL {
            let n = pos.neighbor(f);
            let nk = key(n);
            if in_cluster.contains(&nk) || handed.contains(&nk) || grid_only.contains(&nk) {
                continue;
            }
            let Some(block) = cells
                .block(n)
                .filter(|&b| reg.def(b).is_some_and(|d| d.falling))
            else {
                continue;
            };
            if !is_column_floating(cells, n, down, handed, grid_only, &mut cache) {
                continue;
            }
            let np = arr(n);
            if out.len() < MAX_CLUSTER_CELLS && bounds.try_extend(np) {
                in_cluster.insert(nk);
                overflow.remove(&nk);
                out.push((np, block));
                queue.push_back(n);
            } else {
                overflow.insert(nk);
            }
        }
    }

    out.sort_unstable_by_key(|&(p, _)| p);
    Some(CollectedCluster {
        cells: out,
        overflow: overflow.into_iter().collect(),
    })
}
