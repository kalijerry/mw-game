//! 音频设置同步：把设置页的音量、失焦静音、全景声模式与单独静音集合写入混音器，
//! 并向界面提供内置声音清单、最近听到列表与试听入口。

use super::Sfx;
use mw_audio::{all_sounds, Channel, Mixer, PreviewBlocked, SpatialMode};
use mw_ui::settings::audio::{SoundChannel, SpatialAudioMode};
use mw_ui::SoundCatalogItem;

/// 把界面层的空间音频模式映射到混音器的三维声场模式。
pub(super) fn spatial_mode(mode: SpatialAudioMode) -> SpatialMode {
    match mode {
        SpatialAudioMode::Auto => SpatialMode::Auto,
        SpatialAudioMode::Binaural => SpatialMode::Binaural,
        SpatialAudioMode::Surround => SpatialMode::Surround,
        SpatialAudioMode::Stereo => SpatialMode::Stereo,
    }
}

/// 界面通道映射到混音器通道。
pub(super) fn audio_channel(ch: SoundChannel) -> Channel {
    match ch {
        SoundChannel::Music => Channel::Music,
        SoundChannel::Ambient => Channel::Ambient,
        SoundChannel::Blocks => Channel::Blocks,
        SoundChannel::Movement => Channel::Movement,
        SoundChannel::Creatures => Channel::Creatures,
        SoundChannel::Ui => Channel::Ui,
    }
}

/// 混音器通道映射到界面通道。
pub(super) fn ui_channel(ch: Channel) -> SoundChannel {
    match ch {
        Channel::Music => SoundChannel::Music,
        Channel::Ambient => SoundChannel::Ambient,
        Channel::Blocks => SoundChannel::Blocks,
        Channel::Movement => SoundChannel::Movement,
        Channel::Creatures => SoundChannel::Creatures,
        Channel::Ui => SoundChannel::Ui,
    }
}

/// 将试听被拦截的原因转换成给玩家看的本地化提示。
fn preview_notice(block: PreviewBlocked) -> String {
    match block {
        PreviewBlocked::MasterZero => mw_ui::i18n::tr("settings.mute.err_master_zero"),
        PreviewBlocked::Unfocused => mw_ui::i18n::tr("settings.mute.err_unfocused"),
        PreviewBlocked::ChannelZero(ch) => {
            let name = ui_channel(ch).label();
            mw_ui::i18n::tr_args("settings.mute.err_channel_zero", &[("channel", &name)])
        }
    }
}

/// 将总音量、六通道音量、失焦静音、全景声模式与单独静音集合同步到混音器。
pub(super) fn apply(mixer: &mut Mixer, settings: &mw_ui::Settings) {
    mixer.set_master(settings.master_volume);
    mixer.set_mute_unfocused(settings.audio.mute_unfocused);
    mixer.set_spatial_mode(spatial_mode(settings.audio.spatial_mode));
    for ui_ch in SoundChannel::ALL {
        mixer.set_channel(audio_channel(ui_ch), settings.audio.channel_volume(ui_ch));
    }
    mixer.set_muted_sounds(settings.audio.muted_sounds.iter());
}

impl Sfx {
    /// 返回全部内置声音的清单，供单独静音列表展示。
    pub fn sound_catalog() -> Vec<SoundCatalogItem> {
        all_sounds()
            .into_iter()
            .map(|info| SoundCatalogItem {
                id: info.id,
                channel: ui_channel(info.channel),
                name: info.name,
            })
            .collect()
    }

    /// 返回混音器最近听到的声音列表（最近排最前，包含已静音的声音）。
    pub fn recent_sounds(&self) -> Vec<(String, SoundChannel)> {
        self.mixer
            .recent_entries()
            .into_iter()
            .map(|(id, ch)| (id, ui_channel(ch)))
            .collect()
    }

    /// 试听指定声音：忽略单独静音和冷却，仍受总音量和分类音量控制；音量为 0 时返回提示。
    pub fn preview_sound(&mut self, id: &str, fallback_channel: SoundChannel) -> Option<String> {
        self.mixer
            .preview_id(id, audio_channel(fallback_channel), &mut self.backend)
            .err()
            .map(preview_notice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_audio::{Backend, Cue, Play, Sound, SoundTable, Surface};
    use mw_ui::Settings;
    use std::{cell::RefCell, rc::Rc};

    struct Log(Rc<RefCell<Vec<Play>>>);
    impl Backend for Log {
        fn play(&mut self, p: &Play) {
            self.0.borrow_mut().push(p.clone());
        }
    }

    #[test]
    fn apply_syncs_muted_sounds_and_preview_reports_zero_volume() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut sfx = Sfx::new(SoundTable::default(), Box::new(Log(log.clone())));
        assert!(Sfx::sound_catalog()
            .iter()
            .any(|i| i.id == "base:step.stone"));

        let mut s = Settings::default();
        s.audio.set_sound_muted("base:step.stone", true);
        sfx.apply_settings(&s);
        sfx.emit(Cue::new(Sound::Step(Surface::Stone)));
        sfx.emit(Cue::new(Sound::Step(Surface::Dirt)));
        assert_eq!(log.borrow().len(), 1);
        assert_eq!(log.borrow()[0].id, "base:step.dirt");
        assert_eq!(sfx.recent_sounds()[0].0, "base:step.dirt");
        assert_eq!(sfx.recent_sounds()[1].0, "base:step.stone");

        assert_eq!(
            sfx.preview_sound("base:step.stone", SoundChannel::Movement),
            None
        );
        assert_eq!(log.borrow().len(), 2);
        assert_eq!(log.borrow()[1].id, "base:step.stone");

        s.audio.set_channel_volume(SoundChannel::Movement, 0.0);
        sfx.apply_settings(&s);
        assert!(sfx
            .preview_sound("base:step.stone", SoundChannel::Movement)
            .is_some());

        s.master_volume = 0.0;
        sfx.apply_settings(&s);
        assert!(sfx
            .preview_sound("base:step.stone", SoundChannel::Movement)
            .is_some());

        s.master_volume = 1.0;
        s.audio.set_channel_volume(SoundChannel::Movement, 1.0);
        s.audio.mute_unfocused = true;
        sfx.apply_settings(&s);
        sfx.set_focused(false);
        assert!(sfx
            .preview_sound("base:step.stone", SoundChannel::Movement)
            .is_some());
    }
}
