//! 远程联机接入、进服前必需玩法包握手、事件收取与操作转发。凭证只交给联机包，日志与错误消息不可包含密码或凭证。

mod login;
mod poll;
mod room;
mod vehicles;

pub(super) use login::{enter, last_login, server_modes};
pub(crate) use room::DirectTunnel;

use super::{gamepad, pacing, shell::Shell, wire::Wire, Play};
use crate::overlay::{NetAction, NetHudState, Overlay};
use crate::voxel_ui::VoxelUi;
use glam::{Vec2, Vec3};
use mw_net::{negotiate_server_packs, NetSession, RemoteChunkSource, RemoteConfig};
use mw_play::{pack_config_from_requirements, VoxelGame};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

pub(super) const LOADED_SYNC_INTERVAL: Duration = Duration::from_millis(250);

impl Play {
    #[allow(clippy::result_large_err)] // 失败时原样归还窗口外壳以返回标题界面
    pub(super) fn open_remote(
        mut shell: Shell,
        mut cfg: RemoteConfig,
        tunnel: Option<DirectTunnel>,
        tier: mw_graphics::voxel::pack::Tier,
    ) -> Result<Self, (Shell, String)> {
        let settings = crate::storage::load_settings().0;
        let (budget, view_cfg) = pacing::requested_view(&settings);
        let radius_h = view_cfg.radius_h;
        let setup = (|| -> Result<_, String> {
            let appearance = crate::voxel_pack::pack_dir()
                .and_then(|p| p.file_name().and_then(|n| n.to_str()).map(str::to_owned));
            // 进服前先完成必需玩法包清单握手，再按服务端权威清单构造客户端配置。
            let (_transport, server_req) = negotiate_server_packs(&cfg, appearance.as_deref())?;
            let pack_cfg = pack_config_from_requirements(&server_req)?;
            cfg.expected_packs = server_req;
            cfg.appearance_pack = appearance;

            let (models, problems, icons) = crate::voxel_pack::models_and_icons();
            problems.iter().for_each(|p| eprintln!("{p}"));
            let (source, req_rx) = RemoteChunkSource::pair();
            let game = VoxelGame::open_remote_with_budget(
                &models,
                source.clone(),
                Vec3::ZERO,
                view_cfg,
                pack_cfg,
                budget,
            )?;
            let mut overlay = Overlay::new(None);
            let pack = crate::voxel_pack::pack_dir();
            // 默认设备沿用 `start_audio`（等价 `start_audio_with_device(pack, None)`），避免改动 PR #2905 占用的 `overlay/mod.rs`。
            match settings.output_device.as_deref() {
                Some(dev) => overlay.start_audio_with_device(pack, Some(dev)),
                None => overlay.start_audio(pack),
            }
            overlay.net = Some(NetHudState::connecting());
            let mut vui = VoxelUi::in_world(&game)?;
            vui.ui.enable_background_icons();
            vui.ui.prepare_assets(shell.gui.egui_ctx(), || icons);
            let shaders =
                super::shaders::Shaders::start(shell.gpu.as_mut(), &game, tier, settings.shaders)?;
            let session = NetSession::connect_with_source_and_netsim(
                cfg,
                game.registry_arc(),
                source,
                req_rx,
                crate::probe::netsim_control(),
            );
            Ok((game, overlay, vui, shaders, session))
        })();
        let (game, mut overlay, vui, shaders, session) = match setup {
            Ok(ready) => ready,
            Err(e) => return Err((shell, e)),
        };
        shell.start_world_view(radius_h);
        let (window, gui, gpu, pacer, _shell_sfx) = shell.into_parts_with_sfx();
        overlay.sfx.apply_settings(&settings);
        let focused = window.has_focus();
        overlay.sfx.set_focused(focused);
        window.request_redraw();
        let rigs = crate::moving::stock::Stock::begin(&game);
        let now = Instant::now();
        crate::trace::entered();
        let (hotbar_presets, preset_note) = crate::storage::load_hotbar_presets();
        let mut play = Self {
            feed: Default::default(),
            window,
            gui,
            gpu,
            render_completion: Default::default(),
            world: None,
            game,
            vui,
            notices: mw_ui::NoticeQueue::new(),
            keys: HashSet::new(),
            last: now,
            pacer,
            display: Default::default(),
            present: String::new(),
            shaders,
            generation: Default::default(),
            weather: Default::default(),
            particles: Default::default(),
            blasts: Default::default(),
            hurt: Default::default(),
            moving: crate::moving::Moving::stocked(rigs),
            hand: crate::hand::Hand::with_shelf(crate::hand::shelf::Shelf::open()),
            start: now,
            locked: false,
            mouse: Vec2::ZERO,
            scroll: 0,
            slot: None,
            attack: false,
            attack_pressed: false,
            shot: false,
            pick: false,
            pick_data: false,
            hotbar_presets,
            using: false,
            use_pressed: false,
            holding: String::new(),
            overlay,
            cursor_state: super::cursor::CursorState::new(focused),
            ime: false,
            sprint_tap: false,
            input: Default::default(),
            looked_at: None,
            extensions: crate::extensions::build(),
            interact_item: None,
            preedit: false,
            touch: Default::default(),
            cursor: (0., 0.),
            left_down: false,
            leave: false,
            perf: false,
            pad: gamepad::GamepadInput::new(),
            pad_ui: Vec::new(),
            net: Some(session),
            host: None,
            lan: Default::default(),
            _relay_tunnel: tunnel,
            entry_commands: Vec::new(),
            #[cfg(feature = "trials")]
            tour: None,
            peers: Default::default(),
            last_loaded_sync: now - LOADED_SYNC_INTERVAL,
            remote_inv: Default::default(),
            quest_link: Default::default(),
            thread_auto: settings.thread_auto,
            command: Default::default(),
            #[cfg(feature = "factory")]
            demo: None,
            #[cfg(feature = "factory")]
            demo_key_up: None,
        };
        crate::diag::set_world_meta("remote", false, play.game.enabled_modules());
        let _ = preset_note;
        play.notices.extend(play.vui.take_notices(), now);
        play.init_settings();
        play.sync_cursor();
        Ok(play)
    }

    /// 用当前会话做一次界面转发，攒下的提示随后显示。没有会话时返回 `None`。
    pub(super) fn wire<R>(&mut self, f: impl FnOnce(&mut Wire) -> R) -> Option<R> {
        let mut notices = Vec::new();
        let out = f(&mut Wire {
            session: self.net.as_ref()?,
            vui: &mut self.vui,
            game: &mut self.game,
            inv: &mut self.remote_inv,
            notices: &mut notices,
        });
        for note in notices {
            self.push_notice(note);
        }
        Some(out)
    }

    pub(super) fn forward_remote_edit(&mut self) {
        self.forward_remote_select();
        // 先交这一帧的位姿再发命令：右键要带上按下时是否潜行。
        self.peers.send(&self.game, self.net.as_ref());
        let Some(session) = &self.net else { return };
        self.game.send_remote_edits(|pos, block, click| {
            let pos = [pos.x, pos.y, pos.z];
            mw_net_glue::send_edit(session, pos, block, click).map(|key| key.0)
        });
        mw_net_glue::note_edits(&mut self.game, session);
    }

    /// 记下攻击键或使用键刚按下，供操作追踪算从按键到发出的时间。
    pub(super) fn note_press(&self, action: mw_ui::Action) {
        use mw_net::optrace::Button;
        let button = match action {
            mw_ui::Action::Attack => Button::Primary,
            mw_ui::Action::Use => Button::Secondary,
            _ => return,
        };
        if let Some(session) = &self.net {
            session.ops().pressed(button);
        }
    }

    pub(super) fn handle_net_action(&mut self, action: NetAction) {
        match action {
            NetAction::Reconnect => {
                self.overlay.sfx.play_ui(mw_ui::UiSound::Click);
                if let Some(session) = &self.net {
                    session.reconnect();
                }
            }
            NetAction::ReturnToTitle => {
                self.overlay.sfx.play_ui(mw_ui::UiSound::Back);
                self.save_on_exit();
                self.leave = true;
            }
        }
    }
}
