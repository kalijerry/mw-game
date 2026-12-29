//! 音符盒空间音效登记与分派：复用 `Mixer::emit_id` 与开放 `SoundRegistry`，
//! 通过 `mw-audio` 程序合成器发声，并自动接入 3D 距离衰减与双耳空间化。

use mw_audio::{
    synth_note::INSTRUMENT_KEYS, synth_note_mobs::MOB_VOICE_KEYS, Backend, Channel, Mixer, SoundDef,
};
use mw_play::FxEvent;

/// 音符盒最大听距（格），与服务端同步听觉半径保持一致。
pub const RADIUS: f32 = 48.0;

/// 把 20 种乐器音色与 9 种生物头颅叫声登记进混音器开放表；已存在时静默跳过。
pub(super) fn register(mixer: &mut Mixer) {
    let reg = mixer.registry_mut();
    for key in INSTRUMENT_KEYS {
        let id = format!("base:note.{key}");
        if reg.get(&id).is_some() {
            continue;
        }
        let mut def = SoundDef::new(id, Channel::Blocks);
        def.cooldown_ms = 10;
        def.max_distance = Some(RADIUS);
        let _ = reg.register(def);
    }
    for key in MOB_VOICE_KEYS {
        let id = format!("base:note.{key}");
        if reg.get(&id).is_some() {
            continue;
        }
        let mut def = SoundDef::new(id, Channel::Creatures);
        def.cooldown_ms = 40;
        def.max_distance = Some(RADIUS);
        let _ = reg.register(def);
    }
}

/// 将 0..=24 半音换算为播放频率倍率（中心音 12 为 1.0）。
fn pitch_ratio(semitone: u8) -> f32 {
    2.0_f32.powf((f32::from(semitone.min(24)) - 12.0) / 12.0)
}

/// 音符盒演奏音效转发器。
#[derive(Default)]
pub(super) struct NoteSound;

impl NoteSound {
    /// 处理本帧 `FxEvent::NotePlay` 条目并通过 `Mixer` 发射带方位与距离衰减的声音。
    pub(super) fn update(
        &mut self,
        events: &[FxEvent],
        mixer: &mut Mixer,
        backend: &mut dyn Backend,
    ) {
        for ev in events {
            let FxEvent::NotePlay {
                at, voice, pitch, ..
            } = ev
            else {
                continue;
            };
            let is_mob = voice.starts_with("mob_");
            let id = format!("base:note.{voice}");
            let channel = if is_mob {
                Channel::Creatures
            } else {
                Channel::Blocks
            };
            let ratio = if is_mob { 1.0 } else { pitch_ratio(*pitch) };
            mixer.emit_id(&id, channel, Some(*at), 1.0, ratio, backend);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_audio::{Recorder, SoundTable, SpatialMode};

    #[test]
    fn emits_registered_instruments_and_mob_heads_with_binaural_attenuation() {
        let mut mixer = Mixer::new(SoundTable::default());
        register(&mut mixer);
        mixer.set_listener(Some([0.0, 64.0, 0.0]));
        mixer.set_look(0.0, 0.0);
        mixer.set_spatial_mode(SpatialMode::Binaural);

        let mut rec = Recorder::default();
        let mut notes = NoteSound;
        let events = [
            FxEvent::NotePlay {
                at: [10.0, 64.0, 0.0],
                voice: "copper_horn_2".into(),
                pitch: 24,
                color: [1.0, 0.5, 0.5],
            },
            FxEvent::NotePlay {
                at: [-10.0, 64.0, 0.0],
                voice: "mob_warden".into(),
                pitch: 12,
                color: [0.5, 1.0, 0.5],
            },
            FxEvent::NotePlay {
                at: [60.0, 64.0, 0.0],
                voice: "bell".into(),
                pitch: 12,
                color: [0.5, 0.5, 1.0],
            },
        ];
        notes.update(&events, &mut mixer, &mut rec);
        assert_eq!(rec.played.len(), 2, "超距音符须被衰减静音");

        let horn = &rec.played[0];
        assert_eq!(horn.id, "base:note.copper_horn_2");
        assert_eq!(horn.channel, Channel::Blocks);
        assert!((horn.pitch - 2.0).abs() < 1e-5, "最高半音倍率应为 2.0");
        assert_eq!(horn.space.mode, SpatialMode::Binaural);
        assert!(horn.space.pan > 0.5);

        let mob = &rec.played[1];
        assert_eq!(mob.id, "base:note.mob_warden");
        assert_eq!(mob.channel, Channel::Creatures);
        assert!((mob.pitch - 1.0).abs() < 1e-5, "生物头颅保持原速特征叫声");
        assert!(mob.space.pan < -0.5);
    }
}
