//! 进程内服务端加桌面端界面的工厂窗口台架：完整走 `VoxelUi::run`、`UiAction` 分发与 `Wire::forward`。

use super::super::RemoteInv;
use crate::voxel_app::wire::{Handled, Wire};
use crate::voxel_ui::VoxelUi;
use glam::{Vec2, Vec3};
use mw_net::{LocalConfig, NetSession, PlayerPose, RemoteChunkSource, SessionEvent};
use mw_net_glue::{apply_world, Applied};
use mw_network::authority::{AuthorityConfig, AuthorityGrants, AuthorityService, OWNER};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_ui::UiAction;
use mw_world::{BlockPos, BlockRegistry, Coord};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod ui;

const TICKET: [u8; 32] = [59; 32];
const DT: f32 = 0.05;
const PATIENCE: Duration = Duration::from_secs(60);
const SCREEN: egui::Vec2 = egui::vec2(2560.0, 1440.0);

pub(super) struct Rig {
    auth: Arc<AuthorityService>,
    session: NetSession,
    pub game: VoxelGame,
    pub vui: VoxelUi,
    inv: RemoteInv,
    egui: egui::Context,
    pub(super) events: Vec<egui::Event>,
    eye: Vec3,
    clock: f64,
    origin: [Coord; 3],
    pub notices: Vec<String>,
    /// 最近一帧 `egui` 产出的图形（用来找外部弹窗按钮位置）。
    pub shapes: Vec<egui::epaint::ClippedShape>,
    _dir: tempfile::TempDir,
}

impl Rig {
    pub fn open(seed: i64) -> Self {
        let dir = tempfile::tempdir().unwrap();
        mw_local_host::create_world(dir.path(), seed).unwrap();
        let meta = mw_save::read_world_meta(dir.path()).unwrap();
        let origin = meta.spawn.expect("出生点").map(|v| v as Coord);
        let [x, y, z] = origin;
        let near = [-1, 0, 2].map(|dy| BlockPos::new(x, y + dy, z).chunk());
        let grants = AuthorityGrants::for_owner(&TICKET, "me", near.into()).unwrap();
        grants.set_host(OWNER, true);
        let auth = AuthorityService::open(AuthorityConfig::from_saved(dir.path(), grants)).unwrap();
        let packs = auth.requirements().clone();
        let (source, wanted) = RemoteChunkSource::pair();
        let view = StreamConfig {
            radius_h: 2,
            radius_v: 1,
            threads: 1,
            ..StreamConfig::default()
        };
        let config = mw_play::pack_config_from_requirements(&packs).unwrap();
        let game = VoxelGame::open_remote(
            &Default::default(),
            source.clone(),
            Vec3::ZERO,
            view,
            config,
        )
        .unwrap();
        let local = LocalConfig {
            service: auth.clone(),
            ticket: TICKET,
            expected_packs: packs,
        };
        let session = NetSession::connect_local(local, game.registry_arc(), source, wanted);
        let mut vui = VoxelUi::new(&game).unwrap();
        vui.set_online(true);
        vui.ui.ui.settings.gui_scale = 2.0;
        let mut rig = Self {
            auth,
            session,
            game,
            vui,
            inv: RemoteInv::default(),
            egui: egui::Context::default(),
            events: Vec::new(),
            eye: Vec3::ZERO,
            clock: 0.0,
            origin,
            notices: Vec::new(),
            shapes: Vec::new(),
            _dir: dir,
        };
        rig.until("进世界", |r| {
            r.game.remote_ready() && r.game.block(r.at([0, -1, 0])).is_some()
        });
        rig
    }

    pub fn at(&self, [dx, dy, dz]: [i32; 3]) -> BlockPos {
        let [x, y, z] = self.origin;
        BlockPos::new(x, y, z).offset([dx, dy, dz])
    }

    fn receive(&mut self) {
        for ev in self.session.poll_events() {
            let open = self.vui.open_box_pos();
            let Applied::Left(ev) = apply_world(&mut self.game, &self.session, ev, open) else {
                continue;
            };
            if let SessionEvent::CommandErr { error, .. } = &ev {
                self.notices.push(error.clone());
            }
            let handled = Wire {
                session: &self.session,
                vui: &mut self.vui,
                game: &mut self.game,
                inv: &mut self.inv,
                notices: &mut self.notices,
            }
            .handle(ev);
            if let Handled::Left(SessionEvent::StateChanged(state)) = handled {
                assert!(
                    !matches!(state, mw_net::SessionState::Disconnected { .. }),
                    "{state:?}"
                );
            }
        }
    }

    fn dispatch(&mut self, action: UiAction) {
        match action {
            UiAction::ApplyLists(c) => {
                let note = self.vui.apply_lists(&mut self.game, c);
                self.notices.push(note);
            }
            UiAction::ApplyForm(c) => {
                let note = self.vui.apply_form(&mut self.game, c);
                self.notices.push(note);
            }
            UiAction::ApplyRoute(c) => {
                let note = self.vui.apply_route(&mut self.game, c);
                self.notices.push(note);
            }
            UiAction::Frequency { pos, spec } => {
                if !self.vui.apply_frequency(&mut self.game, pos, spec) {
                    self.notices.push(mw_ui::i18n::tr("ui.freq.failed"));
                }
            }
            _ => {}
        }
    }

    pub fn frame(&mut self, input: FrameInput) {
        self.receive();
        let out = self.vui.frame(&mut self.game, &input, DT);
        self.eye = out.camera.eye.as_vec3();
        self.clock += 0.5;
        let raw = egui::RawInput {
            time: Some(self.clock),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events: std::mem::take(&mut self.events),
            ..Default::default()
        };
        let full = self.vui.run(&mut self.game, &self.egui, raw, &|_| {});
        self.shapes = full.shapes;
        for action in self.vui.take_actions() {
            self.dispatch(action);
        }
        if !self.game.remote_ready() {
            return;
        }
        let player = self.game.player();
        self.session.set_pose(Some(PlayerPose {
            feet: player.body.pos.to_array(),
            yaw: player.look.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.look.pitch,
            crouching: player.body.crouching,
            prone: player.body.prone,
            swinging: false,
            ..Default::default()
        }));
        self.session.set_loaded_chunks(self.game.loaded_chunks());
        self.session.ask_vehicles(self.game.vehicle_ask());
        self.session.steer(self.game.helm_ask());
        Wire {
            session: &self.session,
            vui: &mut self.vui,
            game: &mut self.game,
            inv: &mut self.inv,
            notices: &mut self.notices,
        }
        .forward(DT);
        std::thread::sleep(Duration::from_millis(2));
    }

    pub fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        while !done(self) {
            assert!(
                Instant::now() < deadline,
                "等待超时：{what}；提示：{:?}",
                self.notices
            );
            self.frame(FrameInput::default());
        }
    }

    pub fn beats(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(FrameInput::default());
            self.auth.tick().expect("推进");
        }
    }

    pub fn command(&mut self, line: String, done: impl FnMut(&mut Self) -> bool) {
        let what = line.clone();
        self.session.send_server_command(line);
        self.until(&what, done);
    }

    pub fn set_block(&mut self, rel: [i32; 3], block: &str) {
        let pos = self.at(rel);
        let id = self.game.registry().lookup(block).expect(block);
        if self.game.block(pos) != Some(id) {
            let line = format!("/setblock {} {} {} {block}", pos.x, pos.y, pos.z);
            self.command(line, |r| r.game.block(pos) == Some(id));
        }
    }

    pub fn clear_stage(&mut self) {
        for dx in -3..=3 {
            for dz in -2..=4 {
                for dy in 0..3 {
                    self.set_block([dx, dy, dz], "base:air");
                }
                self.set_block([dx, -1, dz], "base:stone");
            }
        }
        self.beats(4);
    }

    pub fn count(&mut self, key: &str) -> u32 {
        let item = self.game.items().id(key).expect(key);
        self.vui.ui.with_survival(|s| s.inv.inv.count(item))
    }

    pub fn hold(&mut self, key: &str, count: u32) {
        let item = self.game.items().id(key).expect(key);
        let want = self.count(key) + count;
        if self.count(key) < count {
            self.command(format!("/give {key} {count}"), |r| r.count(key) >= want);
        }
        let slot = self
            .vui
            .ui
            .with_survival(|s| (0..9).find(|&i| s.inv.inv.get(i).is_some_and(|st| st.item == item)))
            .expect("在快捷栏里");
        self.frame(FrameInput {
            slot_key: Some(slot),
            ..Default::default()
        });
        self.beats(2);
    }

    pub fn empty_hand(&mut self) {
        let slot = self
            .vui
            .ui
            .with_survival(|s| (0..9).find(|&i| s.inv.inv.get(i).is_none()))
            .expect("有空格");
        self.frame(FrameInput {
            slot_key: Some(slot),
            ..Default::default()
        });
        self.beats(2);
    }
}
