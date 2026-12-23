//! #2895 熔星炉真实转速（240 s 一圈）下环面重力与无归属反证回归测试。
use super::ServerSpaceDrops;
use crate::authority::block_table::BlockTable;
use crate::authority::decks::Decks;
use mw_mod_drops::{DropLocation, DropsSnapshot, HostDrops, SpaceResolver, DROPS_ID};
use mw_physics::DEFAULT_BASE_GRAVITY;
use mw_ring::RingShape;
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_space::Grid;
use mw_space_store::Wrap;
use mw_space_walk::{encode_ring_state, Ring, RingSaveState, RING_NOTE_VERSION, RING_VACUUM_TAG};
use mw_world::{BlockId, BlockPos, NameTable};
use std::sync::Arc;

fn stone_table() -> Arc<BlockTable> {
    let names = vec!["base:air".to_owned(), "base:stone".to_owned()];
    let table_names = NameTable::from_names(names);
    let items = mw_sandbox::builtin().unwrap().0;
    Arc::new(BlockTable::build(table_names.names(), &items).unwrap())
}

fn run_forge_drop_10s(owned: bool, u_mm: i64) -> ([f32; 3], [f32; 3]) {
    let table = stone_table();
    let mut decks = Decks::default();
    let key = decks.forge_ring_for_test(owned);
    let resolver = ServerSpaceDrops::default();
    let loc = DropLocation::in_space("base:overworld", key.0);
    resolver.sync("base:overworld", &decks, &table, 0, [loc]);

    let mut modules = ModuleSet::new();
    modules.add(HostDrops::new(true, None).with_space_resolver(Arc::new(resolver)));
    let mut world = modules
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let payload = format!(
        "spawn_in {u_mm} 500 10500 0 0 0 0 1 0 base:overworld 1 {} space:{}",
        key.0, key.0
    );
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: payload.into_bytes(),
        })
        .unwrap();
    for _ in 0..200 {
        world.advance(50).unwrap();
    }
    let snap = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let d = &snap.drops[0];
    (d.pos, d.vel)
}

#[test]
fn forge_owned_ring_keeps_drops_pinned_for_10s_all_around() {
    // 真实熔星炉环：480×80、240 s/圈、轴水平；均匀采样 8 个沿环位置覆盖底部/侧面/顶部。
    for u in [0, 60, 120, 180, 240, 300, 360, 420] {
        let u_mm = u * 1000 + 500;
        let (pos, vel) = run_forge_drop_10s(true, u_mm);
        let u0 = u as f32 + 0.5;
        let du = (pos[0] - u0).abs();
        let ds = (pos[2] - 10.5).abs();
        assert!(
            du < 0.1 && ds < 0.1,
            "u={u0}: drifted too far pos={pos:?}, vel={vel:?}"
        );
        assert!(
            (0.1..=0.2).contains(&pos[1]),
            "u={u0}: not resting on deck pos={pos:?}, vel={vel:?}"
        );
        let speed = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
        assert!(
            speed < 0.05,
            "u={u0}: still moving pos={pos:?}, vel={vel:?}"
        );
    }
}

#[test]
fn unowned_forge_ring_side_drop_drifts_over_one_block() {
    // 反证：同一座环不登记 owner 时，侧面掉落物受外层竖直重力影响在 10 s 内明显滑走。
    let mut drifted = false;
    for u in [0, 120, 240, 360] {
        let u_mm = u * 1000 + 500;
        let (pos, _) = run_forge_drop_10s(false, u_mm);
        let u0 = u as f32 + 0.5;
        if (pos[0] - u0).abs() > 1.0 {
            drifted = true;
            break;
        }
    }
    assert!(
        drifted,
        "expected at least one side position to drift > 1 block without owner"
    );
}

#[test]
fn server_space_drops_respects_vacuum_extension_tag() {
    let table = stone_table();
    let shape = RingShape::standard();
    let ring = Ring {
        seat: mw_motion::Seat {
            at: [0.0; 3],
            turn: mw_motion::Quat::IDENTITY,
        },
        drive: Ring::rated_drive(shape, 0, DEFAULT_BASE_GRAVITY, false),
    };
    let mut decks = Decks::default();
    let key = decks.ring_space_for_test(
        Wrap::new(shape.along(), shape.around()),
        ring,
        &[(BlockPos::new(10, -1, 10), BlockId(1))],
    );
    let vac_note = encode_ring_state(&RingSaveState {
        version: RING_NOTE_VERSION,
        ring,
        time_ms: None,
        dim: None,
        player: None,
        extensions: vec![RING_VACUUM_TAG.to_owned()],
        migrated_from_legacy: false,
        unrecovered_fields: Vec::new(),
    });
    decks.set_ring_note_for_test(key, vac_note);

    let resolver = ServerSpaceDrops::default();
    let loc = DropLocation::in_space("base:overworld", key.0);
    resolver.sync("base:overworld", &decks, &table, 0, [loc.clone()]);
    let (_, env) = resolver.resolve(&loc, 100).unwrap();
    assert_eq!(env.grid, Some(Grid::Ring(shape)));
    assert_eq!(env.frame.gravity_local, [0.0; 3]);
    assert_eq!(env.deck_pull, 0.0);
}
