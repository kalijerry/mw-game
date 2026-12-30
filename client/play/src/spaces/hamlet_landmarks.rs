//! 默认预设下自然小村和中景石桥的画面接线，取样与网格由 `mw-far-terrain` 提供。

use super::draw::{SpaceDraws, SpaceFrame};
use super::SpaceHost;
use crate::game::VoxelGame;
use mw_far_terrain::{HamletLandmarks, ReliefLandmarks};
use mw_scene::voxel::SpaceId;
use mw_stream::ChunkStreamer;
use mw_worldgen::versioning::DEFAULT_PRESET;

#[derive(Default)]
pub(crate) struct DefaultLandmarks {
    villages: HamletLandmarks,
    relief: ReliefLandmarks,
}

impl DefaultLandmarks {
    pub(super) fn withdraw(&mut self) -> Vec<SpaceId> {
        let mut gone = self.villages.withdraw();
        gone.extend(self.relief.withdraw());
        gone
    }
}

impl SpaceHost {
    pub(crate) fn hamlet_reach(&self, eye: glam::DVec3) -> f32 {
        let sight = self.outlook.sight;
        self.hamlets
            .villages
            .reach(eye, sight)
            .max(self.hamlets.relief.reach(eye, sight))
    }

    /// 默认主世界的自然地标与中景石桥共用一条场景上传路径。
    pub(crate) fn paint_hamlets(
        &mut self,
        world: Option<(i64, u32)>,
        streamer: &ChunkStreamer,
        out: &mut SpaceDraws,
    ) {
        let seed = world.map(|(seed, _)| seed);
        let seed_v2 = world
            .filter(|&(_, version)| version == 2)
            .map(|(seed, _)| seed);
        let drawn = |c| streamer.draws(c);
        let hamlets = self.hamlets.villages.paint(
            seed,
            self.outlook.eye,
            self.outlook.sight,
            self.registry.as_ref(),
            self.painter.slots(),
            drawn,
        );
        let relief = self.hamlets.relief.paint(
            seed_v2,
            self.outlook.eye,
            self.outlook.sight,
            self.registry.as_ref(),
            self.painter.slots(),
            drawn,
        );
        out.gone.extend(hamlets.gone.into_iter().chain(relief.gone));
        out.frames.extend(
            hamlets
                .draws
                .into_iter()
                .chain(relief.draws)
                .map(|d| SpaceFrame {
                    id: d.id,
                    place: d.place,
                    cut: false,
                    hidden: d.hidden,
                    bend: None,
                    meshes: d.meshes,
                    removed: d.removed,
                }),
        );
    }
}

impl VoxelGame {
    pub(super) fn hamlet_seed(&self) -> Option<(i64, u32)> {
        if !self.active_dimension().is_main() {
            return None;
        }
        if let Some(edits) = &self.remote_edits {
            return edits
                .far
                .filter(|&(_, version, flat)| !flat && matches!(version, 1 | 2))
                .map(|(seed, version, _)| (seed, version));
        }
        let usual =
            self.generator.preset == DEFAULT_PRESET && matches!(self.generator.version, 1 | 2);
        usual.then(|| (self.seed(), self.generator.version))
    }
}
