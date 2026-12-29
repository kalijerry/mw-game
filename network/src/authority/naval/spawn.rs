//! 从玩家实际航向寻找已加载的开阔水面，用车队接口部署敌舰。
mod blueprint;

use crate::authority::decks::Land;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_enemy_ship::Profile;
use mw_fleet::{Heading, Kit, SpaceKey, Stop};
use mw_session::PlayerId;
use mw_world::{coord, BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, Coord, AIR};
use std::collections::BTreeSet;

const WATER: &str = "base:water";
/// 船底在水面下三格。四格水深给船底预留一格。
const KEEL: i32 = -2;
const DEPTH: Coord = 4;
const HEADROOM: Coord = 5;
const MARGIN: i32 = 3;

fn cell([x, y, z]: [f64; 3]) -> BlockPos {
    BlockPos::new(x.floor() as Coord, y.floor() as Coord, z.floor() as Coord)
}

/// 核心可在水面上四格以内。找的是静水，脚下至少还有一格水。
pub(super) fn waterborne(st: &AuthorityState, center: [f64; 3]) -> bool {
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    let source = |id: BlockId| {
        st.catalog
            .block_names
            .get(id.0 as usize)
            .is_some_and(|name| name == WATER)
    };
    surface(&Land(terrain), cell(center), source).is_some()
}

fn surface(land: &Land<'_>, core: BlockPos, source: impl Fn(BlockId) -> bool) -> Option<BlockPos> {
    (-5..=0).rev().map(|dy| core.offset([0, dy, 0])).find(|&p| {
        land.block(p).is_some_and(&source)
            && land.block(p.offset([0, -1, 0])).is_some_and(&source)
            && land.block(p.offset([0, 1, 0])) == Some(AIR)
    })
}

/// 成功返回新车队空间。调用方把遭遇记录和载具变化写入同一次交接。
pub(super) fn deploy(
    st: &mut AuthorityState,
    center: [f64; 3],
    facing: [f64; 2],
    profile: Profile,
    player: PlayerId,
) -> Result<Option<SpaceKey>> {
    let blocks = st.deck_blocks()?;
    let Some(water) = blocks.lookup(WATER) else {
        return Ok(None);
    };
    let design = blueprint::Design::of(profile.skill);
    let Some(kit) = design.kit(&*blocks) else {
        return Ok(None);
    };
    let (_, terrain) = st
        .dim
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("missing terrain snapshot")?;
    let land = Land(terrain);
    let Some(surface) = surface(&land, cell(center), |id| id == water) else {
        return Ok(None);
    };
    let [dx, dz] = Heading::toward(facing[0] as f32, facing[1] as f32).way();
    let grants = &st.grants;
    let claims = &st.packs.claims;
    let may_build = |chunk: ChunkPos| {
        grants.can_edit_player(player, chunk)
            && grants.everyone_owns(chunk)
            && claims
                .as_ref()
                .is_none_or(|c| c.owner_at(chunk.origin()).is_none())
    };
    let decks = &mut st.dim.decks;
    for range in [design.range, design.range + 12, design.range + 24] {
        for across in [0, -12, 12, -24, 24] {
            let x = dx * range - dz * across;
            let z = dz * range + dx * across;
            let core = surface.offset([x, KEEL, z]);
            // 用右舷对敌，给转舵留足提前量。近距离迎头全速接近会在第一轮装填时相撞。
            let heading = Heading::toward(-z as f32, x as f32);
            let [hx, hz] = heading.way();
            let tail = design.tail();
            let at = core.offset([-hx * tail, 0, -hz * tail]);
            if !open_water(&land, &kit, (at, heading), water, may_build) {
                continue;
            }
            decks.ready(&st.catalog.block_names)?;
            let (yard, spaces) = decks.parts().context("fleet missing")?;
            let free = |id| id == AIR || id == water;
            match yard
                .fleet
                .deploy(&land, spaces, &yard.catalog, &kit, (at, heading), &free)
            {
                Ok(key) => return Ok(Some(key)),
                Err(Stop::Crowded) => continue,
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(None)
}

fn open_water(
    land: &Land<'_>,
    kit: &Kit,
    (at, heading): (BlockPos, Heading),
    water: BlockId,
    may_build: impl Fn(ChunkPos) -> bool,
) -> bool {
    let top = at.y - coord(KEEL);
    if land.block(BlockPos::new(at.x, top, at.z)) != Some(water) {
        return false;
    }

    let mut lo = [Coord::MAX; 3];
    let mut hi = [Coord::MIN; 3];
    let mut occupied = BTreeSet::new();
    for p in kit.footprint(at, heading) {
        for (axis, value) in [p.x, p.y, p.z].into_iter().enumerate() {
            lo[axis] = lo[axis].min(value);
            hi[axis] = hi[axis].max(value);
        }
        occupied.insert(p.chunk());
    }
    if !occupied.into_iter().all(may_build) {
        return false;
    }

    // 车队在周围区块没有加载时会冻结。连部署外形附近的区块一起核对。
    let first = BlockPos::new(lo[0], lo[1], lo[2])
        .offset([-MARGIN; 3])
        .chunk();
    let last = BlockPos::new(hi[0], hi[1], hi[2])
        .offset([MARGIN; 3])
        .chunk();
    let loaded = (first.x..=last.x).all(|x| {
        (first.y..=last.y)
            .all(|y| (first.z..=last.z).all(|z| land.chunk_ref(ChunkPos::new(x, y, z)).is_some()))
    });
    loaded
        && (lo[0]..=hi[0]).all(|x| {
            (lo[2]..=hi[2]).all(|z| {
                let block = |y| land.block(BlockPos::new(x, y, z));
                (top + 1 - DEPTH..=top).all(|y| block(y) == Some(water))
                    && (top + 1..=top + HEADROOM).all(|y| block(y) == Some(AIR))
            })
        })
}
