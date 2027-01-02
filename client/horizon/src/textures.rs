//! 把远景数据放进显卡贴图。
use crate::field::{Field, LEVELS, SIZE};
use std::sync::Arc;
use wgpu::*;
// 渲染包不直接依赖世界库，保持与宿主的格子坐标同宽。
type Coord = i64;
mod atlas;
mod patch;
pub use atlas::SurfaceAtlas;
pub use patch::SurfacePatch;

pub struct Textures {
    heights: Texture,
    colors: Texture,
    beds: Texture,
    waters: Texture,
    ground: Texture,
    trees: Texture,
    pub height_view: TextureView,
    pub color_view: TextureView,
    pub bed_view: TextureView,
    pub water_view: TextureView,
    pub ground_view: TextureView,
    pub tree_view: TextureView,
    tiles: Texture,
    surface: Texture,
    window: Option<([Coord; 2], f32)>,
    pub tiles_view: TextureView,
    pub trilinear: Sampler,
    pub surface_view: TextureView,
    /// 当前数据的原点和最高处；还没有数据时是 `None`。
    pub loaded: Option<([Coord; 2], f32)>,
    /// 当前数据里的水面有多大。
    pub wet: f32,
}

fn texture(device: &Device, format: TextureFormat, levels: u32) -> Texture {
    array(device, format, levels, SIZE as u32, 1)
}

fn array(device: &Device, format: TextureFormat, levels: u32, side: u32, layers: u32) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("horizon field"),
        size: Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: layers,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write(queue: &Queue, texture: &Texture, level: u32, side: usize, bytes: &[u8]) {
    queue.write_texture(
        TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: Origin3d::ZERO,
            aspect: TextureAspect::All,
        },
        bytes,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some((bytes.len() / side) as u32),
            rows_per_image: None,
        },
        Extent3d {
            width: side as u32,
            height: side as u32,
            depth_or_array_layers: 1,
        },
    );
}

impl Textures {
    pub fn new(device: &Device) -> Self {
        let heights = texture(device, TextureFormat::R16Uint, LEVELS);
        let colors = texture(device, TextureFormat::Rgba8Unorm, 1);
        let beds = texture(device, TextureFormat::Rgba8Unorm, 1);
        let waters = texture(device, TextureFormat::Rgba8Unorm, 1);
        let ground = texture(device, TextureFormat::Rg16Uint, 1);
        let trees = texture(device, TextureFormat::R32Uint, 1);
        let tiles = array(
            device,
            TextureFormat::Rgba8UnormSrgb,
            atlas::LEVELS,
            atlas::SIDE,
            atlas::LAYERS,
        );
        let surface = array(
            device,
            TextureFormat::Rgba32Uint,
            patch::MIPS,
            patch::SIDE as u32,
            1,
        );
        let view = |t: &Texture| t.create_view(&TextureViewDescriptor::default());
        Self {
            tiles_view: view(&tiles),
            surface_view: view(&surface),
            trilinear: device.create_sampler(&SamplerDescriptor {
                address_mode_u: AddressMode::Repeat,
                address_mode_v: AddressMode::Repeat,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                ..Default::default()
            }),
            window: None,
            tiles,
            surface,
            height_view: view(&heights),
            color_view: view(&colors),
            bed_view: view(&beds),
            water_view: view(&waters),
            ground_view: view(&ground),
            tree_view: view(&trees),
            ground,
            trees,
            beds,
            waters,
            heights,
            colors,
            loaded: None,
            wet: 0.,
        }
    }

    pub fn update_surface(
        &mut self,
        queue: &Queue,
        atlas: Option<Arc<SurfaceAtlas>>,
        patch: Option<SurfacePatch>,
    ) {
        if let Some(atlas) = atlas {
            atlas.upload(queue, &self.tiles);
        }
        if let Some(patch) = patch {
            self.window = patch.upload(queue, &self.surface);
        }
    }

    pub fn surface_top(&self) -> f32 {
        self.window.map_or(f32::NEG_INFINITY, |(_, top)| top)
    }

    pub fn surface_uniform(&self, origin: [Coord; 2]) -> [f32; 4] {
        let Some(([x, z], highest)) = self.window else {
            return [0.; 4];
        };
        let dx = x.saturating_sub(origin[0]);
        let dz = z.saturating_sub(origin[1]);
        if dx.unsigned_abs().max(dz.unsigned_abs()) > 8192 {
            return [0.; 4];
        }
        [dx as f32, dz as f32, patch::SIDE as f32, highest]
    }

    pub fn set(&mut self, queue: &Queue, field: &Field) {
        for (to, from) in [
            (&self.colors, &field.colors),
            (&self.beds, &field.beds),
            (&self.waters, &field.waters),
        ] {
            write(queue, to, 0, SIZE, bytemuck::cast_slice(from));
        }
        let ground = bytemuck::cast_slice(&field.ground);
        write(queue, &self.ground, 0, SIZE, ground);
        write(
            queue,
            &self.trees,
            0,
            SIZE,
            bytemuck::cast_slice(&field.trees),
        );
        for (mip, level) in (0..).zip(&field.bounds) {
            let bytes = bytemuck::cast_slice(level);
            write(queue, &self.heights, mip, SIZE >> mip, bytes);
        }
        let last = field.bounds.last().map_or(0, |l| l[0]);
        let top = crate::field::metres(last);
        self.loaded = Some((field.origin, top));
        self.wet = field.wet;
    }
}
