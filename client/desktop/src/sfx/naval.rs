//! 海战音效登记与分派：复用 `Mixer::emit_id` 与开放 `SoundRegistry`，不改动 `client/audio`。
//!
//! 资源包缺省包含 `naval.*` 程序化合成音时播放对应变体；缺省时自动回退到内置 `Blast`、`Break`、`Splash`、`Swim`。

use mw_audio::{Backend, Channel, Cue, Mixer, Sound, SoundDef, Surface};
use mw_play::{FxEvent, NavalFxCue, NavalFxKind};

/// 全部海战音效定义：`(ID, 通道, 冷却毫秒, 最大听距)`。
/// 按 `naval_fire` / `naval_hit` / `naval_splash` / `naval_flood` 分家族，避免齐射炮声压掉水柱与进水提示。
const NAVAL_SOUNDS: &[(&str, Channel, u32, f32)] = &[
    ("base:naval_fire.light", Channel::Blocks, 90, 160.0),
    ("base:naval_fire.heavy", Channel::Blocks, 120, 256.0),
    ("base:naval_hit.armor", Channel::Blocks, 70, 96.0),
    ("base:naval_hit.hull", Channel::Blocks, 75, 128.0),
    ("base:naval_hit.seam", Channel::Blocks, 110, 160.0),
    ("base:naval_splash.column", Channel::Ambient, 90, 192.0),
    ("base:naval_flood.rush", Channel::Ambient, 400, 64.0),
    ("base:naval_flood.lap", Channel::Ambient, 1400, 40.0),
];

/// 把海战音效元数据登记进混音器开放表；已存在时静默跳过。
pub(super) fn register(mixer: &mut Mixer) {
    let reg = mixer.registry_mut();
    for &(id, channel, cooldown_ms, max_distance) in NAVAL_SOUNDS {
        if reg.get(id).is_some() {
            continue;
        }
        let mut def = SoundDef::new(id, channel);
        def.cooldown_ms = cooldown_ms;
        def.max_distance = Some(max_distance);
        let _ = reg.register(def);
    }
}

/// 海战事件音效转发器。
#[derive(Default)]
pub(super) struct NavalSound;

fn mapping(cue: NavalFxCue) -> Option<(&'static str, Channel, Sound, f32, f32)> {
    let i = cue.intensity.clamp(0.15, 1.0);
    Some(match cue.kind {
        NavalFxKind::MuzzleLight => (
            "base:naval_fire.light",
            Channel::Blocks,
            Sound::Blast,
            (0.65 + 0.35 * i).min(1.0),
            1.04,
        ),
        NavalFxKind::MuzzleHeavy => (
            "base:naval_fire.heavy",
            Channel::Blocks,
            Sound::Blast,
            (0.8 + 0.2 * i).min(1.0),
            0.9,
        ),
        NavalFxKind::ArmorSpark => (
            "base:naval_hit.armor",
            Channel::Blocks,
            Sound::Break(Surface::Metal),
            (0.5 + 0.48 * i).min(1.0),
            if cue.heavy { 0.92 } else { 1.08 },
        ),
        // 焦烟与火花或断缝同步产出，不额外叠播。
        NavalFxKind::ArmorSmoke => return None,
        NavalFxKind::SeamBurst => (
            "base:naval_hit.seam",
            Channel::Blocks,
            Sound::Blast,
            (0.75 + 0.25 * i).min(1.0),
            0.96,
        ),
        NavalFxKind::HullHit => (
            "base:naval_hit.hull",
            Channel::Blocks,
            Sound::Break(Surface::Wood),
            (0.58 + 0.42 * i).min(1.0),
            if cue.heavy { 0.88 } else { 1.02 },
        ),
        NavalFxKind::GroundHit => (
            "base:naval_hit.hull",
            Channel::Blocks,
            Sound::Blast,
            (0.45 + 0.35 * i).min(0.85),
            0.78,
        ),
        NavalFxKind::WaterColumn => (
            "base:naval_splash.column",
            Channel::Ambient,
            Sound::Splash,
            (0.58 + 0.42 * i).min(1.0),
            if cue.heavy { 0.86 } else { 1.04 },
        ),
        NavalFxKind::FloodRush => (
            "base:naval_flood.rush",
            Channel::Ambient,
            Sound::Splash,
            (0.48 + 0.42 * i).min(0.95),
            0.92,
        ),
        NavalFxKind::FloodLap => (
            "base:naval_flood.lap",
            Channel::Ambient,
            Sound::Swim,
            (0.28 + 0.34 * i).min(0.68),
            0.95,
        ),
    })
}

impl NavalSound {
    /// 处理本帧 `FxEvent::Naval` 条目并通过 `Mixer` 发射带方位、冷却和距离衰减的声音。
    pub(super) fn update(
        &mut self,
        events: &[FxEvent],
        mixer: &mut Mixer,
        backend: &mut dyn Backend,
    ) {
        for ev in events {
            let FxEvent::Naval(cue) = ev else {
                continue;
            };
            let Some((id, channel, fallback, vol, pitch)) = mapping(*cue) else {
                continue;
            };
            if mixer.has_sound(id) {
                mixer.emit_id(id, channel, Some(cue.at), vol, pitch, backend);
            } else {
                mixer.emit(
                    Cue::new(fallback).at(cue.at).volume(vol).pitch(pitch),
                    backend,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_audio::{Recorder, SoundTable};

    fn cue(kind: NavalFxKind, heavy: bool) -> FxEvent {
        FxEvent::Naval(NavalFxCue {
            kind,
            at: [10.0, 66.0, -12.0],
            dir: [0.0, 1.0, 0.0],
            intensity: 0.9,
            space: 1,
            heavy,
        })
    }

    #[test]
    fn emits_registered_naval_ids_and_falls_back_when_pack_is_empty() {
        let table = SoundTable::parse(
            "naval_fire.heavy = naval_fire_heavy_1.wav\n\
             naval_hit.armor = naval_hit_armor_1.wav\n\
             naval_hit.seam = naval_hit_seam_1.wav\n\
             naval_splash.column = naval_splash_column_1.wav\n\
             naval_flood.rush = naval_flood_rush_1.wav\n",
        );
        let mut mixer = Mixer::new(table);
        register(&mut mixer);
        mixer.set_listener(Some([0.0, 66.0, 0.0]));
        let mut rec = Recorder::default();
        let mut naval = NavalSound;
        let events = [
            cue(NavalFxKind::MuzzleHeavy, true),
            cue(NavalFxKind::ArmorSpark, true),
            cue(NavalFxKind::ArmorSmoke, true),
            cue(NavalFxKind::SeamBurst, true),
            cue(NavalFxKind::WaterColumn, true),
            cue(NavalFxKind::FloodRush, false),
        ];
        naval.update(&events, &mut mixer, &mut rec);
        let ids: Vec<&str> = rec.played.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "base:naval_fire.heavy",
                "base:naval_hit.armor",
                "base:naval_hit.seam",
                "base:naval_splash.column",
                "base:naval_flood.rush",
            ]
        );
        assert!(rec.played.iter().all(|p| p.file.is_some()));

        let mut bare = Mixer::new(SoundTable::default());
        register(&mut bare);
        bare.set_listener(Some([0.0, 66.0, 0.0]));
        let mut fb = Recorder::default();
        naval.update(&events, &mut bare, &mut fb);
        // 同一拍内 Blast 与 Splash 受混音器内置冷却去重，应恰好播出 3 条回退音效。
        let fb_sounds: Vec<Sound> = fb.played.iter().filter_map(|p| p.sound).collect();
        assert_eq!(
            fb_sounds,
            [Sound::Blast, Sound::Break(Surface::Metal), Sound::Splash]
        );
    }
}
