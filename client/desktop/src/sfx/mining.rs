//! 挖掘、破坏与放置方块音效：消费统一表现事件 `FxEvent`，覆盖主世界与附着空间。

use super::materials;
use mw_audio::{surface_of, Backend, Mixer, Sound};
use mw_play::FxEvent;

/// 挖掘中每隔多久响一下，秒。
const DIG_EVERY: f32 = 0.28;

/// 跨帧记录挖掘节拍。
#[derive(Default)]
pub(super) struct MiningSound {
    timer: f32,
}

impl MiningSound {
    /// 推进一帧并按统一表现事件发出挖掘、破坏与放置音效提示。
    pub(super) fn update(
        &mut self,
        events: &[FxEvent],
        dt: f32,
        mixer: &mut Mixer,
        backend: &mut dyn Backend,
    ) {
        self.timer = (self.timer - dt).max(0.0);
        for ev in events {
            match ev {
                FxEvent::DigProgress { at, name, .. } => {
                    if self.timer == 0.0 {
                        self.timer = DIG_EVERY;
                        materials::emit_block(
                            "dig",
                            name,
                            Sound::Dig(surface_of(name)),
                            *at,
                            mixer,
                            backend,
                        );
                    }
                }
                FxEvent::BlockBreak { at, name, .. } => {
                    materials::emit_block(
                        "break",
                        name,
                        Sound::Break(surface_of(name)),
                        *at,
                        mixer,
                        backend,
                    );
                }
                FxEvent::BlockPlace { at, name, .. } => {
                    materials::emit_block(
                        "place",
                        name,
                        Sound::Place(surface_of(name)),
                        *at,
                        mixer,
                        backend,
                    );
                }
                _ => {}
            }
        }
    }
}
