//! 只在安装远景时从当前方块表抽取地表材质。每张图独立缩小，边缘不会串到邻图。
use std::collections::HashMap;
use wgpu::*;

pub(super) const SIDE: u32 = 32;
pub(super) const LEVELS: u32 = SIDE.ilog2() + 1;
pub(super) const LAYERS: u32 = 256;

/// 远景地表的顶面和侧面贴图。零号表示缺图，着色器退回高度场本色。
#[derive(Default)]
pub struct SurfaceAtlas {
    ids: HashMap<String, [u8; 2]>,
    levels: [Vec<u8>; LEVELS as usize],
}

fn natural(name: &str) -> bool {
    let short = name.rsplit(':').next().unwrap_or_default();
    matches!(
        short,
        "grass" | "stone" | "dirt" | "sand" | "gravel" | "snow" | "ice" | "clay" | "mud"
    ) || short.starts_with("biome_surface_")
        || short.starts_with("topsoil_")
        || short.starts_with("rock_")
}

impl SurfaceAtlas {
    /// 从方块六面贴图索引和正方形 RGBA 图层构建，优先保留天然地表。
    pub fn new(blocks: &[(String, [u16; 6])], size: u32, layers: &[Vec<u8>]) -> Self {
        let mut atlas = Self::default();
        let mut indices = HashMap::new();
        let mut assign = |id: u16| {
            *indices.entry(id).or_insert_with(|| {
                let next = atlas.levels[0].len() / (4 * SIDE * SIDE) as usize + 1;
                if id == 0 || next >= LAYERS as usize {
                    return 0;
                }
                let Some(src) = layers.get(usize::from(id)) else {
                    return 0;
                };
                if !append(&mut atlas.levels, size, src) {
                    return 0;
                }
                next as u8
            })
        };
        for first in [true, false] {
            for (name, faces) in blocks.iter().filter(|(n, _)| natural(n) == first) {
                let pair = [assign(faces[2]), assign(faces[0])];
                if pair != [0, 0] {
                    atlas.ids.insert(name.clone(), pair);
                }
            }
        }
        atlas
    }

    /// 顶面、侧面层号。调用方可以在贴图缺失时保留原来的颜色。
    pub fn layers(&self, name: &str) -> [u8; 2] {
        self.ids.get(name).copied().unwrap_or_default()
    }

    pub(super) fn upload(&self, queue: &Queue, texture: &Texture) {
        for (level, bytes) in self.levels.iter().enumerate() {
            let side = SIDE >> level;
            let count = bytes.len() as u32 / (4 * side * side);
            if count == 0 {
                continue;
            }
            queue.write_texture(
                TexelCopyTextureInfo {
                    texture,
                    mip_level: level as u32,
                    origin: Origin3d { x: 0, y: 0, z: 1 },
                    aspect: TextureAspect::All,
                },
                bytes,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * side),
                    rows_per_image: Some(side),
                },
                Extent3d {
                    width: side,
                    height: side,
                    depth_or_array_layers: count,
                },
            );
        }
    }
}

// 按透明度加权的线性光平均。末级是整面的反照率，透明黑像素不拖暗实色。
static LINEAR: std::sync::LazyLock<[u32; 256]> = std::sync::LazyLock::new(|| {
    std::array::from_fn(|i| {
        let v = i as f32 / 255.;
        let linear = if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
        (linear * 65535.).round() as u32
    })
});

// 反查表只有 64 KiB，编码时避免每个通道逐次二分。
static ENCODED: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
    let mut i = 0;
    (0..=65535)
        .map(|v| {
            while i < 255 && 2 * v >= LINEAR[i] + LINEAR[i + 1] {
                i += 1;
            }
            i as u8
        })
        .collect()
});

fn append(levels: &mut [Vec<u8>], size: u32, src: &[u8]) -> bool {
    if size == 0 || size > 4096 || src.len() != (size * size * 4) as usize {
        return false;
    }
    let n = SIDE as usize;
    let linear = &*LINEAR;
    let encoded = &*ENCODED;
    let mut image = [[0u32; 4]; (SIDE * SIDE) as usize];
    for (i, sample) in image.iter_mut().enumerate() {
        let at = |v: usize| (2 * v + 1) * size as usize / (2 * n);
        let start = (at(i / n) * size as usize + at(i % n)) * 4;
        let p = &src[start..start + 4];
        let alpha = u32::from(p[3]);
        *sample = [0, 1, 2, 3].map(|j| {
            if j == 3 {
                alpha
            } else {
                linear[p[j] as usize] * alpha
            }
        });
    }
    let mut side = n;
    for level in levels {
        if side == n && size == SIDE {
            level.extend_from_slice(src);
        } else {
            for &[r, g, b, a] in &image[..side * side] {
                level.extend([r, g, b].map(|v| encoded[(v / a.max(1)).min(65535) as usize]));
                level.push(a as u8);
            }
        }
        let half = side / 2;
        for z in 0..half {
            for x in 0..half {
                let i = 2 * (z * side + x);
                image[z * half + x] = std::array::from_fn(|k| {
                    (image[i][k]
                        + image[i + 1][k]
                        + image[i + side][k]
                        + image[i + side + 1][k]
                        + 2)
                        / 4
                });
            }
        }
        side = half;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mip_chain_filters_in_linear_light_without_transparent_borders() {
        let src = [0, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0];
        let layers = vec![vec![], src.to_vec(), vec![0; 16]];
        let atlas = SurfaceAtlas::new(&[("base:stone".into(), [2, 2, 1, 1, 1, 1])], 2, &layers);
        for (i, bytes) in atlas.levels.iter().enumerate() {
            let side = (SIDE >> i) as usize;
            assert_eq!(bytes.len(), 2 * side * side * 4);
            assert!(bytes[side * side * 4..].iter().all(|&v| v == 0));
        }
        let last = atlas.levels.last().unwrap();
        assert_eq!(&last[..4], &[187, 187, 187, 128]);
    }
}
