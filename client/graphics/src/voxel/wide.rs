//! 时域超分用的另一套管线：后台编译、装上、每帧选用。
use super::{pack::ShaderPack, pipeline_set, VoxelRenderer};

impl VoxelRenderer {
    /// 后台编译新管线要用的布局和着色器包。
    pub(crate) fn recipe(&self) -> (pipeline_set::Layouts, ShaderPack) {
        (self.layouts.clone(), self.pack.clone())
    }

    /// 装上时域超分用的管线。区块网格、贴图和阴影图都保留。
    pub(crate) fn set_wide_pipelines(&mut self, set: pipeline_set::PipelineSet) {
        self.wide = Some(set);
    }

    /// 选定这一帧用的管线，在 `prepare` 之前调用。
    pub(crate) fn use_wide_pipelines(&mut self, on: bool) {
        self.use_wide = on && self.wide.is_some();
    }

    pub(super) fn active(&self) -> &pipeline_set::PipelineSet {
        match &self.wide {
            Some(wide) if self.use_wide => wide,
            _ => &self.pipelines,
        }
    }
}
