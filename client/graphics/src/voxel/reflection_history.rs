//! 磨砂反射的采样调度。只保留最近一帧的场景参数，颜色由时域超分累积。
use super::effects::Effects;
use super::{pack::Tier, VoxelRenderer};
use crate::grid::{Tracing, VoxelGrid};
use crate::upscale::Method;
use crate::view::View;
use crate::Frame;
use glam::{DVec3, Mat4};
use mw_scene::voxel::{environment::EnvironmentPack, sky::SkyState};
use std::borrow::Cow;
use std::sync::OnceLock;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sampling {
    Full,
    Stationary,
    Layered,
}

impl Sampling {
    fn from_flags(path_reuse: Option<&str>, reflection_history: Option<&str>) -> Self {
        if path_reuse != Some("0") {
            Self::Layered
        } else if reflection_history == Some("1") {
            Self::Stationary
        } else {
            Self::Full
        }
    }

    fn source(self, source: &str, tier: Tier) -> Cow<'_, str> {
        if tier == Tier::Top && self == Self::Layered {
            Cow::Owned(source.replacen("const PATH_REUSE = false;", "const PATH_REUSE = true;", 1))
        } else {
            Cow::Borrowed(source)
        }
    }
}

fn sampling() -> Sampling {
    static SAMPLING: OnceLock<Sampling> = OnceLock::new();
    *SAMPLING.get_or_init(|| {
        Sampling::from_flags(
            std::env::var("MW_PATH_REUSE").ok().as_deref(),
            std::env::var("MW_REFLECTION_HISTORY").ok().as_deref(),
        )
    })
}

// 与帧调度共用启动开关，关闭时编译器可直接消去逐像素判断。
pub(super) fn source(source: &str, tier: Tier) -> Cow<'_, str> {
    sampling().source(source, tier)
}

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
    // 时域重投影可跟随行走、日照和局部动画。突转、切镜或重建网格时重新预热。
    fn moving(&mut self, now: Option<Snapshot>) -> bool {
        let continuous = self.last.as_ref().zip(now.as_ref()).is_some_and(|(a, b)| {
            a.method == b.method
                && a.sizes == b.sizes
                && a.tracing == b.tracing
                && a.revisions[1] == b.revisions[1]
                && a.eye.distance_squared(b.eye) <= 1.
                && a.camera.row(3).truncate().dot(b.camera.row(3).truncate()) > 0.97
        });
        self.last = now;
        self.progress.advance(continuous)
    }

    fn advance(&mut self, now: Option<Snapshot>) -> bool {
        let unchanged = now.is_some() && now == self.last;
        self.last = now;
        self.progress.advance(unchanged)
    }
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
        let sampling = sampling();
        if sampling == Sampling::Full {
            return false;
        }
        let path = sampling == Sampling::Layered;
        let sky = self.sky_override.unwrap_or(*sky);
        let now = method
            .filter(|m| matches!(m, Method::General | Method::Own))
            .zip(grid)
            .filter(|_| {
                self.use_wide
                    && self.has_chunks()
                    && self.tier() == Tier::Top
                    && tracing.steps > 0
                    && tracing.rays == 2
                    && (path
                        || (sky.overcast <= 0.
                            && frame.moving.is_empty()
                            && !self.dynamic.has_draw()
                            && self.parts.draws() == 0
                            && !self.creatures.has_draw()
                            && self.spaces.all.values().all(|space| space.place.is_none())
                            && self.local_lights.is_empty()))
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
        if path {
            self.reflection_history.moving(now)
        } else {
            self.reflection_history.advance(now)
        }
    }
}
