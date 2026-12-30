use crate::grid::Tracing;
use crate::view::View;
use crate::{Frame, Renderer};
use mw_scene::voxel::sky::SkyState;
use wgpu::TextureView;

impl Renderer {
    pub(super) fn prepare_reflections(
        &mut self,
        frame: &Frame<'_>,
        view: &View,
        wide: bool,
        target: &TextureView,
        sky: &SkyState,
        tracing: Tracing,
    ) -> bool {
        let images = &self.stage.targets;
        let format = images
            .scene
            .as_ref()
            .map_or(target, |i| &i.view)
            .texture()
            .format();
        let method = self.stage.method().filter(|_| !self.stage.history.cut());
        self.voxel.as_mut().is_some_and(|v| {
            v.use_wide_pipelines(wide);
            let stable = v.prepare_reflection_history(
                method.filter(|_| v.diagnostic_pipeline(format).is_none()),
                frame,
                view,
                [images.render, images.display],
                sky,
                (self.grid.as_ref(), tracing),
            );
            v.prepare_path_frames(&self.screen.device, images.render, stable)
        })
    }
}
