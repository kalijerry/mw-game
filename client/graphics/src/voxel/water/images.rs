//! 平面倒影的贴图。
use super::looking::Looking;
use crate::pipeline::DEPTH;
use crate::voxel::VoxelRenderer;
use wgpu::*;

/// 两张倒影叠成一张数组贴图。
pub(super) struct Images {
    pub color: TextureView,
    pub depth: TextureView,
    pub each: Vec<Looking>,
}

impl Images {
    /// 没有倒影时只要绑定用的两张占位图，不建相机、几何贴图和间接缓冲。
    pub fn new(
        v: &VoxelRenderer,
        device: &Device,
        format: TextureFormat,
        [width, height]: [u32; 2],
        count: u32,
    ) -> Self {
        mw_trace::zone!("draw.scene.water.images", count);
        let stack = |label, format| {
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d {
                    width,
                    height,
                    depth_or_array_layers: count.max(1),
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let view = |t: &Texture, only: Option<u32>| {
            t.create_view(&TextureViewDescriptor {
                dimension: Some(match only {
                    Some(_) => TextureViewDimension::D2,
                    None => TextureViewDimension::D2Array,
                }),
                base_array_layer: only.unwrap_or(0),
                array_layer_count: only.map(|_| 1),
                ..Default::default()
            })
        };
        let (color, depth) = (stack("planar", format), stack("planar depth", DEPTH));
        Self {
            each: (0..count)
                .map(|k| Looking::new(v, device, view(&color, Some(k)), view(&depth, Some(k))))
                .collect(),
            color: view(&color, None),
            depth: view(&depth, None),
        }
    }

    pub fn fits(&self, format: TextureFormat, size: [u32; 2], count: u32) -> bool {
        let t = self.color.texture();
        [t.width(), t.height()] == size && t.format() == format && self.each.len() >= count as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{pack::ShaderPack, textures::TileSet};

    #[test]
    fn placeholder_cannot_substitute_for_a_one_pixel_reflection() {
        let Ok(mut r) = crate::Renderer::offscreen([64; 2], false) else {
            return;
        };
        r.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
            .unwrap();
        let (v, device) = r.voxels().unwrap();
        let format = TextureFormat::Rgba16Float;
        let blank = Images::new(v, device, format, [1; 2], 0);
        assert!(blank.each.is_empty());
        assert!(!blank.fits(format, [1; 2], 1));
    }
}
