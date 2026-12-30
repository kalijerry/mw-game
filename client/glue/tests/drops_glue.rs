//! 单人进程内会话（`LocalConfig`）经 `MWD2` + `mw-net-glue::apply_world` 驱动掉落物的端到端验收。
//!
//! 覆盖：
//! - 活跃期 `MWD2` 将掉落物同步进 `mw-play` 平滑层与渲染实例；
//! - 全静止且 `MWW1` `News` 正常时进入 0 Hz 零请求休眠；
//! - 头顶 `[0,+1,0]` 与对角 `[1,+1,1]` 掉落物及合并视觉事件经 `apply_world` 正常换算。

use glam::Vec3;
use mw_items::PlayerInv;
use mw_net::{
    DropFrame, LocalConfig, NetSession, PlayerPose, RemoteChunkSource, SessionCmd, SessionEvent,
};
use mw_net_glue::{apply_world, Applied};
use mw_network::authority::{
    accounts_api::{Accounts, AuthError, Request, Session},
    hash_ticket, AuthorityConfig, AuthorityGrants, AuthorityService, CommandPerm, DropFeedEntry,
    DropFeedEvent,
};
use mw_play::{Mode, PackConfig, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord};
use std::sync::Arc;
use std::time::{Duration, Instant};

const TICKET: [u8; 32] = [17; 32];

struct Owner;

impl Accounts for Owner {
    fn authenticate(&self, _: &Request<'_>, _: Duration) -> Result<Session, AuthError> {
        Err(AuthError::Full)
    }
    fn resolve(&self, token_sha256: &[u8; 32]) -> Option<u64> {
        (*token_sha256 == hash_ticket(&TICKET)).then_some(1)
    }
    fn is_member(&self, player: u64) -> bool {
        player == 1
    }
    fn members(&self) -> Vec<u64> {
        vec![1]
    }
    fn name_of(&self, player: u64) -> Option<String> {
        self.is_member(player).then(|| "me".into())
    }
}

struct LocalRig {
    _tmp: tempfile::TempDir,
    auth: Arc<AuthorityService>,
    session: NetSession,
    game: VoxelGame,
    inv: PlayerInv,
}

impl LocalRig {
    fn open(seed: i64) -> Self {
        let tmp = tempfile::tempdir().expect("tempdir");
        let dir = tmp.path().join("world");
        mw_network::authority::create_world(&dir, seed).expect("create world");
        let floor = mw_save::read_world_meta(&dir)
            .expect("meta")
            .spawn
            .expect("spawn");
        let [x, y, z] = floor.map(|v| v as Coord);
        let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y + dy, z).chunk());
        let mut grants = AuthorityGrants::new();
        grants.set_owner_view([3, 2]);
        grants
            .open_to(Arc::new(Owner), near.into(), ["me".to_owned()])
            .expect("open_to");
        let grants_cmds = [
            CommandPerm::Give,
            CommandPerm::SetBlock,
            CommandPerm::Tp,
            CommandPerm::Creative,
        ];
        grants.grant_commands(mw_net::PlayerId(1), grants_cmds);
        let auth =
            AuthorityService::open(AuthorityConfig::from_saved(&dir, grants)).expect("open auth");
        let packs = auth.requirements().clone();
        let (source, req_rx) = RemoteChunkSource::pair();
        let game = VoxelGame::open_remote(
            &Models::default(),
            source.clone(),
            Vec3::ZERO,
            StreamConfig {
                radius_h: 2,
                radius_v: 2,
                threads: 2,
                ..Default::default()
            },
            mw_play::pack_config_from_requirements(&packs)
                .unwrap_or_else(|_| PackConfig::default()),
        )
        .expect("open_remote");
        let session = NetSession::connect_local(
            LocalConfig {
                service: auth.clone(),
                ticket: TICKET,
                expected_packs: packs,
            },
            game.registry_arc(),
            source,
            req_rx,
        );
        let items = game.shared_catalog().0;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        Self {
            _tmp: tmp,
            auth,
            session,
            game,
            inv,
        }
    }

    fn step_until(&mut self, timeout: Duration, mut pred: impl FnMut(&mut Self) -> bool) -> bool {
        let items = self.game.shared_catalog().0;
        let deadline = Instant::now() + timeout;
        let mut next_tick = Instant::now();
        while Instant::now() < deadline {
            if Instant::now() >= next_tick {
                let _ = self.auth.tick();
                next_tick = Instant::now() + Duration::from_millis(50);
            }
            for ev in self.session.poll_events() {
                if let Applied::Left(SessionEvent::Inventory { data, .. }) =
                    apply_world(&mut self.game, &self.session, ev, None)
                {
                    if let Ok(next) = mw_play::decode_server_inventory(&items, &data) {
                        self.inv = next;
                    }
                }
            }
            let mut survival = Survival {
                inv: &mut self.inv,
                items: &items,
                mode: Mode::Survival,
            };
            let _ = self
                .game
                .frame_with(&FrameInput::default(), 0.05, &mut survival);
            let p = self.game.player();
            self.session
                .set_pose(self.game.remote_ready().then(|| PlayerPose {
                    feet: p.body.pos.to_array(),
                    yaw: p.look.yaw.rem_euclid(std::f32::consts::TAU),
                    pitch: p.look.pitch,
                    crouching: p.body.crouching,
                    ..Default::default()
                }));
            self.session.set_loaded_chunks(self.game.loaded_chunks());
            if pred(self) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}

impl Drop for LocalRig {
    fn drop(&mut self) {
        self.auth.close();
    }
}

#[test]
fn local_host_mwd2_throws_updates_smooth_layer_and_sleeps_at_zero_hz() {
    let mut rig = LocalRig::open(20260);
    assert!(rig.step_until(Duration::from_secs(10), |r| r.game.remote_ready()));
    let items = rig.game.shared_catalog().0;
    let dirt_id = items.id("dirt").expect("dirt item");

    rig.session.send_server_command("/give dirt 8");
    assert!(rig.step_until(Duration::from_secs(10), |r| {
        r.inv
            .inv
            .slots()
            .iter()
            .flatten()
            .any(|s| s.item == dirt_id && s.count >= 8)
    }));

    let aim = rig.game.throw_aim();
    rig.session
        .send(SessionCmd::Throw {
            from: 0,
            count: 4,
            aim,
        })
        .expect("send throw");

    let mut saw_instance = false;
    assert!(rig.step_until(Duration::from_secs(10), |r| {
        let on_ground = r
            .game
            .loose_items()
            .any(|d| d.item == dirt_id.0 && d.count == 4);
        if on_ground && !r.game.drop_instances().is_empty() {
            saw_instance = true;
        }
        saw_instance
    }));

    // 等待掉落物落地休眠、BURST(400ms) 结束且 MWW1 News 保持健康后，确认进入 0 Hz 休眠。
    assert!(!rig.step_until(Duration::from_millis(2200), |_| false));
    let traffic = rig.session.traffic().expect("traffic");
    traffic.take();
    let quiet_end = Instant::now() + Duration::from_millis(900);
    while Instant::now() < quiet_end {
        let _ = rig.session.poll_events();
        std::thread::sleep(Duration::from_millis(20));
    }
    let seen = traffic.take();
    let drop_reqs = seen.get("drops").map_or(0, |t| t.requests);
    assert_eq!(
        drop_reqs, 0,
        "静止且 News 健康时 drops 应 0 Hz 休眠，实际={seen:?}"
    );
}

#[test]
fn apply_world_routes_mwd2_frames_for_overhead_and_diagonal_drops() {
    let mut rig = LocalRig::open(20261);
    assert!(rig.step_until(Duration::from_secs(10), |r| r.game.remote_ready()));
    let feet = rig.game.player().body.pos;
    let origin = BlockPos::new(
        feet.x.floor() as Coord,
        feet.y.floor() as Coord,
        feet.z.floor() as Coord,
    )
    .chunk();
    let mm = |cx, cy, cz, lx, ly, lz| {
        [
            (cx * 16 + lx) * 1000 + 500,
            (cy * 16 + ly) * 1000 + 500,
            (cz * 16 + lz) * 1000 + 500,
        ]
    };
    let overhead_mm = mm(origin.x, origin.y + 1, origin.z, 2, 2, 2);
    let diag_mm = mm(origin.x + 1, origin.y + 1, origin.z + 1, 3, 3, 3);
    let entry = |id, count, pos_mm, vel_mm_s| DropFeedEntry {
        id,
        item_slot: 0,
        count,
        pos_mm,
        vel_mm_s,
        age_ms: 100,
        flags: 0,
        impact_mm_s: None,
        space: None,
    };
    let frame = DropFrame {
        viewer_id: 1,
        dim: "base:overworld".to_owned(),
        now_ms: 5_000,
        rev: 100,
        event_seq: 1,
        full: true,
        active_moving: true,
        unchanged: false,
        items: vec!["base:stone".to_owned()],
        upserts: vec![
            entry(9001, 2, overhead_mm, [0, -1_500, 0]),
            entry(9002, 3, diag_mm, [200, -1_000, 200]),
        ],
        removed: Vec::new(),
        events: vec![DropFeedEvent::Merged {
            seq: 1,
            survivor_id: 9002,
            absorbed_id: 9003,
            pos_mm: diag_mm,
            space_id: None,
        }],
    };
    let applied = apply_world(
        &mut rig.game,
        &rig.session,
        SessionEvent::Drops(frame),
        None,
    );
    assert!(matches!(applied, Applied::Done));
    let stone_id = rig.game.shared_catalog().0.id("stone").expect("stone").0;
    let found: Vec<_> = rig
        .game
        .loose_items()
        .filter(|d| d.id == 9001 || d.id == 9002)
        .collect();
    assert_eq!(found.len(), 2, "头顶 [0,+1,0] 与对角 [1,+1,1] 掉落均应同步");
    assert!(found.iter().all(|d| d.item == stone_id));
    assert_eq!(
        rig.game.take_drop_visual_events().len(),
        1,
        "合并视觉事件应通过 glue 进入 mw-play"
    );
}
