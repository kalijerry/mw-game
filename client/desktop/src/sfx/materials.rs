//! 细分方块材质注册与派发：独立区分冰、浮冰、蓝冰、脆冰、紫晶与铜块。

use mw_audio::{
    fine_surface_fallback_key, fine_surface_key, Backend, Channel, Cue, Mixer, Sound, SoundDef,
    Surface, FINE_SURFACES,
};

/// 将 6 种细分材质的脚步、挖掘、破坏、放置音效登记进混音器开放表。
pub(super) fn register(mixer: &mut Mixer) {
    let reg = mixer.registry_mut();
    for mat in FINE_SURFACES {
        let fb_mat = fine_surface_fallback_key(mat);
        for (act, channel, max_dist) in [
            ("step", Channel::Movement, 16.0),
            ("dig", Channel::Blocks, 24.0),
            ("break", Channel::Blocks, 24.0),
            ("place", Channel::Blocks, 24.0),
        ] {
            let id = format!("base:{act}.{mat}");
            if reg.get(&id).is_some() {
                continue;
            }
            let mut def = SoundDef::new(id, channel);
            def.max_distance = Some(max_dist);
            def.fallback_id = Some(format!("base:{act}.{fb_mat}"));
            let _ = reg.register(def);
        }
    }
}

/// 按方块注册名发出脚步声：命中细分材质时走独立 ID，否则沿用既有 `Sound::Step`。
pub(super) fn emit_step(
    block_name: Option<&str>,
    fallback: Surface,
    at: [f64; 3],
    volume: f32,
    pitch: f32,
    mixer: &mut Mixer,
    backend: &mut dyn Backend,
) {
    if let Some(mat) = block_name.and_then(fine_surface_key) {
        let id = format!("base:step.{mat}");
        mixer.emit_id(&id, Channel::Movement, Some(at), volume, pitch, backend);
    } else {
        mixer.emit(
            Cue::new(Sound::Step(fallback))
                .at(at)
                .volume(volume)
                .pitch(pitch),
            backend,
        );
    }
}

/// 按方块注册名发出挖掘/破坏/放置声：命中细分材质时走独立 ID。
pub(super) fn emit_block(
    action: &str,
    block_name: &str,
    sound: Sound,
    at: [f64; 3],
    mixer: &mut Mixer,
    backend: &mut dyn Backend,
) {
    if let Some(mat) = fine_surface_key(block_name) {
        let id = format!("base:{action}.{mat}");
        mixer.emit_id(&id, Channel::Blocks, Some(at), 1.0, 1.0, backend);
    } else {
        mixer.emit(Cue::new(sound).at(at), backend);
    }
}
