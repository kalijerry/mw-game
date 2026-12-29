//! 敌舰的生成与清理：在临时空白世界里拼蓝图并交给车队下水，不破坏真实地形与水域。

use super::blueprints::{lookup, orient_block};
use super::{EnemyShip, EnemyShipSpec};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::bulk::ChunkEdits;
use anyhow::{anyhow, Context, Result};
use mw_coord::{coord, Coord};
use mw_enemy_ship::{Captain, Telegraph};
use mw_fleet::{Fleet, Heading, SpaceKey};
use mw_gun_deck::GunBlocks;
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, World, AIR, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};

fn block_id(st: &AuthorityState, name: &str) -> Result<BlockId> {
    let idx = st
        .catalog
        .block_names
        .iter()
        .position(|b| b == name)
        .with_context(|| format!("没有敌舰方块 {name}"))?;
    Ok(BlockId(idx as u32))
}

fn rotate_offset([x, y, z]: [i32; 3], heading: Heading) -> [i32; 3] {
    match heading {
        Heading::North => [x, y, z],
        Heading::East => [-z, y, x],
        Heading::South => [-x, y, -z],
        Heading::West => [z, y, -x],
    }
}

/// 在 `origin`（船体水面中心）下水一艘敌舰，返回载具编号。
pub(in crate::authority) fn spawn_enemy_ship(
    st: &mut AuthorityState,
    origin: [Coord; 3],
    spec: EnemyShipSpec,
    encounter_sector: Option<(Coord, Coord)>,
) -> Result<u32> {
    let bp = lookup(&spec.blueprint).ok_or_else(|| anyhow!("未知敌舰蓝图：{}", spec.blueprint))?;
    let heading = Heading::from_code(spec.heading).ok_or_else(|| anyhow!("无效船首朝向"))?;
    let profile = spec.resolve_profile(bp.default_profile())?;
    let tier = spec.tier.unwrap_or(bp.tier);
    let core_off = rotate_offset(bp.core, heading);
    let core = BlockPos::new(
        origin[0] + coord(core_off[0]),
        origin[1] + coord(core_off[1]),
        origin[2] + coord(core_off[2]),
    );

    let mut temp = World::new();
    let mut cells = Vec::with_capacity(bp.cells.len());
    let mut min_c = [Coord::MAX; 3];
    let mut max_c = [Coord::MIN; 3];
    for c in &bp.cells {
        let off = rotate_offset(c.offset, heading);
        let at = BlockPos::new(
            origin[0] + coord(off[0]),
            origin[1] + coord(off[1]),
            origin[2] + coord(off[2]),
        );
        let name = orient_block(c.block, heading.code());
        let id = block_id(st, &name)?;
        cells.push((at, id));
        for (i, v) in [at.x, at.y, at.z].into_iter().enumerate() {
            min_c[i] = min_c[i].min(v - 2);
            max_c[i] = max_c[i].max(v + 2);
        }
    }
    let chunk_of = |v: Coord| v.div_euclid(coord(CHUNK_SIZE));
    let mut real_chunks = BTreeSet::new();
    for cx in chunk_of(min_c[0])..=chunk_of(max_c[0]) {
        for cy in chunk_of(min_c[1])..=chunk_of(max_c[1]) {
            for cz in chunk_of(min_c[2])..=chunk_of(max_c[2]) {
                let cp = ChunkPos::new(cx, cy, cz);
                temp.insert_chunk(cp, Chunk::filled(AIR));
                real_chunks.insert(cp);
            }
        }
    }
    for (at, id) in cells {
        temp.set_block(at, id);
    }
    for &cp in &real_chunks {
        st.ensure_resident(cp)?;
    }
    st.dim.decks.ready(&st.catalog.block_names)?;
    let (yard, spaces) = st.decks.parts().context("fleet missing")?;
    let from = (core, yard.catalog.ahead(temp.block_or_air(core)));
    let (key, _moved) = Fleet::launch(
        &mut yard.fleet,
        &mut temp,
        spaces,
        &yard.catalog,
        from,
        &|_, _| false,
    )
    .map_err(|e| anyhow!("敌舰下水失败：{e}"))?;

    st.decks.enemies.ships.insert(
        key,
        EnemyShip {
            blueprint: bp.id.to_owned(),
            tier,
            encounter_sector,
            captain: Captain::new(spec.seed, profile),
            abandoned: false,
            telegraph: Telegraph::Stop,
            rudder: 0.0,
            ammo: bp.ammo,
            ring_shots: BTreeMap::new(),
            falls: Vec::new(),
            ammo_loaded: false,
            shots_hydrated: false,
        },
    );
    st.commit_decks(None, &ChunkEdits::new(), Vec::new())?;
    let blocks = st.deck_blocks()?;
    if let Some(parts) = GunBlocks::read(&*blocks) {
        let mut guns = std::mem::take(&mut st.decks.guns);
        guns.sync_public(&st.decks, &parts);
        guns.set_enemy_ammo(key, bp.ammo);
        st.decks.guns = guns;
        if let Some(ship) = st.decks.enemies.ships.get_mut(&key) {
            ship.ammo_loaded = true;
            ship.shots_hydrated = true;
        }
    }
    Ok(key.0)
}

/// 拿掉水平范围 `lo..=hi`（x、z）内的全部敌舰及其炮位、舰长状态。
pub(in crate::authority) fn scrap_in_rect(
    st: &mut AuthorityState,
    lo: [Coord; 2],
    hi: [Coord; 2],
) -> Result<usize> {
    st.dim.decks.ready(&st.catalog.block_names)?;
    let inside = |at: [f64; 3]| {
        let at = [at[0], at[2]].map(|v| v.floor() as Coord);
        (0..2).all(|i| (lo[i]..=hi[i]).contains(&at[i]))
    };
    let gone: Vec<SpaceKey> = st
        .decks
        .enemies
        .ships
        .keys()
        .copied()
        .filter(|&k| {
            st.decks
                .yard
                .as_ref()
                .and_then(|y| y.fleet.pose(k))
                .is_some_and(|p| inside(p.at))
        })
        .collect();
    if gone.is_empty() {
        return Ok(0);
    }
    if let Some((yard, spaces)) = st.decks.parts() {
        for &key in &gone {
            yard.fleet.discard(spaces, key);
            yard.drivers.remove(&key);
        }
    }
    for &key in &gone {
        st.decks.enemies.ships.remove(&key);
        st.decks.guns.remove_hull(key);
    }
    st.commit_decks(None, &ChunkEdits::new(), Vec::new())?;
    st.sync_aboard()?;
    Ok(gone.len())
}
