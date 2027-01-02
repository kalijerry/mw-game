//! 双真实客户端连独立无图形服务端的造型同步端到端测试。
use super::{custom_wardrobe_json, resolved_key};
use crate::voxel_app::players::*;
use mw_net::PlayerId;
use mw_net::{Mode, RemoteChunkSource, RemoteConfig, SessionEvent, SessionState, Trust};
use mw_network::authority::{
    create_world_with, hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService,
    NewWorldSpec,
};
use mw_network::{identity::Identity, Server};
use mw_scene::voxel::figure::FigureBook;
use mw_stream::StreamConfig;
use mw_world::ChunkPos;

struct LivePeer {
    game: VoxelGame,
    peers: Peers,
    session: NetSession,
    id_book: FigureBook,
}

impl LivePeer {
    fn open(
        auth: &AuthorityService,
        addr: std::net::SocketAddr,
        fp: &str,
        ticket: [u8; 32],
        pack: Option<(&str, &str)>,
    ) -> Self {
        let (source, req) = RemoteChunkSource::pair();
        let need = auth.requirements().clone();
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 1,
            ..Default::default()
        };
        let game = VoxelGame::open_remote(
            &crate::voxel_pack::models().0,
            source.clone(),
            Vec3::new(0.5, 4.0, 0.5),
            cfg,
            mw_play::pack_config_from_requirements(&need).unwrap(),
        )
        .unwrap();
        let mut id_book = FigureBook::default();
        if let Some((pack_id, ver)) = pack {
            let custom = custom_wardrobe_json();
            assert!(id_book
                .add_pack_wardrobe(&custom, pack_id, Some(ver))
                .is_empty());
        }
        let session = NetSession::connect_with_source(
            RemoteConfig {
                addr,
                trust: Trust::Pinned(fp.to_owned()),
                ticket,
                mode: Mode::Tcp,
                expected_packs: need,
                appearance_pack: None,
            },
            game.registry_arc(),
            source,
            req,
        );
        Self {
            game,
            peers: Peers::default(),
            session,
            id_book,
        }
    }

    fn pump(&mut self) {
        for ev in self.session.poll_events() {
            match ev {
                SessionEvent::StateChanged(s) => self.peers.connection(&s),
                SessionEvent::Spawn { feet } => self.game.apply_remote_spawn(feet),
                SessionEvent::ChunkUpdated {
                    pos,
                    revision,
                    chunk,
                    drops,
                    ..
                } => {
                    let drops = drops.into_iter().map(mw_net_glue::scene_drop);
                    self.game.apply_remote_scene(pos, revision, chunk, drops);
                }
                SessionEvent::ChunkRevoked { pos } => self.game.revoke_remote_scene(pos),
                SessionEvent::Presence {
                    players, received, ..
                } => {
                    let _ = self.peers.apply_and_prune(&self.game, players, received);
                }
                SessionEvent::Wardrobe(snap) => {
                    let _ = self.peers.apply_wardrobe(snap);
                }
                _ => {}
            }
        }
        if self.peers.connected && self.game.remote_ready() {
            let pose = super::super::report::pose(&self.game, false);
            self.session.set_pose(Some(pose));
        }
    }
}

fn open_pair(
    wardrobe_enabled: bool,
    pack_b: Option<(&str, &str)>,
) -> (
    tempfile::TempDir,
    std::sync::Arc<AuthorityService>,
    tokio::runtime::Runtime,
    tokio::task::AbortHandle,
    LivePeer,
    LivePeer,
) {
    let temp = tempfile::tempdir().unwrap();
    let world_dir = temp.path().join("world");
    let mut spec = NewWorldSpec::new(42);
    spec.packs = Some(Vec::new());
    let [sx, sy, sz] = create_world_with(&world_dir, &spec).unwrap();
    let center = BlockPos::new(sx, sy, sz).chunk();
    let chunks: std::collections::BTreeSet<ChunkPos> = (-1..=1)
        .flat_map(|dx| {
            (-1..=1).flat_map(move |dz| {
                (-1..=1).map(move |dy| ChunkPos::new(center.x + dx, center.y + dy, center.z + dz))
            })
        })
        .collect();
    let (ta, tb) = ([17u8; 32], [23u8; 32]);
    let mut grants = AuthorityGrants::for_owner(&ta, "甲", chunks.clone()).unwrap();
    let digest_b = hash_ticket(&tb);
    for pos in chunks {
        grants.grant(digest_b, PlayerId(23), 1, pos).unwrap();
    }
    let mut cfg = AuthorityConfig::new(&world_dir, grants);
    cfg.wardrobe_enabled = wardrobe_enabled;
    let auth = AuthorityService::open(cfg).unwrap();
    let id = Identity::load_or_create(temp.path()).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt.block_on(async {
        Server::bind("127.0.0.1:0".parse().unwrap(), Mode::Tcp, &id)
            .await
            .unwrap()
            .with_authority(auth.clone())
    });
    let addr = server.local_addr();
    let srv = rt.spawn(server.run()).abort_handle();
    let fp = id.fingerprint();
    let a = LivePeer::open(&auth, addr, &fp, ta, Some(("field_kit", "1.0.0")));
    let b = LivePeer::open(&auth, addr, &fp, tb, pack_b);
    (temp, auth, rt, srv, a, b)
}

fn wait_pair(
    a: &mut LivePeer,
    b: &mut LivePeer,
    mut done: impl FnMut(&LivePeer, &LivePeer) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(12);
    while !done(a, b) {
        assert!(
            Instant::now() < end,
            "timed out waiting for peer wardrobe state"
        );
        a.pump();
        b.pump();
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn two_clients_headless_server_share_block_unblock_and_reconnect() {
    let (_temp, auth, _rt, srv, mut a, mut b) = open_pair(true, Some(("field_kit", "1.0.0")));
    wait_pair(&mut a, &mut b, |a, b| {
        a.peers.visible.contains_key(&23) && b.peers.visible.contains_key(&1)
    });
    assert_eq!(
        resolved_key(&b.id_book, b.peers.resolved_outfits().get(&1)),
        "smith"
    );
    a.peers.wardrobe.set_share_enabled(true);
    let shared = a.peers.wardrobe.share_payload(&a.id_book, "trail");
    assert!(shared.is_some());
    a.session.set_wardrobe(shared);
    wait_pair(&mut a, &mut b, |_, b| {
        resolved_key(&b.id_book, b.peers.resolved_outfits().get(&1)) == "trail"
    });
    assert_eq!(
        resolved_key(&a.id_book, a.peers.resolved_outfits().get(&23)),
        "smith"
    );
    assert!(b.peers.block_outfit_player(1));
    assert_eq!(
        resolved_key(&b.id_book, b.peers.resolved_outfits().get(&1)),
        "smith"
    );
    assert!(b.peers.unblock_outfit_player(1, Some(&b.session)));
    wait_pair(&mut a, &mut b, |_, b| {
        resolved_key(&b.id_book, b.peers.resolved_outfits().get(&1)) == "trail"
    });
    a.peers.connection(&SessionState::Disconnected {
        reason: "test".into(),
    });
    assert!(!a.peers.share_enabled());
    srv.abort();
    let _ = auth.close();
}

#[test]
fn two_clients_server_disabled_falls_back_cleanly() {
    let (_temp, auth, _rt, srv, mut a, mut b) = open_pair(false, Some(("field_kit", "1.0.0")));
    wait_pair(&mut a, &mut b, |a, b| {
        a.peers.visible.contains_key(&23) && b.peers.visible.contains_key(&1)
    });
    a.peers.wardrobe.set_share_enabled(true);
    a.session
        .set_wardrobe(a.peers.wardrobe.share_payload(&a.id_book, "trail"));
    for _ in 0..10 {
        a.pump();
        b.pump();
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(
        resolved_key(&b.id_book, b.peers.resolved_outfits().get(&1)),
        "smith"
    );
    srv.abort();
    let _ = auth.close();
}
