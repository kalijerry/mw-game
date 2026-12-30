//! `"frontier"` 预设下的远景高塔与奇观轮廓宿主适配：核心实现位于 `mw-far-terrain`。

use super::draw::{SpaceDraws, SpaceFrame};
use super::SpaceHost;
pub(crate) use mw_far_terrain::FrontierLandmarks;
use mw_stream::ChunkStreamer;

impl SpaceHost {
    pub(crate) fn frontier_reach(&self, eye: glam::DVec3) -> f32 {
        self.frontier.reach(eye, self.outlook.sight)
    }

    /// 仅在 `"frontier"` 预设下将附近 `Tier 1B`/`Tier 0` 剪影接入 `mw-landmark`。
    pub(crate) fn paint_frontier(
        &mut self,
        preset: &str,
        seed: i64,
        streamer: &ChunkStreamer,
        out: &mut SpaceDraws,
    ) {
        let update = self.frontier.paint(
            preset,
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
