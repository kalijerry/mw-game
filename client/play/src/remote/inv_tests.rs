//! 联机选格与拾取请求：只在服务端背包到达后选格，拾取只问近处并有冷却。

use super::tests::remote;
use super::RemoteCmd;
use crate::RemoteDrop;
use mw_world::{Chunk, ChunkPos, Coord};

fn drop_at(id: u64, mm: [Coord; 3]) -> RemoteDrop {
    RemoteDrop {
        id,
        pos_mm: mm,
        local_pos_mm: mm,
        dim: mw_mod_drops::DEFAULT_DIM.into(),
        space_id: None,
        frame: mw_mod_drops::DEFAULT_FRAME.into(),
        time_ms: 0,
        version: 0,
        item: "base:stone".into(),
        count: 1,
    }
}

#[test]
fn selection_is_sent_only_after_the_server_inventory_and_only_on_change() {
    let mut game = remote();
    game.player.hotbar.select(4);
    assert_eq!(game.remote_select_cmd(), None, "背包未到不发");
    game.adopt_server_selection(2);
    assert_eq!(game.player.hotbar.selected(), 2);
    assert_eq!(game.remote_select_cmd(), None);
    game.player.hotbar.select(5);
    assert_eq!(
        game.remote_select_cmd(),
        Some(RemoteCmd::Inv {
            kind: 3,
            slot: 5,
            slot2: 0,
            button: 0
        })
    );
    assert_eq!(game.remote_select_cmd(), None);
}

#[test]
fn pickup_asks_for_near_drops_once_per_cooldown_and_forgets_removed_ones() {
    let mut game = remote();
    let pos = ChunkPos::new(0, 0, 0);
    // 玩家脚底在原点，近处一堆，远处一堆。
    game.apply_remote_scene(
        pos,
        1,
        Chunk::default(),
        [drop_at(7, [500, 600, 500]), drop_at(8, [9_000, 600, 500])],
    );
    assert_eq!(game.remote_pickups(16), [RemoteCmd::Pickup { drop_id: 7 }]);
    assert!(game.remote_pickups(16).is_empty(), "冷却内不重复");
    assert_eq!(
        game.remote_pickups(1_000),
        [RemoteCmd::Pickup { drop_id: 7 }]
    );
    // 掉落被别人捡走后场景不再含它，请求记录随之清掉。
    game.apply_remote_scene(pos, 2, Chunk::default(), [drop_at(8, [9_000, 600, 500])]);
    assert!(game.remote_pickups(16).is_empty());
    game.apply_remote_scene(pos, 3, Chunk::default(), [drop_at(7, [500, 600, 500])]);
    assert_eq!(game.remote_pickups(16), [RemoteCmd::Pickup { drop_id: 7 }]);
}

#[test]
fn limited_pickups_rotate_even_when_the_first_pile_is_always_available() {
    let mut game = remote();
    game.apply_remote_scene(
        ChunkPos::new(0, 0, 0),
        1,
        Chunk::default(),
        [7, 0, u64::MAX].map(|id| drop_at(id, [500, 600, 500])),
    );
    // 等回执的时间超过了冷却，拒绝或背包放不下的堆不能一直占着唯一的名额。
    for drop_id in [0, 7, u64::MAX, 0] {
        assert_eq!(
            game.remote_pickups_limited(1_000, 1),
            [RemoteCmd::Pickup { drop_id }]
        );
    }
    // 本机仍按编号一次取齐，不受上次轮转起点影响。
    assert_eq!(
        game.remote_pickups(1_000),
        [0, 7, u64::MAX].map(|drop_id| RemoteCmd::Pickup { drop_id })
    );
}

#[test]
fn only_selected_piles_cool_down_and_zero_budget_advances_time() {
    let mut game = remote();
    game.apply_remote_scene(
        ChunkPos::new(0, 0, 0),
        1,
        Chunk::default(),
        [2, 3, 4].map(|id| drop_at(id, [500, 600, 500])),
    );
    assert!(game.remote_pickups_limited(16, 0).is_empty());
    assert_eq!(
        game.remote_pickups_limited(0, 2),
        [2, 3].map(|drop_id| RemoteCmd::Pickup { drop_id })
    );
    assert_eq!(
        game.remote_pickups_limited(0, 2),
        [RemoteCmd::Pickup { drop_id: 4 }]
    );
    assert!(game.remote_pickups_limited(0, 1).is_empty());
    assert!(game.remote_pickups_limited(1_000, 0).is_empty());
    assert_eq!(
        game.remote_pickups_limited(0, 1),
        [RemoteCmd::Pickup { drop_id: 2 }]
    );
}

#[test]
fn pickup_respects_the_authoritative_feet_radius_with_and_without_magnet() {
    let mut game = remote();
    game.apply_remote_scene(
        ChunkPos::new(0, 0, 0),
        1,
        Chunk::default(),
        [
            drop_at(1, [0, 2_500, 0]),
            drop_at(2, [0, 2_600, 0]),
            drop_at(3, [0, 4_000, 0]),
            drop_at(4, [0, 4_001, 0]),
        ],
    );
    assert_eq!(game.remote_pickups(16), [RemoteCmd::Pickup { drop_id: 1 }]);
    game.remote_edits.as_mut().unwrap().sync.magnet = 4.;
    assert_eq!(
        game.remote_pickups_limited(16, 4),
        [2, 3].map(|drop_id| RemoteCmd::Pickup { drop_id })
    );
}

#[test]
fn pickup_uses_local_coordinates_only_in_the_same_dimension_space_and_frame() {
    let mut game = remote();
    let near = [500, 600, 500];
    let far = [15_000, 600, 500];
    let on_deck = |id| RemoteDrop {
        space_id: Some(7),
        frame: "space:7".into(),
        local_pos_mm: near,
        ..drop_at(id, far)
    };
    game.apply_remote_scene(
        ChunkPos::new(0, 0, 0),
        1,
        Chunk::default(),
        [
            drop_at(1, near),
            on_deck(2),
            RemoteDrop {
                dim: "base:other".into(),
                ..on_deck(3)
            },
            RemoteDrop {
                frame: "space:8".into(),
                ..on_deck(4)
            },
            RemoteDrop {
                space_id: Some(8),
                ..on_deck(5)
            },
            RemoteDrop {
                pos_mm: near,
                local_pos_mm: far,
                ..on_deck(6)
            },
        ],
    );
    assert_eq!(game.remote_pickups(16), [RemoteCmd::Pickup { drop_id: 1 }]);
    let life = game.remote_life.as_ref().unwrap();
    let sync = &mut game.remote_edits.as_mut().unwrap().sync;
    let dim = mw_mod_drops::DEFAULT_DIM;
    assert_eq!(
        sync.pickups(life, dim, Some(7), glam::DVec3::ZERO, 1_000, 2),
        [RemoteCmd::Pickup { drop_id: 2 }]
    );
}

#[test]
fn stale_chunk_frames_never_resurrect_or_duplicate_moved_drops() {
    let mut game = remote();
    let c0 = ChunkPos::new(0, 0, 0);
    let c1 = ChunkPos::new(1, 0, 0);
    let in_c0 = RemoteDrop {
        version: 1,
        time_ms: 50,
        ..drop_at(42, [15_000, 1_000, 1_000])
    };
    let in_c1 = RemoteDrop {
        version: 2,
        time_ms: 100,
        space_id: Some(7),
        frame: "space:7".into(),
        local_pos_mm: [1_000, 2_000, 3_000],
        ..drop_at(42, [17_000, 1_000, 1_000])
    };
    // 跨区块迁移：先收到目标块 c1（v2），后收到旧块 c0（v1）不得复活或双份。
    game.apply_remote_scene(c1, 2, Chunk::default(), [in_c1.clone()]);
    game.apply_remote_scene(c0, 1, Chunk::default(), [in_c0.clone()]);
    let life = game.remote_life.as_ref().unwrap();
    assert_eq!(life.drops.len(), 1);
    assert_eq!(life.drops[&42].0, c1);
    assert_eq!(life.drop_meta[&42].space_id, Some(7));
    assert_eq!(life.drop_meta[&42].local_pos_mm, [1_000, 2_000, 3_000]);
    // 同一修订号幂等重发不得清空当前区块内的有效掉落物。
    game.apply_remote_scene(c1, 2, Chunk::default(), [in_c1.clone()]);
    assert_eq!(game.remote_life.as_ref().unwrap().drops.len(), 1);
    // 物品在 c1 被移除（v3）后，旧帧 c1（v2）或 c0（v1）都不能复活它。
    game.apply_remote_scene(c1, 3, Chunk::default(), []);
    assert!(game.remote_life.as_ref().unwrap().drops.is_empty());
    game.apply_remote_scene(c1, 2, Chunk::default(), [in_c1]);
    game.apply_remote_scene(c0, 1, Chunk::default(), [in_c0]);
    assert!(game.remote_life.as_ref().unwrap().drops.is_empty());
}

#[cfg(feature = "factory")]
#[test]
fn open_vacuum_refresh_is_driven_by_nearby_loss_not_motion_or_stale_scenes() {
    use mw_world::{BlockPos, BlockRegistry};
    let mut game = remote();
    let at = BlockPos::new(2, 2, 2);
    let mut chunk = Chunk::default();
    chunk.set(
        at.local(),
        game.registry.lookup(mw_factory_host::VACUUM_BLOCK).unwrap(),
    );
    let mut apply = |revision, drops: Vec<RemoteDrop>| {
        game.apply_remote_scene_for_box(at.chunk(), revision, chunk.clone(), drops, Some(at))
    };
    let near = |x, count| RemoteDrop {
        count,
        ..drop_at(1, [x, 2_000, 2_000])
    };
    let far = drop_at(2, [11_000, 2_000, 2_000]);
    assert!(!apply(1, vec![near(3_000, 5), far]));
    assert!(!apply(2, vec![near(3_500, 5)]));
    assert!(!apply(1, vec![]));
    assert!(apply(3, vec![near(3_500, 2)]));
    assert!(apply(4, vec![]));
    assert!(!apply(5, vec![]));
}

#[cfg(feature = "factory")]
#[test]
fn vacuum_publication_catches_unseen_piles_and_coalesces_with_scene_loss() {
    use mw_world::{BlockPos, BlockRegistry};
    let mut game = remote();
    let at = BlockPos::new(1, 2, 3);
    let other = at.offset([1, 0, 0]);
    let mut chunk = Chunk::default();
    chunk.set(
        at.local(),
        game.registry.lookup(mw_factory_host::VACUUM_BLOCK).unwrap(),
    );
    chunk.set(other.local(), game.registry.lookup("base:chest").unwrap());
    game.apply_remote_scene(at.chunk(), 1, chunk.clone(), []);
    assert!(!game.remote_vacuum_publication(1, None));
    assert!(!game.remote_vacuum_publication(2, Some(other)));
    assert!(!game.remote_vacuum_publication(2, Some(at)));
    // 两端场景都没有掉落，只有在线列表携带的发布号前进。
    assert!(game.remote_vacuum_publication(3, Some(at)));
    assert!(!game.remote_vacuum_publication(3, Some(at)));
    assert!(!game.remote_vacuum_publication(1, Some(at)));
    game.apply_remote_scene(
        at.chunk(),
        4,
        chunk.clone(),
        [drop_at(3, [1_500, 2_500, 3_500])],
    );
    assert!(game.apply_remote_scene_for_box(at.chunk(), 5, chunk.clone(), [], Some(at)));
    assert!(!game.remote_vacuum_publication(5, Some(at)));
    // 在线列表先于区块到达也只取一次。
    game.apply_remote_scene(
        at.chunk(),
        6,
        chunk.clone(),
        [drop_at(4, [1_500, 2_500, 3_500])],
    );
    assert!(game.remote_vacuum_publication(7, Some(at)));
    assert!(!game.apply_remote_scene_for_box(at.chunk(), 7, chunk, [], Some(at)));
}
