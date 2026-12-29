//! 海战声音与画面共用一次触发，连续读取同一画面不会再次发声。

use super::{Effect, Kind};
use crate::VoxelGame;

#[derive(Default)]
pub(super) struct Voices {
    pending: Vec<Effect>,
    current: Vec<Effect>,
    taken: std::cell::Cell<bool>,
}

impl Voices {
    pub(super) fn enqueue(&mut self, e: Effect) {
        if e.kind == Kind::Smoke || self.pending.len() >= 32 {
            return;
        }
        self.pending.push(e);
    }

    pub(super) fn advance(&mut self) {
        self.taken.set(false);
        self.current.clear();
        std::mem::swap(&mut self.pending, &mut self.current);
    }
}

impl VoxelGame {
    /// 取走一次本帧舰炮声的资源名、世界位置和增益。相同瞬间同种音效只保留离听者最近的一声。
    pub fn take_naval_sounds(
        &self,
        ear: [f64; 3],
    ) -> impl Iterator<Item = (&'static str, [f64; 3], f32)> + '_ {
        let queue = &self.dim.spaces.guns.sounds;
        // 冻结时画面仍可能被渲染多次，按帧只交给混音器一次。
        let voices = if queue.taken.replace(true) {
            &[][..]
        } else {
            &queue.current[..]
        };
        let sounds = [
            (Kind::Muzzle, "base:naval_fire", 256.),
            (Kind::Splash, "base:naval_splash", 136.),
            (Kind::Hit, "base:naval_impact", 180.),
            (Kind::Spark, "base:naval_plate", 110.),
            (Kind::Seam, "base:naval_seam", 95.),
            (Kind::Leak, "base:naval_leak", 42.),
        ];
        sounds.into_iter().filter_map(move |(kind, name, range)| {
            let nearest = voices
                .iter()
                .filter(|e| e.kind == kind)
                .map(|e| (e, e.at.distance_squared(ear.into())))
                .min_by(|a, b| a.1.total_cmp(&b.1))?;
            let (e, d2) = nearest;
            let gain = (1. - d2.sqrt() as f32 / range).max(0.) * e.strength;
            (gain > 0.).then_some((name, e.at.to_array(), gain))
        })
    }
}
