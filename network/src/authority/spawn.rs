//! 在已授权、已挂载的地形中复核出生点。世界元数据存的是脚下方块坐标。

use super::{state::AuthorityState, TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_coord::Coord;
use mw_session::PlayerId;
use mw_world::{
    in_horizontal_bounds, in_horizontal_bounds_f64, Aabb, BlockPos, BlockRegistry, ChunkPos,
    Registry, AIR,
};
use std::sync::LazyLock;

// 存档只记录名称与编号，服务端重建的只读表把非空气方块一律视为实心。
// 用地形注册表按名称复核，液体、装饰草及未知碰撞形状不能充当出生地面。
static GROUND: LazyLock<Result<Registry, String>> = LazyLock::new(|| {
    let mut registry = Registry::new();
    mw_worldgen::Palette::register(&mut registry)?;
    Ok(registry)
});

/// 世界元数据里的出生点能不能用。
fn usable(p: [i64; 3]) -> bool {
    let near = |v: i64| v.unsigned_abs() < 8_000_000;
    near(p[1]) && in_horizontal_bounds(p[0], p[2])
}

/// 授权块要不要参与找地面。
fn searchable(pos: ChunkPos) -> bool {
    let near = |v: Coord| v.unsigned_abs() < 500_000;
    let origin = pos.origin();
    near(pos.y) && in_horizontal_bounds_f64(origin.x as f64, origin.z as f64)
}

/// 玩家入场或换维后的落点：优先回到上次下线或离开该维度的位置，其次是该维度的出生点，
/// 再次是授权块里的安全地面。与单机的落点规则一致。
pub(super) fn landing_feet(st: &AuthorityState, ticket: &[u8; 32]) -> Result<[f64; 3]> {
    if let Some((player, _)) = st.grants.authorize_any(ticket) {
        let remembered = st.players.remembered(player, st.route.cur_dim.as_str());
        if let Some(feet) = remembered {
            if super::presence::clear(st, ticket, feet, feet) {
                return Ok(feet);
            }
        }
    }
    let at = find_spawn(st, ticket)?;
    Ok([at.x as f64 + 0.5, at.y as f64, at.z as f64 + 0.5])
}

/// 落点查找只看已驻留的区块：区域模式下先把记住的位置和出生点所在的块补载进来。
pub(super) fn prepare_landing(st: &mut AuthorityState, ticket: &[u8; 32]) {
    let Some((player, _)) = st.grants.authorize_any(ticket) else {
        return;
    };
    if st
        .players
        .remembered(player, st.route.cur_dim.as_str())
        .is_none()
    {
        // 失败就按原样往下走，落点查找会给出拒绝原因。
        let _ = super::voyage::seed_spawn(st);
    }
    // 站在区块边上时身体压着几列，少载一列落点核对就不过。
    let mut chunks = std::collections::BTreeSet::new();
    if let Some(p) = st.players.remembered(player, st.route.cur_dim.as_str()) {
        if st.grants.approach(player, p) && !st.presence.has_lease(player) {
            st.note_approach(player);
        }
        chunks.extend(super::presence::body_chunks(p));
    }
    if let Some([x, y, z]) = st.spawn_point().filter(|p| usable(*p)) {
        // 头一次进额外维度：落脚处可能离玩家原来的位置很远，兴趣范围先挪过去。
        let first = chunks.is_empty() && !st.route.cur_dim.is_main();
        if first
            && st.grants.approach(player, [x as f64, y as f64, z as f64])
            && !st.presence.has_lease(player)
        {
            st.note_approach(player);
        }
        for dy in [-1, 0, 2] {
            chunks.insert(
                BlockPos::new(x as Coord, (y as Coord).saturating_add(dy), z as Coord).chunk(),
            );
        }
    }
    for chunk in chunks {
        if st.grants.authorize(ticket, chunk).is_some() {
            let _ = st.ensure_resident(chunk);
        }
    }
    let remembered = st.players.remembered(player, st.route.cur_dim.as_str());
    let remembered_clear = remembered.is_some_and(|p| super::presence::clear(st, ticket, p, p))
        || saved_low_clear(st, ticket, player);
    if !remembered_clear {
        if let Some([x, y, z]) = st.spawn_point().filter(|p| usable(*p)) {
            if find_spawn(st, ticket).is_err() {
                recover_spawn_column(st, ticket, player, [x, y, z]);
            }
        }
    }
}

/// 与 `presence::persist::resolve_restore` 对齐：同维度、无附着且已保存脚底位置
/// 能按潜行或匍匐体高放下时，跳过出生列恢复以免挪走原视距窗口。
fn saved_low_clear(st: &AuthorityState, ticket: &[u8; 32], player: PlayerId) -> bool {
    st.decks
        .saved_players
        .get(&player)
        .filter(|s| s.dim == st.route.cur_dim.as_str() && s.aboard.is_none())
        .is_some_and(|s| {
            let low = |h| super::presence::motion::clear_with_height(st, ticket, s.feet, s.feet, h);
            low(super::presence::motion::CROUCH_HEIGHT)
                || low(super::presence::motion::PRONE_HEIGHT)
        })
}

/// 既有存档的出生点高度若与实际地形错位，只在开放/区域授权允许时沿出生列垂向寻找安全落点。
fn recover_spawn_column(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    [x, y, z]: [i64; 3],
) {
    if !st.grants.approach(player, [x as f64, y as f64, z as f64]) {
        return;
    }
    if !st.presence.has_lease(player) {
        st.note_approach(player);
    }
    let col = BlockPos::new(x as Coord, y as Coord, z as Coord).chunk();
    let mut ys: Vec<Coord> = (0..=16).collect();
    ys.sort_by_key(|cy| cy.abs_diff(col.y));
    for cy in ys {
        if st
            .grants
            .approach(player, [x as f64, (cy * 16) as f64, z as f64])
            && !st.presence.has_lease(player)
        {
            st.note_approach(player);
        }
        for chunk in [
            ChunkPos::new(col.x, cy, col.z),
            ChunkPos::new(col.x, cy + 1, col.z),
        ] {
            if st.grants.authorize(ticket, chunk).is_some() {
                let _ = st.ensure_resident(chunk);
            }
        }
        if let Ok(found) = find_spawn(st, ticket) {
            let feet = standing(found);
            if st.grants.approach(player, feet) && !st.presence.has_lease(player) {
                st.note_approach(player);
            }
            let mut ensure_chunks = super::presence::body_chunks(feet);
            ensure_chunks.insert(found.offset([0, -1, 0]).chunk());
            for chunk in ensure_chunks {
                if st.grants.authorize(ticket, chunk).is_some() {
                    let _ = st.ensure_resident(chunk);
                }
            }
            return;
        }
    }
}

/// 脚下方块正上方的格子中心。
pub(super) fn standing(at: BlockPos) -> [f64; 3] {
    [at.x as f64 + 0.5, at.y as f64, at.z as f64 + 0.5]
}

/// 主维度的世界出生点，在主维度里调用。人还在别处，先把兴趣范围挪过去、载入那几块才查得出来。
pub(super) fn main_spawn(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
) -> Result<[f64; 3]> {
    if let Some([x, y, z]) = st.spawn_point().filter(|p| usable(*p)) {
        st.grants.approach(player, [x as f64, y as f64, z as f64]);
        for dy in [-1, 0, 2] {
            let cell = BlockPos::new(x as Coord, y as Coord + dy, z as Coord);
            let _ = st.ensure_resident(cell.chunk());
        }
    }
    Ok(standing(find_spawn(st, ticket)?))
}

pub(super) fn find_spawn(st: &AuthorityState, ticket: &[u8; 32]) -> Result<BlockPos> {
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?;
    let ground = GROUND
        .as_ref()
        .map_err(|e| anyhow::anyhow!("spawn palette: {e}"))?;
    let allowed = |p: BlockPos| {
        st.grants.authorize(ticket, p.chunk())?;
        Some(terrain.chunks.get(&p.chunk())?.get(p.local()))
    };
    let is_ground = |id: mw_world::BlockId| {
        let name = st.catalog.block_names.get(id.0 as usize);
        match name.and_then(|n| ground.lookup(n)) {
            Some(known) => ground.is_solid(known) && !ground.is_liquid(known),
            // 内容包的方块（厂房地板、外壳）不在地形表里：按服务端的整格碰撞认。
            None => st.catalog.block_table.collision_boxes(id) == [Aabb::FULL],
        }
    };
    let skip = |c: &mw_world::Chunk| c.uniform().is_some_and(|id| id == AIR || !is_ground(id));
    let safe = |floor: BlockPos| {
        allowed(floor).is_some_and(is_ground)
            // 脚泡在一格深的静水里也站得住，头要露在外面。
            && allowed(floor.offset([0, 1, 0])).is_some_and(|id| {
                id == AIR
                    || st
                        .catalog
                        .block_names
                        .get(id.0 as usize)
                        .is_some_and(|n| n == "base:water")
            })
            && allowed(floor.offset([0, 2, 0])) == Some(AIR)
    };
    if let Some([x, y, z]) = st.spawn_point().filter(|p| usable(*p)) {
        let at = BlockPos::new(x as Coord, y as Coord, z as Coord);
        // 生成器选出的出生点记的是脚所在的空格，地面在它下面一格；手工存档记的是地面本身。
        if let Some(floor) = [at, at.offset([0, -1, 0])].into_iter().find(|f| safe(*f)) {
            return Ok(floor.offset([0, 1, 0]));
        }
        // 优先在已驻留且已授权的出生列里寻找最近安全地面，避免错位存档落到远处。
        let spawn_col = at.chunk();
        let mut best_col = None;
        for (&pos, chunk) in &terrain.chunks {
            if pos.x != spawn_col.x
                || pos.z != spawn_col.z
                || st.grants.authorize(ticket, pos).is_none()
                || !searchable(pos)
                || skip(chunk)
            {
                continue;
            }
            for (local, id) in chunk.iter() {
                if id == AIR {
                    continue;
                }
                let floor = pos
                    .origin()
                    .offset([local.x.into(), local.y.into(), local.z.into()]);
                let rank = (
                    floor.x != x || floor.z != z,
                    floor.x.abs_diff(x) + floor.z.abs_diff(z),
                    floor.y.abs_diff(y),
                    -floor.y,
                    floor,
                );
                if best_col.is_none_or(|prev| rank < prev) && safe(floor) {
                    best_col = Some(rank);
                }
            }
        }
        if let Some((_, _, _, _, floor)) = best_col {
            return Ok(floor.offset([0, 1, 0]));
        }
    }
    // 只从开服时已挂载的授权块选地面，绝不为未授权出生请求生成地形。
    let mut best = None;
    for pos in st.grants.positions() {
        if st.grants.authorize(ticket, pos).is_none() || !searchable(pos) {
            continue;
        }
        let Some(chunk) = terrain.chunks.get(&pos) else {
            continue;
        };
        if skip(chunk) {
            continue;
        }
        for (local, id) in chunk.iter() {
            if id == AIR {
                continue;
            }
            let floor = pos
                .origin()
                .offset([local.x.into(), local.y.into(), local.z.into()]);
            let rank = (
                floor.x.unsigned_abs() + floor.z.unsigned_abs(),
                -floor.y,
                floor,
            );
            if best.is_none_or(|prev| rank < prev) && safe(floor) {
                best = Some(rank);
            }
        }
    }
    let (_, _, floor) = best.context("no authorized spawn with ground and headroom")?;
    Ok(floor.offset([0, 1, 0]))
}

#[cfg(test)]
mod boundary_tests;
#[cfg(test)]
mod tests;
