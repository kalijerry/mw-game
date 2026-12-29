//! 动态背景配乐桌面接入：登记 11 种原创配乐并按菜单/生态/维度/水下/首领战驱动调度器。

use mw_audio::{
    Backend, Channel, Mixer, MusicEvent, MusicMood, MusicScheduler, SoundDef,
    DEFAULT_MUSIC_FADE_MS, DEFAULT_MUSIC_GAP_MS,
};

/// 将全部原创配乐情绪登记进混音器开放登记表。
pub(super) fn register(mixer: &mut Mixer) {
    let reg = mixer.registry_mut();
    for mood in MusicMood::ALL {
        let id = mood.id();
        if reg.get(&id).is_some() {
            continue;
        }
        let mut def = SoundDef::new(id, Channel::Music);
        def.cooldown_ms = 250;
        let _ = reg.register(def);
    }
}

/// 桌面端配乐调度包装。
pub(super) struct MusicHost {
    scheduler: MusicScheduler,
    in_menu: bool,
}

impl Default for MusicHost {
    fn default() -> Self {
        Self {
            scheduler: MusicScheduler::new(DEFAULT_MUSIC_GAP_MS, DEFAULT_MUSIC_FADE_MS),
            in_menu: false,
        }
    }
}

impl MusicHost {
    /// 设置当前是否处于主菜单。
    pub(super) fn set_menu_mode(&mut self, in_menu: bool) {
        self.in_menu = in_menu;
    }

    /// 同步设置页的曲间静音间隔（秒 → 毫秒）。
    pub(super) fn set_gap_secs(&mut self, gap_secs: u32) {
        self.scheduler.set_gap_ms(gap_secs.saturating_mul(1_000));
    }

    /// 推进一帧配乐状态机并在需要时通过 `Channel::Music` 触发原创乐句。
    pub(super) fn update(
        &mut self,
        dt_ms: u32,
        target: MusicMood,
        mixer: &mut Mixer,
        backend: &mut dyn Backend,
    ) {
        if let Some(MusicEvent::Play {
            id, gain, pitch, ..
        }) = self.scheduler.tick(dt_ms, target)
        {
            mixer.emit_id(&id, Channel::Music, None, gain, pitch, backend);
        }
    }

    /// 标题菜单场景推进。
    pub(super) fn update_menu(&mut self, dt_ms: u32, mixer: &mut Mixer, backend: &mut dyn Backend) {
        if self.in_menu {
            self.update(dt_ms, MusicMood::MainMenu, mixer, backend);
        }
    }
}
