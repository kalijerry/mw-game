use super::*;

/// 只测名单的替换和清空，不需要世界规则：用联机装配。
fn game() -> VoxelGame {
    VoxelGame::open_remote(
        &crate::voxel_pack::models().0,
        mw_net::RemoteChunkSource::pair().0,
        Vec3::ZERO,
        mw_stream::StreamConfig::default(),
        mw_play::PackConfig::sandbox_only(),
    )
    .unwrap()
}

#[test]
fn replacement_and_disconnect_remove_old_tracks() {
    let game = game();
    let mut peers = Peers::default();
    let user = VisiblePlayer {
        id: 5,
        name: "林间".into(),
        pose: PlayerPose::default(),
    };
    peers.replace(&game, vec![user.clone()], Instant::now());
    peers.replace(&game, vec![user.clone()], Instant::now());
    assert_eq!(peers.visible.len(), 1);
    peers.replace(&game, Vec::new(), Instant::now());
    assert!(peers.visible.is_empty());
    peers.replace(&game, vec![user], Instant::now());
    peers.connection(&SessionState::Connecting);
    assert!(peers.visible.is_empty());
}

#[test]
fn a_swinging_peer_is_drawn_acting() {
    let mut game = game();
    game.apply_remote_chunk(mw_world::ChunkPos::new(0, 0, 0), mw_world::Chunk::default());
    let mut peers = Peers::default();
    for swinging in [true, false] {
        let pose = PlayerPose {
            feet: [2.5, 2.0, 2.5],
            swinging,
            ..Default::default()
        };
        let user = VisiblePlayer {
            id: 5,
            name: "林间".into(),
            pose,
        };
        peers.replace(&game, vec![user], Instant::now());
        let (people, _) = peers.visible(&game, DVec3::new(2.5, 3.5, 6.5));
        assert_eq!(people[0].acting, swinging);
    }
}

#[test]
fn worn_armor_list_replaces_and_clears_on_unequip_or_disconnect() {
    let mut peers = Peers::default();
    peers.connection(&SessionState::Connected {
        transport: mw_net::Transport::Tcp,
        rtt_ms: 0,
    });
    peers.wear(vec![(
        5,
        [None, Some("iron_chestplate".into()), None, None],
    )]);
    assert_eq!(
        peers.armor.get(&5),
        Some(&[None, Some("base:iron_chestplate".into()), None, None])
    );
    peers.wear(Vec::new());
    assert!(peers.armor.is_empty());
    peers.wear(vec![(5, [Some("copper_helmet".into()), None, None, None])]);
    peers.connection(&SessionState::Connecting);
    assert!(peers.armor.is_empty());
}

#[test]
fn dig_list_replaces_and_clears_on_stop_or_disconnect() {
    let mut peers = Peers::default();
    peers.connection(&SessionState::Connected {
        transport: mw_net::Transport::Tcp,
        rtt_ms: 0,
    });
    let mark = mw_net::DigMark {
        space: None,
        cell: [2, 1, 3],
        stage: 4,
    };
    peers.set_digs(vec![(5, mark)]);
    assert_eq!(peers.digs(), vec![mark]);
    peers.set_digs(Vec::new());
    assert!(peers.digs().is_empty());
    peers.set_digs(vec![(5, mark)]);
    peers.dimension_changed();
    assert!(peers.digs().is_empty());
    peers.set_digs(vec![(5, mark)]);
    peers.connection(&SessionState::Connecting);
    assert!(peers.digs().is_empty());
}
