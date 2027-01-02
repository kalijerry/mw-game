//! 默认预设下自然小村和中景石桥的画面接线，取样与网格由 `mw-far-terrain` 提供。

use super::draw::{SpaceDraws, SpaceFrame};
use super::SpaceHost;
use crate::game::VoxelGame;
use mw_far_terrain::{HamletLandmarks, ReliefLandmarks};
use mw_scene::voxel::SpaceId;
use mw_stream::ChunkStreamer;
use mw_world::{Registry, WorldEvent, CHUNK_SIZE};
use mw_worldgen::versioning::DEFAULT_PRESET;

#[derive(Default)]
pub(crate) struct DefaultLandmarks {
    villages: HamletLandmarks,
    relief: ReliefLandmarks,
    markers: mw_landmark::Markers,
}

impl DefaultLandmarks {
    pub(super) fn withdraw(&mut self) -> Vec<SpaceId> {
        let mut gone = self.villages.withdraw();
        gone.extend(self.relief.withdraw());
        gone.extend(self.markers.withdraw());
        gone
    }
}

impl SpaceHost {
    /// 和方块造型一起接收这一帧的变更，防止渲染跳帧漏掉拆除事件。
    pub(crate) fn note_markers(
        &mut self,
        streamer: &ChunkStreamer,
        registry: &Registry,
        events: &[WorldEvent],
    ) {
        let eye = self.outlook.eye;
        let radius = f64::from(streamer.view_radius()) * f64::from(CHUNK_SIZE);
        self.hamlets
            .markers
            .observe(streamer.world(), registry, events, |at| {
                let p = at.origin();
                let half = f64::from(CHUNK_SIZE) / 2.;
                let dx = p.x as f64 + half - eye.x;
                let dz = p.z as f64 + half - eye.z;
                dx * dx + dz * dz > radius * radius
            });
    }

    pub(crate) fn hamlet_reach(&self, eye: glam::DVec3) -> f32 {
        let sight = self.outlook.sight;
        self.hamlets
            .villages
            .reach(eye, sight)
            .max(self.hamlets.relief.reach(eye, sight))
            .max(self.hamlets.markers.reach(eye, sight))
    }

    /// 默认主世界的自然地标与中景石桥共用一条场景上传路径。
    pub(crate) fn paint_hamlets(
        &mut self,
        world: Option<(i64, u32)>,
        streamer: &ChunkStreamer,
        out: &mut SpaceDraws,
    ) {
        let seed = world.map(|(seed, _)| seed);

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
            world,
            self.outlook.eye,
            self.outlook.sight,
            self.registry.as_ref(),
            self.painter.slots(),
            drawn,
        );
        let markers = self.painter.slots().map_or_else(Vec::new, |slots| {
            self.hamlets
                .markers
                .frame(self.outlook.eye, self.outlook.sight, slots, drawn)
        });
        out.gone.extend(self.hamlets.markers.take_gone());
        out.gone.extend(hamlets.gone.into_iter().chain(relief.gone));
        out.frames.extend(
            hamlets
                .draws
                .into_iter()
                .chain(relief.draws)
                .chain(markers)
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
            if edits.landscape.is_some() {
                return None;
            }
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
