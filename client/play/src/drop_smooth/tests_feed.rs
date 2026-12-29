//! 客户端掉落物随舱投影、动画时钟、防回弹、视觉事件与 64 位坐标精度单测。

use super::tests::{feed_item, remote, remote_drop};
use super::*;
use mw_forge_ring::{encode_owner, pave, wrap, Facing, Forge, Owner};
use mw_scene::voxel::drops::{drop_flags, DropVisualEvent};
use mw_space_store::Spaces;
use mw_space_walk::encode_ring;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Coord};
use std::time::Instant;

#[test]
fn fluid_and_attached_space_skip_outer_gravity_and_project_via_deck_point() {
    let mut game = remote();
    let stone = game.registry.lookup("base:stone").unwrap();
    let mut spaces = Spaces::new();
    let raw_key = spaces.create(wrap());
    pave(spaces.get_mut(raw_key).unwrap(), [stone; 3]);
    let packed = spaces.get(raw_key).unwrap().pack(&*game.registry);
    let forge = Forge {
        controller: BlockPos::new(8, 70, 58),
        facing: Facing::ALL[1],
    };
    let mut note = encode_ring(&forge.ring(), None);
    note.extend(encode_owner(Owner::new(forge.controller)));
    let decks = crate::spaces::RemoteDecks {
        now_ms: 60_000,
        received: Instant::now(),
        rings: vec![(7, note)],
        forges: vec![([8, 70, 58], 1)],
        towers: Vec::new(),
    };
    game.apply_remote_decks(&decks).unwrap();
    game.apply_remote_deck_blocks(7, &packed).unwrap();
    game.apply_remote_decks(&decks).unwrap();

    let mut space_item = feed_item(1, [10_000, 20_000, 30_000], [1.0, 0.0, 0.0], 0, 1);
    space_item.space_id = Some(7);
    space_item.frame = "space:7".into();
    space_item.local_pos_mm = [2_000, 3_000, 4_000];
    let fluid_item = feed_item(
        2,
        [500, 10_000, 500],
        [0.5, 0.0, 0.0],
        drop_flags::IN_FLUID,
        1,
    );
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 1,
        upserts: vec![space_item, fluid_item],
        ..Default::default()
    });
    game.step_remote_drops(0.1);
    let life = game.remote_life.as_ref().unwrap();
    let t_space = &life.drop_tracker.tracks[&1];
    assert!((t_space.shown_pos[0] - 2.0).abs() < 0.1 && t_space.shown_pos[0] > 2.0);
    assert!(
        (t_space.extrap_pos[1] - 3.0).abs() < 1e-6,
        "附着空间不得套用外层重力"
    );
    let expected_world = game
        .deck_point(7, t_space.shown_pos.map(|v| v as f32))
        .unwrap()
        .to_array();
    assert_eq!(t_space.world_pos, expected_world);
    assert_eq!(life.drop_meta[&1].local_pos_mm, [2_000, 3_000, 4_000]);
    let t_fluid = &life.drop_tracker.tracks[&2];
    assert!(
        (t_fluid.extrap_pos[1] - 10.0).abs() < 1e-6,
        "水中不得套用外层重力"
    );
}

#[test]
fn age_advances_freezes_snaps_on_drift_and_updates_despawn_countdown() {
    let mut game = remote();
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 1,
        upserts: vec![feed_item(
            9,
            [500, 1_000, 500],
            [0.0; 3],
            drop_flags::ON_GROUND,
            1,
        )],
        ..Default::default()
    });
    game.step_remote_drops(1.0);
    assert!((game.drop_visual_inputs()[0].age - 2.0).abs() < 1e-4);
    let info = game.look_drop_by_id(9).unwrap();
    assert!(info.lines.iter().any(|l| l.contains("298")));
    game.set_remote_time_frozen(true);
    game.step_remote_drops(2.0);
    assert!((game.drop_visual_inputs()[0].age - 2.0).abs() < 1e-4);
    // 偏差 <= 0.25 s 不跳变，> 0.25 s 纠偏。
    let mut small = feed_item(9, [500, 1_000, 500], [0.0; 3], drop_flags::ON_GROUND, 2);
    small.age_ms = 2_150;
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 2,
        upserts: vec![small],
        ..Default::default()
    });
    assert!((game.drop_visual_inputs()[0].age - 2.0).abs() < 1e-4);
    let mut big = feed_item(9, [500, 1_000, 500], [0.0; 3], drop_flags::ON_GROUND, 3);
    big.age_ms = 5_000;
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 3,
        upserts: vec![big],
        ..Default::default()
    });
    assert!((game.drop_visual_inputs()[0].age - 5.0).abs() < 1e-4);
}

#[test]
fn active_feed_blocks_stale_chunk_overwrite_and_delivers_events_and_pulses() {
    let mut game = remote();
    game.set_drop_viewer_id(42);
    let cov = DropCoverage {
        center: ChunkPos::new(0, 0, 0),
        radius_h: 1,
        radius_v: 1,
    };
    let mut bounced = feed_item(
        1,
        [5_000, 2_000, 5_000],
        [0.0; 3],
        drop_flags::BOUNCED | 0x60,
        2,
    );
    bounced.impact_speed = 4.5;
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 2,
        coverage: Some(cov),
        upserts: vec![bounced],
        events: vec![
            DropFeedEvent::Collected {
                id: 1,
                collector_id: 42,
                from_pos: [5.0, 2.0, 5.0],
                item_id: u32::MAX,
                count: 0,
            },
            DropFeedEvent::Collected {
                id: 1,
                collector_id: 0,
                from_pos: [5.0, 2.0, 5.0],
                item_id: u32::MAX,
                count: 0,
            },
            DropFeedEvent::Merged {
                survivor_id: 1,
                absorbed_id: 9,
                pos: [5.0, 2.0, 5.0],
            },
        ],
        ..Default::default()
    });
    // 覆盖半径内即使地形修订号更高也不得覆写或删除 MWD2 掉落物。
    game.apply_remote_scene(
        ChunkPos::new(0, 0, 0),
        99,
        Chunk::default(),
        [remote_drop(1, [1_000, 2_000, 1_000], 99)],
    );
    assert_eq!(
        game.remote_life.as_ref().unwrap().drop_meta[&1].local_pos_mm[0],
        5_000
    );
    // 覆盖半径外仍兼容降级吸收。
    let far_c = ChunkPos::new(4, 0, 0);
    game.apply_remote_scene(
        far_c,
        1,
        Chunk::default(),
        [remote_drop(7, [65_000, 2_000, 1_000], 1)],
    );
    assert!(game
        .remote_life
        .as_ref()
        .unwrap()
        .drop_tracker
        .tracks
        .contains_key(&7));
    // 高位协议标志被剥离，BOUNCED 在本帧保留、下一帧清零。
    game.step_remote_drops(0.016);
    let inp = game
        .drop_visual_inputs()
        .into_iter()
        .find(|v| v.id == 1)
        .unwrap();
    assert_eq!(inp.flags, drop_flags::BOUNCED);
    assert!((inp.impact_speed - 4.5).abs() < 1e-4);
    game.step_remote_drops(0.016);
    let inp2 = game
        .drop_visual_inputs()
        .into_iter()
        .find(|v| v.id == 1)
        .unwrap();
    assert_eq!(inp2.flags, 0);
    assert_eq!(inp2.impact_speed, 0.0);
    let events = game.take_drop_visual_events();
    assert!(matches!(
        events[0],
        DropVisualEvent::Collected {
            collector_id: 42,
            is_local_collector: true,
            ..
        }
    ));
    assert!(matches!(
        events[1],
        DropVisualEvent::Collected {
            collector_id: 0,
            is_local_collector: false,
            ..
        }
    ));
    assert!(matches!(
        events[2],
        DropVisualEvent::Merged {
            survivor_id: 1,
            absorbed_id: 9,
            ..
        }
    ));
    assert!(game.take_drop_visual_events().is_empty());
}

#[test]
fn offline_fallback_item_key_and_extreme_64bit_coordinates() {
    let mut game = remote();
    assert_eq!(game.item_key(u32::MAX), None);
    let stone_id = game
        .dim
        .simulation
        .state()
        .base
        .items
        .id("stone")
        .unwrap()
        .0;
    assert_eq!(game.item_key(stone_id), Some("stone"));
    let far_mm: [Coord; 3] = [99_999_989_760_250, 64_500, -99_999_989_760_750];
    let far_f64 = far_mm.map(|v| v as f64 / 1000.0);
    game.apply_remote_drop_feed(DropFeedFrame {
        version: 1,
        upserts: vec![feed_item(5, far_mm, [0.0; 3], drop_flags::ON_GROUND, 1)],
        ..Default::default()
    });
    game.step_remote_drops(0.05);
    let got = game.drop_visual_inputs()[0].pos;
    for i in 0..3 {
        assert!(
            (got[i] - far_f64[i]).abs() < 1e-4,
            "axis {i}: got={} exp={}",
            got[i],
            far_f64[i]
        );
    }
    // 无 remote_life 时自动回退到 loose.all() 且 take_drop_visual_events 返回空。
    game.remote_life = None;
    assert!(game.drop_visual_inputs().is_empty());
    assert!(game.take_drop_visual_events().is_empty());
}
