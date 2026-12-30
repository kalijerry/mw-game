//! 每条管线只留最近一组绑定。比较资源句柄，内容更新不影响绑定，等容量替换也会失效。
use crate::{buffers::Buffers, pipelines::Pipelines};
use mw_graphics::voxel::cull::CullDepth;
use wgpu::{BindGroup, Buffer, ComputePipeline, Device, TextureView};

#[derive(Default)]
pub(super) struct Groups {
    pub first: BufferGroup<4>,
    pub test: BufferGroup<6>,
    pub pyramid_cache: PyramidCache,
}

/// 每个实例固定对应一条管线，按绑定号顺序列出的缓冲同时就是缓存键。
#[derive(Default)]
pub(super) struct BufferGroup<const N: usize>(Option<([Buffer; N], BindGroup)>);

impl<const N: usize> BufferGroup<N> {
    pub fn get(
        &mut self,
        device: &Device,
        pipeline: &ComputePipeline,
        buffers: [&Buffer; N],
    ) -> &BindGroup {
        let stale = self
            .0
            .as_ref()
            .is_some_and(|(old, _)| old.each_ref() != buffers);
        if stale {
            self.0 = None;
        }
        let (_, group) = self.0.get_or_insert_with(|| {
            let entries: [_; N] =
                std::array::from_fn(|i| (i as u32, buffers[i].as_entire_binding()));
            (
                buffers.map(Clone::clone),
                crate::pipelines::group(device, pipeline, &entries),
            )
        });
        group
    }
}

#[derive(Default)]
pub(super) struct PyramidCache(Option<PyramidGroups>);

struct PyramidGroups {
    pyramid: Buffer,
    level_info: Buffer,
    view: TextureView,
    samples: u32,
    groups: (BindGroup, BindGroup),
}

impl PyramidCache {
    pub fn get(
        &mut self,
        device: &Device,
        pipelines: &Pipelines,
        b: &Buffers,
        depth: &CullDepth<'_>,
    ) -> &(BindGroup, BindGroup) {
        if self.0.as_ref().is_some_and(|old| {
            old.pyramid != b.pyramid
                || old.level_info != b.level_info
                || old.view != *depth.view
                || old.samples != depth.samples
        }) {
            self.0 = None;
        }
        &self
            .0
            .get_or_insert_with(|| PyramidGroups {
                pyramid: b.pyramid.clone(),
                level_info: b.level_info.clone(),
                view: depth.view.clone(),
                samples: depth.samples,
                groups: pipelines.pyramid_groups(device, b, depth),
            })
            .groups
    }
}
