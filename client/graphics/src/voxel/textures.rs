//! Block texture arrays: one square RGBA layer per tile id, with mip levels.
use super::atlas::Atlas;
use super::layers::{pages, PAGES};
use super::surface::Surface;
use wgpu::*;

/// CPU-side layers. All layers share one square size.
pub struct TileSet {
    pub size: u32,
    pub layers: Vec<Vec<u8>>,
    /// 与 `layers` 同序的材质；比它短时，缺的按没有材质图处理。
    pub surfaces: Vec<Surface>,
}

impl TileSet {
    /// Layers are sRGB-encoded bytes, sampled without conversion.
    /// Flat-colour placeholder layers so the renderer works before art exists.
    pub fn placeholder(count: usize) -> Self {
        let size = 16;
        let layers = (0..count)
            .map(|i| {
                let h = (i as u32).wrapping_mul(2654435761);
                let base = [
                    90 + ((h >> 8) & 0x7f) as u8,
                    90 + ((h >> 16) & 0x7f) as u8,
                    90 + ((h >> 24) & 0x7f) as u8,
                ];
                (0..size * size)
                    .flat_map(|p: u32| {
                        let n = ((p.wrapping_mul(40503) >> 3) & 7) as u8;
                        [
                            base[0].saturating_add(n),
                            base[1].saturating_add(n),
                            base[2].saturating_add(n),
                            255,
                        ]
                    })
                    .collect()
            })
            .collect();
        Self {
            size,
            layers,
            surfaces: vec![],
        }
    }

    pub fn is_valid(&self) -> bool {
        let whole = |i: usize| self.surfaces.get(i).is_some_and(|s| s.atlas);
        let square = |l: &[u8]| {
            let side = (l.len() / 4).isqrt();
            side.is_power_of_two() && side * side * 4 == l.len()
        };
        self.size > 0
            && !self.layers.is_empty()
            && self.layers.iter().enumerate().all(|(i, l)| {
                l.len() == (self.size * self.size * 4) as usize || (whole(i) && square(l))
            })
    }
}

/// Averages 2×2 blocks. Alpha is averaged too, so cut-out edges soften.
pub fn downsample(src: &[u8], size: u32) -> Vec<u8> {
    let half = (size / 2).max(1);
    let row = size as usize * 4;
    let last = size as usize - 1;
    let mut out = Vec::with_capacity((half * half * 4) as usize);
    for y in 0..half as usize {
        let top = &src[(2 * y).min(last) * row..][..row];
        let bottom = &src[(2 * y + 1).min(last) * row..][..row];
        for x in 0..half as usize {
            let (a, b) = ((2 * x).min(last) * 4, (2 * x + 1).min(last) * 4);
            out.extend((0..4).map(|c| {
                let sum = u32::from(top[a + c]) + u32::from(top[b + c]);
                let sum = sum + u32::from(bottom[a + c]) + u32::from(bottom[b + c]);
                ((sum + 2) / 4) as u8
            }));
        }
    }
    out
}

/// 一张贴图从原图到一个像素的各级。
fn chain(pixels: &[u8], size: u32) -> Vec<Vec<u8>> {
    let mut levels = vec![pixels.to_vec()];
    let mut side = size;
    for _ in 0..size.ilog2() {
        let next = downsample(&levels[levels.len() - 1], side);
        side = (side / 2).max(1);
        levels.push(next);
    }
    levels
}

/// 一次分头算多少张，再按顺序上传。太大时各级像素一起占的内存多。
const BATCH: usize = 128;

/// The colour pages and their sampler.
pub struct TileArray {
    pub views: [TextureView; PAGES],
    /// 整张贴图的图集。
    pub atlas: Atlas,
    pub sampler: Sampler,
    /// 线性加各向异性，只给 `shaders/tile_smooth.wgsl` 用。
    pub smooth: Sampler,
}

/// One page of `layers` square layers with all mip levels. An unused page is a single texel,
/// because the shaders bind all pages.
pub(super) fn page(device: &Device, label: &str, size: u32, layers: usize) -> Texture {
    let size = if layers == 0 { 1 } else { size };
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size: Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: layers.max(1) as u32,
        },
        mip_level_count: size.ilog2() + 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::Rgba8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

pub(super) fn array_view(texture: &Texture) -> TextureView {
    texture.create_view(&TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    })
}

impl TileArray {
    /// `per_page` is how many layers one texture array holds on this device.
    /// `blocks` 是整张贴图的块，见 [`Atlas`]。
    pub fn new(
        device: &Device,
        queue: &Queue,
        set: &TileSet,
        per_page: usize,
        blocks: &[Vec<u8>],
    ) -> Self {
        assert!(
            set.is_valid(),
            "tile set layers must be square RGBA of equal size"
        );
        let views = pages(&set.layers, per_page).map(|layers| {
            let texture = page(device, "tiles", set.size, layers.len());
            for (n, batch) in layers.chunks(BATCH).enumerate() {
                let chains = super::par::map(batch, |pixels| chain(pixels, set.size));
                for (i, levels) in chains.iter().enumerate() {
                    let layer = n * BATCH + i;
                    let mut size = set.size;
                    for (level, data) in levels.iter().enumerate() {
                        queue.write_texture(
                            TexelCopyTextureInfo {
                                texture: &texture,
                                mip_level: level as u32,
                                origin: Origin3d {
                                    x: 0,
                                    y: 0,
                                    z: layer as u32,
                                },
                                aspect: TextureAspect::All,
                            },
                            data,
                            TexelCopyBufferLayout {
                                offset: 0,
                                bytes_per_row: Some(size * 4),
                                rows_per_image: Some(size),
                            },
                            Extent3d {
                                width: size,
                                height: size,
                                depth_or_array_layers: 1,
                            },
                        );
                        size = (size / 2).max(1);
                    }
                }
                // 和材质图一样逐批提交，中转内存不会攒到整个包那么大。
                queue.submit([]);
            }
            array_view(&texture)
        });
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Nearest,
            min_filter: FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Linear,
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            ..Default::default()
        });
        let smooth = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            anisotropy_clamp: 8,
            ..Default::default()
        });
        Self {
            views,
            atlas: Atlas::new(device, queue, blocks),
            sampler,
            smooth,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downsample_averages_blocks() {
        let src: Vec<u8> = [
            [0u8, 0, 0, 255],
            [100, 100, 100, 255],
            [200, 200, 200, 255],
            [100, 100, 100, 255],
        ]
        .concat();
        assert_eq!(downsample(&src, 2), vec![100, 100, 100, 255]);
    }

    #[test]
    fn placeholder_is_valid() {
        let set = TileSet::placeholder(5);
        assert!(set.is_valid() && set.layers.len() == 5);
    }
}
