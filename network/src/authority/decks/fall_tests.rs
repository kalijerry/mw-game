//! 服务端附着空间重力方块权威模拟与存读档重启回归测试。

use super::*;
use crate::authority::drop_field::ServerDropField;
use crate::authority::drop_space::ServerSpaceDrops;
use crate::authority::pack_wire;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainModule;
use mw_coord::{coord, Coord};
use mw_mod_drops::{DropLocation, DropsSnapshot, SimGate, DROPS_ID};
use mw_motion::{Drive, Quat, Seat};
use mw_ring::RingShape;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_save::ChunkStore;
use mw_space_store::Wrap;
use mw_space_walk::{encode_ring, Ring, RING_VACUUM_TAG};
use mw_world::{BlockPos, Chunk, ChunkPos, LocalPos, NameTable, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;
mod server_vacuum_ring_rest_spin_coriolis_torch_and_outer_exit_ops;

pub(super) const STONE: BlockId = BlockId(1);
pub(in crate::authority) const SAND: BlockId = BlockId(2);
const TORCH: BlockId = BlockId(3);

fn test_names() -> Arc<NameTable> {
    Arc::new(NameTable::from_names(vec![
        "base:air".to_owned(),
        "base:stone".to_owned(),
        "base:sand".to_owned(),
        "base:torch_floor".to_owned(),
    ]))
}

pub(in crate::authority) fn build_host() -> AuthorityState {
    let names = test_names();
    let items = Arc::new(NameTable::from_names(vec![
        "base:stone".to_owned(),
        "base:sand".to_owned(),
        "base:torch_floor".to_owned(),
    ]));
    let mut chunks = BTreeMap::new();
    for cx in -1..=1 {
        for cz in -1..=1 {
            let mut chunk = Chunk::filled(AIR);
            for x in 0..16u8 {
                for z in 0..16u8 {
                    chunk.set(LocalPos::new(x, 0, z), STONE);
                }
            }
            chunks.insert(ChunkPos::new(cx, 0, cz), chunk);
        }
    }
    let builtin_items = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(
        crate::authority::block_table::BlockTable::build(names.names(), &builtin_items).unwrap(),
    );
    let field = ServerDropField::with_table(Arc::clone(&table));
    let space_drops = ServerSpaceDrops::default();
    let mut set = ModuleSet::new();
    set.add(TerrainModule::new((*names).clone(), chunks));
    pack_wire::add_drops_with_field(
        &mut set,
        None,
        &names,
        None,
        Arc::new(field.clone()),
        Arc::new(space_drops.clone()),
        SimGate::new(),
    );
    let world = set
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let mut st =
        AuthorityState::for_test(world, names, items, Default::default(), Default::default());
    st.catalog.block_table = table;
    st.drop_field = field;
    st.space_drops = space_drops;
    st
}

pub(in crate::authority) fn add_vacuum_ring(
    st: &mut AuthorityState,
    center: [f64; 3],
    lap_seconds: f64,
) -> SpaceKey {
    let shape = RingShape::legacy();
    let wrap = Wrap::new(shape.along(), shape.around()).unwrap();
    let rate = if lap_seconds == 0.0 {
        0.0
    } else {
        1.0 / lap_seconds
    };
    let ring = Ring {
        seat: Seat {
            at: center,
            turn: Quat::IDENTITY,
        },
        drive: Drive::steady(0, 0.0, rate),
    };
    let mut note = encode_ring(&ring, None);
    note.extend_from_slice(RING_VACUUM_TAG.as_bytes());
    note.push(b'\n');
    let key = st.decks.spaces.create(Some(wrap));
    let space = st.decks.spaces.get_mut(key).unwrap();
    for u in 0..40 {
        for s in 6..14 {
            space.set(BlockPos::new(coord(u), -1, coord(s)), STONE);
        }
    }
    space.set_note(note);
    space.take_changes();
    st.decks.rings.insert(key, ring);
    key
}

pub(super) fn step_ticks(st: &mut AuthorityState, n: usize) {
    for _ in 0..n {
        st.world.advance(50).unwrap();
        st.step_fleet().unwrap();
        st.step_space_fall().unwrap();
    }
}

pub(in crate::authority) fn find_sand_u(
    st: &AuthorityState,
    key: SpaceKey,
    s: Coord,
) -> Option<Coord> {
    let space = st.decks.spaces.get(key)?;
    for du in -12..=12 {
        let u = coord(20 + du);
        if space.get(BlockPos::new(u, 0, s)) == SAND {
            return Some(u);
        }
    }
    None
}

pub(in crate::authority) fn space_block(
    st: &AuthorityState,
    key: SpaceKey,
    pos: BlockPos,
) -> Option<BlockId> {
    Some(st.decks.spaces.get(key)?.get(pos))
}
