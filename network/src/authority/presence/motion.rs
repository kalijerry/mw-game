//! 玩家在主世界中的连续碰撞检查与视野格判定；速度预算见 `budget`。
pub(super) use super::budget::Budget;
use super::AuthorityState;
use super::PlayerPose;
use crate::authority::block_table::WalkBoxes;
use crate::authority::{TerrainSnapshot, TERRAIN_ID};
use mw_coord::Coord;
use mw_player::Posture;
use mw_session::PlayerId;
use mw_world::{Aabb, BlockAccess, BlockId, BlockPos, Chunk, ChunkPos};
use std::collections::BTreeMap;

/// 一次连续碰撞检查的最长线段；更长的拆开查，避免扫过整个大长方体。
const SEGMENT: f64 = 8.;
/// 站立时的身体碰撞高度（格）。
pub(super) const STAND_HEIGHT: f64 = 1.7999;
/// 潜行时的身体碰撞高度（格）。
pub(in crate::authority) const CROUCH_HEIGHT: f64 = 1.4999;
/// 匍匐和放平游泳时的身体碰撞高度（格）。
pub(in crate::authority) const PRONE_HEIGHT: f64 = 0.5999;
/// 身体水平半宽：客户端 `f64::from(0.3_f32) - EPS`（0.29990001）再留出协议 `1/65536` 格量化半格误差（7.63e-6）。
const HALF_WIDTH: f64 = 0.29988;

fn body_bounds(height: f64) -> ([f64; 3], [f64; 3]) {
    (
        [-HALF_WIDTH, 0.0001, -HALF_WIDTH],
        [HALF_WIDTH, height, HALF_WIDTH],
    )
}

/// 上报的姿态。
pub(in crate::authority) fn posture(pose: &PlayerPose) -> Posture {
    Posture::of(pose.crouching, pose.prone)
}

/// 这个姿态按多高核对碰撞。
pub(super) fn body_height(pose: &PlayerPose) -> f64 {
    match posture(pose) {
        Posture::Prone => PRONE_HEIGHT,
        Posture::Crouching => CROUCH_HEIGHT,
        Posture::Standing => STAND_HEIGHT,
    }
}

/// 这个姿态的眼睛离脚底多高。
pub(in crate::authority) fn eye_height(pose: &PlayerPose) -> f64 {
    f64::from(posture(pose).eye_height())
}

pub(in crate::authority) fn chunk<F: Into<f64>>(feet: [F; 3]) -> ChunkPos {
    let [x, y, z] = feet.map(|x| x.into().floor() as Coord);
    BlockPos::new(x, y, z).chunk()
}

/// 位置有限且水平方向在世界范围里。
pub(super) fn in_world(feet: [f64; 3]) -> bool {
    feet[1].is_finite() && mw_world::in_horizontal_bounds_f64(feet[0], feet[2])
}

pub(super) fn in_view(a: ChunkPos, b: ChunkPos) -> bool {
    a.x.abs_diff(b.x) <= 8 && a.y.abs_diff(b.y) <= 4 && a.z.abs_diff(b.z) <= 8
}

/// 只读地形区块视图：邻格只用于判断连接臂，未加载区块返回 `None`，不触发额外授权。
pub(in crate::authority) struct TerrainView<'a>(
    pub(in crate::authority) &'a BTreeMap<ChunkPos, Chunk>,
);

impl BlockAccess for TerrainView<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.0.get(&pos.chunk()).map(|c| c.get(pos.local()))
    }
}

/// 在主世界里移动是否可行，沿途区块须已载入并得到授权。
pub(in crate::authority) fn clear<F: Into<f64>>(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [F; 3],
    to: [F; 3],
) -> bool {
    let [from, to] = [from, to].map(|p| p.map(Into::into));
    clear_with_height(st, ticket, from, to, STAND_HEIGHT)
}

/// 按指定体高检查主世界移动是否可行，沿途区块须已载入并得到授权。
pub(in crate::authority) fn clear_with_height(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [f64; 3],
    to: [f64; 3],
    height: f64,
) -> bool {
    let may = |p| st.grants.authorize(ticket, p).is_some();
    clear_where(st, &may, from, to, height)
}

/// 玩家站在 `feet` 是否放得下身体；按玩家号核对区块，不需要票据。
pub(super) fn clear_for(st: &AuthorityState, player: PlayerId, feet: [f64; 3]) -> bool {
    let may = |p| st.grants.allowed(player, p);
    clear_where(st, &may, feet, feet, STAND_HEIGHT)
}

fn with_blocks(
    st: &AuthorityState,
    may: &dyn Fn(ChunkPos) -> bool,
    from: [f64; 3],
    to: [f64; 3],
    check: impl FnOnce(&mut Blocks<'_>) -> bool,
) -> bool {
    if !in_world(from) || !in_world(to) {
        return false;
    }
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    let view = TerrainView(&terrain.chunks);
    let mut last_chunk = None;
    check(&mut |p| {
        if last_chunk != Some(p.chunk()) {
            may(p.chunk()).then_some(())?;
            last_chunk = Some(p.chunk());
        }
        terrain.chunks.get(&p.chunk())?;
        Some(st.catalog.block_table.walk_boxes(&view, p))
    })
}

fn clear_where(
    st: &AuthorityState,
    may: &dyn Fn(ChunkPos) -> bool,
    from: [f64; 3],
    to: [f64; 3],
    height: f64,
) -> bool {
    with_blocks(st, may, from, to, |blocks| {
        path_clear_with_height(blocks, from, to, height)
    })
}

/// 检查短线段从 `from` 到 `to` 沿途区块已载入且已授权，且不新碰 `from` 尚未压住的实心盒。
pub(super) fn no_new_overlap(
    st: &AuthorityState,
    ticket: &[u8; 32],
    from: [f64; 3],
    to: [f64; 3],
    height: f64,
) -> bool {
    let may = |p| st.grants.authorize(ticket, p).is_some();
    with_blocks(st, &may, from, to, |blocks| {
        segment_ok(blocks, from, to, height, Some(from))
    })
}

/// 沿 `from` 到 `to` 走过的格子里有什么：阻挡身体的盒子，`None` 表示这一格不许进。
pub(super) type Blocks<'f> = dyn FnMut(BlockPos) -> Option<WalkBoxes> + 'f;

/// 按指定体高检查给定方块中从 `from` 到 `to` 是否可行。
pub(super) fn path_clear_with_height(
    blocks: &mut Blocks<'_>,
    from: [f64; 3],
    to: [f64; 3],
    height: f64,
) -> bool {
    let longest = (0..3).fold(0f64, |m, i| m.max((to[i] - from[i]).abs()));
    let parts = (longest / SEGMENT).ceil().max(1.) as u32;
    let at = |k: u32| {
        if k == parts {
            to
        } else {
            std::array::from_fn(|i| from[i] + (to[i] - from[i]) * (f64::from(k) / f64::from(parts)))
        }
    };
    (0..parts).all(|k| clear_step(blocks, at(k), at(k + 1), height))
}

/// 一段移动：直线通畅，或照身体的走法先竖直后水平、先水平后竖直通畅。直线会擦过台阶棱和墙角，
/// 直角路线的每一段都查过碰撞，放行它们不会让人穿墙。
fn clear_step(blocks: &mut Blocks<'_>, from: [f64; 3], to: [f64; 3], height: f64) -> bool {
    if straight(blocks, from, to, height) {
        return true;
    }
    let level = |y: f64| {
        [
            [from[0], y, from[2]],
            [to[0], y, from[2]],
            [from[0], y, to[2]],
            [to[0], y, to[2]],
        ]
    };
    let (low, high) = (level(from[1]), level(to[1]));
    let routes: [Vec<[f64; 3]>; 6] = [
        vec![high[0]],
        vec![low[3]],
        vec![high[0], high[1]],
        vec![high[0], high[2]],
        vec![low[1], low[3]],
        vec![low[2], low[3]],
    ];
    routes.into_iter().any(|corners| {
        let mut at = from;
        corners.iter().chain([&to]).all(|&next| {
            let open = straight(blocks, at, next, height);
            at = next;
            open
        })
    })
}

/// 沿移动线段做连续碰撞检查，防止低频上报时穿墙或跨越未授权区块。
/// 以脚底中心作为点，将每个障碍格按身体半径与身高向外扩展。
fn straight(blocks: &mut Blocks<'_>, from: [f64; 3], to: [f64; 3], height: f64) -> bool {
    segment_ok(blocks, from, to, height, None)
}

fn segment_ok(
    blocks: &mut Blocks<'_>,
    from: [f64; 3],
    to: [f64; 3],
    height: f64,
    ignore_at: Option<[f64; 3]>,
) -> bool {
    let (lo, hi) = body_bounds(height);
    let span = |i: usize| {
        (from[i].min(to[i]) + lo[i]).floor() as Coord
            ..=(from[i].max(to[i]) + hi[i]).floor() as Coord
    };
    for x in span(0) {
        for y in span(1) {
            for z in span(2) {
                let p = BlockPos::new(x, y, z);
                // 整格扫过的区间决定要不要授权与载入，实际阻挡按方块的碰撞盒判。
                if !sweeps(from, to, [x, y, z], Aabb::FULL, lo, hi) {
                    continue;
                }
                let Some(boxes) = blocks(p) else {
                    return false;
                };
                if boxes.as_slice().iter().any(|&b| {
                    sweeps(from, to, [x, y, z], b, lo, hi)
                        && !ignore_at.is_some_and(|at| sweeps(at, at, [x, y, z], b, lo, hi))
                }) {
                    return false;
                }
            }
        }
    }
    true
}

/// 身体（相对脚底 `lo..hi`）沿线段移动时是否扫过 `cell` 格内的盒子 `b`。
fn sweeps(
    from: [f64; 3],
    to: [f64; 3],
    cell: [Coord; 3],
    b: Aabb,
    lo: [f64; 3],
    hi: [f64; 3],
) -> bool {
    let mut enter = 0f64;
    let mut exit = 1f64;
    for i in 0..3 {
        let min = cell[i] as f64 + f64::from(b.min[i]) / 32.;
        let max = cell[i] as f64 + f64::from(b.max[i]) / 32.;
        let delta = to[i] - from[i];
        if delta == 0. {
            if from[i] + hi[i] <= min || from[i] + lo[i] >= max {
                return false;
            }
            continue;
        }
        let a = (min - hi[i] - from[i]) / delta;
        let c = (max - lo[i] - from[i]) / delta;
        enter = enter.max(a.min(c));
        exit = exit.min(a.max(c));
    }
    enter <= exit
}
