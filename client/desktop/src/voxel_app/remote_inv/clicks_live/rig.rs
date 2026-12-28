//! 进程内服务端加桌面端界面的台架：每帧收服务端事件、走一帧游戏、把鼠标事件交给界面、
//! 再走桌面端的转发。世界只由 [`Rig::beats`] 推进。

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
use mw_ui::Screen;
use mw_world::{BlockPos, BlockRegistry, Coord};
use std::sync::Arc;
use std::time::{Duration, Instant};

mod world;
pub(super) use world::*;

const TICKET: [u8; 32] = [47; 32];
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
    /// 下一帧要交给界面的鼠标和文字事件。
    events: Vec<egui::Event>,
    eye: Vec3,
    /// 界面时间，秒。每帧跳半秒，连着两次点击不会并成双击。
    clock: f64,
    origin: [Coord; 3],
    /// 界面给出的提示和服务端拒绝的说明。
    pub notices: Vec<String>,
    _dir: tempfile::TempDir,
}

impl Rig {
    /// 建一个新世界并接上，房主开着作弊（布景用指令）。
    pub fn open() -> Self {
        let dir = tempfile::tempdir().unwrap();
        mw_local_host::create_world(dir.path(), 2026).unwrap();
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
        // 固定缩放并给够宽度：两侧栏放得下，中间窗口就停在正中，窗口里的矩形即屏幕位置。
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
            eprintln!(
                "DBG ev {}",
                format!("{ev:?}").chars().take(100).collect::<String>()
            );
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

    /// 走一帧。窗口开着时游戏收不到按键，和桌面端一样。
    pub fn frame(&mut self, input: FrameInput) {
        self.receive();
        let out = self.vui.frame(&mut self.game, &input, DT);
        if input.use_pressed {
            eprintln!(
                "DBG use target={:?} held={:?} furnace={:?}",
                out.target.map(|h| h.cell),
                self.vui.ui.with_survival(|s| s.inv.held().is_some()),
                out.furnace
            );
        }
        self.eye = out.camera.eye.as_vec3();
        self.clock += 0.5;
        let raw = egui::RawInput {
            time: Some(self.clock),
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            events: std::mem::take(&mut self.events),
            ..Default::default()
        };
        // 和桌面端走同一个入口：箱子窗口要借出容器才画得出来。
        let _ = self
            .vui
            .run(&mut self.game, &self.egui, raw, &|_: &egui::Context| {});
        for action in self.vui.take_actions() {
            self.vui.vault_action(&mut self.game, &action);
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
        // 和桌面端一样每帧问载具：进场时客户端要等到这份回话才放开移动。
        self.session.ask_vehicles(self.game.vehicle_ask());
        self.session.steer(self.game.helm_ask());
        // 挖放也照桌面端的顺序发出去：先选格，再发改动。
        if let Some(cmd) = self.game.remote_select_cmd() {
            self.session.send(mw_net_glue::session_cmd(cmd));
        }
        let session = &self.session;
        self.game.send_remote_edits(|pos, block, click| {
            let cmd = mw_net_glue::edit_cmd([pos.x, pos.y, pos.z], block, click);
            session.send(cmd).map(|key| key.0)
        });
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

    /// 服务端走 `n` 拍。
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

    /// 准星移到相对出生点的一点上，看到视角真的转过去才返回：客户端在等服务端回话
    /// （进场、挪位置之后）时整帧不收输入，机器慢时只转几帧会落空。
    pub fn aim(&mut self, rel: [f32; 3]) {
        let [x, y, z] = self.origin;
        let point = Vec3::new(x as f32, y as f32, z as f32) + Vec3::from_array(rel);
        self.until("视角转过去", |r| {
            let player = r.game.player();
            let to = point - r.eye;
            let yaw = to.x.atan2(-to.z);
            let pitch = to.y.atan2(to.x.hypot(to.z));
            let turn = std::f32::consts::TAU;
            let dyaw = (yaw - player.look.yaw + turn / 2.0).rem_euclid(turn) - turn / 2.0;
            let dpitch = player.look.pitch - pitch;
            if dyaw.abs() < 0.01 && dpitch.abs() < 0.01 {
                return true;
            }
            let delta = Vec2::new(dyaw, dpitch) / player.cfg.sensitivity;
            r.frame(FrameInput {
                mouse_delta: delta,
                ..Default::default()
            });
            false
        });
    }

    /// 在世界里按一下右键。
    pub fn right_click(&mut self) {
        self.frame(FrameInput {
            use_pressed: true,
            use_held: true,
            ..Default::default()
        });
        self.frame(FrameInput::default());
    }

    /// 在窗口里左键点 `rect` 的正中。
    pub fn click(&mut self, rect: mw_ui::Rect) {
        let k = self.vui.ui.scale();
        let pos = egui::pos2((rect.x + rect.w / 2.0) * k, (rect.y + rect.h / 2.0) * k);
        self.events.push(egui::Event::PointerMoved(pos));
        self.frame(FrameInput::default());
        for pressed in [true, false] {
            self.events.push(egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            self.frame(FrameInput::default());
        }
    }

    /// 在有焦点的输入框里打字。
    pub fn type_text(&mut self, text: &str) {
        self.events.push(egui::Event::Text(text.to_owned()));
        self.frame(FrameInput::default());
    }

    pub fn close_window(&mut self) {
        for pressed in [true, false] {
            self.events.push(egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            self.frame(FrameInput::default());
        }
        self.until("关窗", |r| matches!(r.vui.ui.ui.screen, Screen::Hud));
    }
}
