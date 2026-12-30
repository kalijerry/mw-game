//! 默认预设下自然小村的远景轮廓宿主适配：核心实现位于 `mw-far-terrain`。

use super::draw::{SpaceDraws, SpaceFrame};
use super::SpaceHost;
use crate::game::VoxelGame;
pub(crate) use mw_far_terrain::HamletLandmarks;
use mw_stream::ChunkStreamer;
use mw_worldgen::versioning::DEFAULT_PRESET;

impl SpaceHost {
    pub(crate) fn hamlet_reach(&self, eye: glam::DVec3) -> f32 {
        self.hamlets.reach(eye, self.outlook.sight)
    }

    /// 仅在默认预设主世界下把远景小村轮廓接入 `mw-landmark`。
    pub(crate) fn paint_hamlets(
        &mut self,
        seed: Option<i64>,
        streamer: &ChunkStreamer,
        out: &mut SpaceDraws,
    ) {
        let update = self.hamlets.paint(
            seed,
            self.outlook.eye,
            self.outlook.sight,
            self.registry.as_ref(),
            self.painter.slots(),
            |c| streamer.draws(c),
        );
        out.gone.extend(update.gone);
        out.frames
            .extend(update.draws.into_iter().map(|d| SpaceFrame {
                id: d.id,
                place: d.place,
                cut: false,
                hidden: d.hidden,
                bend: None,
                meshes: d.meshes,
                removed: d.removed,
            }));
    }
}

impl VoxelGame {
    pub(super) fn hamlet_seed(&self) -> Option<i64> {
        let main = self.active_dimension().is_main();
        if !main {
            return None;
        }
        if let Some(edits) = &self.remote_edits {
            return edits
                .far
                .filter(|&(_, version, flat)| !flat && matches!(version, 1 | 2))
                .map(|(seed, _, _)| seed);
        }
        let usual =
            self.generator.preset == DEFAULT_PRESET && matches!(self.generator.version, 1 | 2);
        usual.then(|| self.seed())
    }
}
