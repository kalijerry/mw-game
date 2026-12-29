//! 8 种远程号角注册与远距播放入口。

use super::Sfx;
use mw_audio::{Channel, HornCall, Mixer, SoundDef};

/// 将全部 8 种远程号角登记进混音器开放表。
pub(super) fn register(mixer: &mut Mixer) {
    let reg = mixer.registry_mut();
    for horn in HornCall::ALL {
        let id = horn.id();
        if reg.get(&id).is_some() {
            continue;
        }
        let mut def = SoundDef::new(id, Channel::Blocks);
        def.cooldown_ms = 250;
        def.max_distance = Some(HornCall::MAX_DISTANCE);
        let _ = reg.register(def);
    }
}

impl Sfx {
    /// 播放指定远程号角（支持 256 格远距空间衰减与字幕方位指示）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn play_horn_call(&mut self, horn: HornCall, at: Option<[f64; 3]>) -> bool {
        let id = horn.id();
        self.mixer
            .emit_id(&id, Channel::Blocks, at, 1.0, 1.0, &mut self.backend)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sfx::{Sfx, Silent};
    use mw_audio::{SoundTable, SubtitleDir};
    use mw_ui::Settings;

    #[test]
    fn eight_horns_play_with_long_range_and_directional_subtitles() {
        let mut sfx = Sfx::new(SoundTable::default(), Box::new(Silent));
        let mut s = Settings::default();
        s.audio.subtitles = true;
        sfx.apply_settings(&s);
        sfx.mixer.set_listener(Some([0.0, 64.0, 0.0]));
        sfx.mixer.set_look(0.0, 0.0);

        for (i, horn) in HornCall::ALL.into_iter().enumerate() {
            let x = if i % 2 == 0 { -120.0 } else { 120.0 };
            assert!(sfx.play_horn_call(horn, Some([x, 64.0, 0.0])));
            sfx.flush_subtitles(16);
            let last = sfx.subtitles().back().expect("字幕应记录号角");
            assert_eq!(last.id, horn.id());
            assert_eq!(
                last.dir,
                if x < 0.0 {
                    SubtitleDir::Left
                } else {
                    SubtitleDir::Right
                }
            );
            sfx.mixer.tick(3_100);
        }
        assert!(!sfx.play_horn_call(HornCall::DawnCall, Some([300.0, 64.0, 0.0])));
    }
}
