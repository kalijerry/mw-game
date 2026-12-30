//! 静态磨砂反射的采样调度。只保留最近一帧的场景参数，颜色由时域超分累积。
use super::effects::Effects;
use super::{VoxelRenderer, pack::Tier};
use crate::Frame;
use crate::grid::{Tracing, VoxelGrid};
use crate::upscale::Method;
use crate::view::View;
use glam::{DVec3, Mat4};
use mw_scene::voxel::{environment::EnvironmentPack, sky::SkyState};
use std::sync::{Once, OnceLock};

#[cfg(test)]
mod tests;

/// 变化后先完整追踪，让时域超分积累新样本。
const WARMUP: u8 = 8;

#[derive(Default)]
struct Progress {
    still_frames: u8,
}

impl Progress {
    fn advance(&mut self, unchanged: bool) -> bool {
        let ready = unchanged && self.still_frames >= WARMUP;
        self.still_frames = if unchanged {
            self.still_frames.saturating_add(1)
        } else {
            0
        };
        ready
    }
}

#[derive(PartialEq)]
struct Snapshot {
    eye: DVec3,
    camera: Mat4,
    sizes: [[u32; 2]; 2],
    revisions: [u64; 4],
    sky: SkyState,
    environment: EnvironmentPack,
    effects: Effects,
    held: [f64; 4],
    tracing: Tracing,
    method: Method,
}

#[derive(Default)]
pub(super) struct History {
    last: Option<Snapshot>,
    progress: Progress,
}

impl History {
    fn advance(&mut self, now: Option<Snapshot>) -> bool {
        let unchanged = now.is_some() && now == self.last;
        self.last = now;
        self.progress.advance(unchanged)
    }
}

pub(super) fn legacy_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MW_REFLECTION_HISTORY").as_deref() == Ok("1"))
}

impl VoxelRenderer {
    pub(crate) fn prepare_reflection_history(
        &mut self,
        method: Option<Method>,
        frame: &Frame<'_>,
        view: &View,
        sizes: [[u32; 2]; 2],
        sky: &SkyState,
        (grid, tracing): (Option<&VoxelGrid>, Tracing),
    ) -> bool {
        if !legacy_enabled() && !super::path_lighting::enabled() {
            return false;
        }
        let sky = self.sky_override.unwrap_or(*sky);
        let moving = !frame.moving.is_empty()
            || self.dynamic.has_draw()
            || self.parts.draws() != 0
            || self.creatures.has_draw()
            || self.spaces.all.values().any(|space| space.place.is_some())
            || !self.local_lights.is_empty();
        if moving && method.is_some() && grid.is_some() && self.active().paths.is_some() {
            static MOVING: Once = Once::new();
            MOVING.call_once(|| eprintln!("检测到动态模型、部件或局部灯，反射路径改用完整追踪"));
        }
        let now = method
            .filter(|m| matches!(m, Method::General | Method::Own))
            .zip(grid)
            .filter(|_| {
                self.use_wide
                    && self.has_chunks()
                    && self.tier() == Tier::Top
                    && tracing.steps > 0
                    && tracing.rays == 2
                    && sky.overcast <= 0.
                    && !moving
            })
            .map(|(method, grid)| {
                let [grid_id, grid_revision] = grid.reflection_revision();
                Snapshot {
                    eye: frame.eye,
                    camera: view.steady,
                    sizes,
                    revisions: [
                        frame.revision,
                        grid_id,
                        grid_revision,
                        self.chunks.version(),
                    ],
                    sky,
                    environment: self.environment,
                    effects: self.effects,
                    held: if self.hand_lamp[3] > 0. {
                        self.hand_lamp
                    } else {
                        [0.; 4]
                    },
                    tracing,
                    method,
                }
            });
        self.reflection_history.advance(now)
    }
}
