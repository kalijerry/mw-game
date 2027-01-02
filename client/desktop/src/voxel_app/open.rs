//! 开局：打开世界，在已有窗口上装配叠层与界面。

use super::{Play, Shell};
use crate::{overlay::Overlay, voxel_ui::VoxelUi};
use glam::Vec2;
use mw_play::VoxelGame;
use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant},
};

use super::{gamepad, shaders};

impl Shell {
    /// 本地开局和远程进服共用。先结束上一局的临时对照，再按当前设置计算雾距。
    pub(super) fn start_world_view(&mut self, radius_h: i32) {
        crate::far_options::new_session();
        self.gpu.fit_fog(radius_h);
    }
}

impl Play {
    /// 把已装配完毕的世界、音频、界面与着色器打包为可玩的 `Play`，并重置局内计时。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn assemble(
        mut shell: Shell,
        world: Option<PathBuf>,
        game: VoxelGame,
        overlay: Overlay,
        vui: VoxelUi,
        shaders: shaders::Shaders,
        radius_h: i32,
        thread_auto: bool,
    ) -> Self {
        shell.start_world_view(radius_h);
        let (window, gui, gpu, pacer) = shell.into_parts();
        let focused = window.has_focus();
        window.request_redraw();
        let now = Instant::now();
        crate::trace::entered();
        let (hotbar_presets, preset_note) = crate::storage::load_hotbar_presets();
        let mut play = Self {
            feed: Default::default(),
            window,
            gui,
            gpu,
            render_completion: Default::default(),
            world,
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
            moving: Default::default(),
            hand: Default::default(),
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
            net: None,
            host: None,
            lan: Default::default(),
            _relay_tunnel: None,
            entry_commands: Vec::new(),
            #[cfg(feature = "trials")]
            tour: None,
            peers: Default::default(),
            last_loaded_sync: now,
            remote_inv: Default::default(),
            quest_link: Default::default(),
            thread_auto,
            command: Default::default(),
            #[cfg(feature = "factory")]
            demo: None,
            #[cfg(feature = "factory")]
            demo_key_up: None,
        };
        crate::diag::set_world_meta("local", true, play.game.enabled_modules());
        play.notices.extend(play.vui.take_notices(), now);
        if let Some(err) = preset_note {
            play.push_notice_for(err, Duration::from_secs(6));
        }
        let undrawn = play.game.undrawn_machines();
        if undrawn > 0 {
            let count = undrawn.to_string();
            let text = mw_ui::i18n::tr_args("desk.pack.stale", &[("count", &count)]);
            play.push_notice_for(text, Duration::from_secs(30));
        }
        let gpu = play.gpu.as_wgpu_mut();
        let note = gpu.and_then(|g| g.voxels()?.0.atlas_note().map(String::from));
        if let Some(note) = note {
            play.push_notice_for(note, Duration::from_secs(30));
        }
        play.init_settings();
        play.sync_cursor();
        play
    }
}
