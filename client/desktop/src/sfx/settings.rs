//! 音频设置同步：把设置页的音量、失焦静音与全景声模式写入混音器。

use mw_audio::{Channel, Mixer, SpatialMode};
use mw_ui::settings::audio::{SoundChannel, SpatialAudioMode};

/// 把界面层的空间音频模式映射到混音器的三维声场模式。
pub(super) fn spatial_mode(mode: SpatialAudioMode) -> SpatialMode {
    match mode {
        SpatialAudioMode::Auto => SpatialMode::Auto,
        SpatialAudioMode::Binaural => SpatialMode::Binaural,
        SpatialAudioMode::Surround => SpatialMode::Surround,
        SpatialAudioMode::Stereo => SpatialMode::Stereo,
    }
}

/// 将总音量、六通道音量、失焦静音与全景声模式同步到混音器。
pub(super) fn apply(mixer: &mut Mixer, settings: &mw_ui::Settings) {
    mixer.set_master(settings.master_volume);
    mixer.set_mute_unfocused(settings.audio.mute_unfocused);
    mixer.set_spatial_mode(spatial_mode(settings.audio.spatial_mode));
    for (ui_ch, audio_ch) in [
        (SoundChannel::Music, Channel::Music),
        (SoundChannel::Ambient, Channel::Ambient),
        (SoundChannel::Blocks, Channel::Blocks),
        (SoundChannel::Movement, Channel::Movement),
        (SoundChannel::Creatures, Channel::Creatures),
        (SoundChannel::Ui, Channel::Ui),
    ] {
        mixer.set_channel(audio_ch, settings.audio.channel_volume(ui_ch));
    }
}
