//! 挖掘声：挖着时按固定间隔敲，敲碎时响一声。

use mw_audio::{Cue, Sound, Surface};
use mw_player::MiningEvent;
use mw_world::BlockPos;

/// 挖掘中每隔多久响一下，秒。
const EVERY: f32 = 0.28;

#[derive(Default)]
pub struct DigSound {
    wait: f32,
    /// 正在挖的材质：方块碎掉后就查不到了。
    surface: Option<Surface>,
}

impl DigSound {
    pub fn update(
        &mut self,
        dt: f32,
        mining: MiningEvent,
        surface: impl Fn(BlockPos) -> Surface,
    ) -> Option<Cue> {
        self.wait = (self.wait - dt).max(0.0);
        let centre = |x: i32, y: i32, z: i32| [x, y, z].map(|v| v as f32 + 0.5);
        match mining {
            MiningEvent::Progress { cell, .. } => {
                let now = surface(BlockPos::new(cell.x, cell.y, cell.z));
                self.surface = Some(now);
                if self.wait > 0.0 {
                    return None;
                }
                self.wait = EVERY;
                Some(Cue::new(Sound::Dig(now)).at(centre(cell.x, cell.y, cell.z)))
            }
            MiningEvent::Break(cell) => {
                let was = self.surface.unwrap_or(Surface::Stone);
                Some(Cue::new(Sound::Break(was)).at(centre(cell.x, cell.y, cell.z)))
            }
            MiningEvent::Idle => None,
        }
    }
}
