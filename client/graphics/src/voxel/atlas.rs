//! 手画机器的整张贴图：单独一个只放颜色的纹理数组，不占方块贴图的三页层。
//!
//! 一块是一张正方形图（4×4 张展开小层），每一大层排 [`ACROSS`]×[`ACROSS`] 块。显存放不下时
//! 整个图集一档一档缩小，最后连最小档也放不下就不建，机器照常画出形状，并给出提示。

use super::textures::{array_view, downsample, page};
use wgpu::*;

/// 图集在颜色绑定组里的绑定号。
pub(super) const BINDING: u32 = 15;
/// 一大层每边排几块，与 `shaders/atlas.wgsl` 相同。
const ACROSS: u32 = 8;
/// 缩到一块这么大还放不下就放弃。
const LEAST: u32 = 16;

/// 建好的图集。
pub struct Atlas {
    pub view: TextureView,
    /// 一块实际的边长，没建时为 0。
    pub side: u32,
    /// 缩小了或没建成时给玩家看的话。
    pub note: Option<String>,
}

fn side_of(block: &[u8]) -> u32 {
    (block.len() / 4).isqrt() as u32
}

/// 缩小或按像素放大到 `to` 见方。两边都是 2 的幂。
fn fit(block: &[u8], to: u32) -> Vec<u8> {
    let mut side = side_of(block);
    let mut out = block.to_vec();
    while side > to {
        out = downsample(&out, side);
        side /= 2;
    }
    if side < to {
        let by = (to / side) as usize;
        let row = side as usize * 4;
        out = out
            .chunks_exact(row)
            .flat_map(|line| {
                let wide: Vec<u8> = line.chunks_exact(4).flat_map(|p| p.repeat(by)).collect();
                wide.repeat(by)
            })
            .collect();
    }
    out
}

/// 级数到一张小层缩成一个像素为止，再往下相邻的小层会混在一起。
fn levels(side: u32) -> u32 {
    side.ilog2().saturating_sub(1).max(1)
}

fn create(device: &Device, side: u32, layers: u32) -> Result<Texture, String> {
    let limits = device.limits();
    if side * ACROSS > limits.max_texture_dimension_2d || layers > limits.max_texture_array_layers {
        return Err("超过显卡的贴图尺寸或层数上限".into());
    }
    crate::guarded(device, || {
        device.create_texture(&TextureDescriptor {
            label: Some("painted atlas"),
            size: Extent3d {
                width: side * ACROSS,
                height: side * ACROSS,
                depth_or_array_layers: layers,
            },
            mip_level_count: levels(side),
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        })
    })
}

fn upload(queue: &Queue, texture: &Texture, index: u32, side: u32, block: &[u8]) {
    let (x, y) = (index % ACROSS, index / ACROSS % ACROSS);
    let layer = index / (ACROSS * ACROSS);
    let mut data = fit(block, side);
    let mut at = side;
    for level in 0..levels(side) {
        queue.write_texture(
            TexelCopyTextureInfo {
                texture,
                mip_level: level,
                origin: Origin3d {
                    x: x * at,
                    y: y * at,
                    z: layer,
                },
                aspect: TextureAspect::All,
            },
            &data,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(at * 4),
                rows_per_image: Some(at),
            },
            Extent3d {
                width: at,
                height: at,
                depth_or_array_layers: 1,
            },
        );
        if at > 1 {
            data = downsample(&data, at);
            at /= 2;
        }
    }
}

impl Atlas {
    /// `blocks` 是各块的 RGBA 像素，边长是 2 的幂，可以各不相同。
    pub(super) fn new(device: &Device, queue: &Queue, blocks: &[Vec<u8>]) -> Self {
        let drawn = blocks.iter().map(|b| side_of(b)).max().unwrap_or(0);
        Self::within(device, queue, blocks, drawn)
    }

    /// 同 [`Self::new`]，一块最大 `most` 见方。
    fn within(device: &Device, queue: &Queue, blocks: &[Vec<u8>], most: u32) -> Self {
        let layers = (blocks.len() as u32).div_ceil(ACROSS * ACROSS);
        let mut side = most;
        let mut why = String::new();
        while !blocks.is_empty() && side >= LEAST {
            match create(device, side, layers) {
                Ok(texture) => {
                    for (k, batch) in blocks.chunks(64).enumerate() {
                        for (i, block) in batch.iter().enumerate() {
                            upload(queue, &texture, (k * 64 + i) as u32, side, block);
                        }
                        queue.submit([]);
                    }
                    let drawn = blocks.iter().map(|b| side_of(b)).max().unwrap_or(0);
                    let note = (side < drawn)
                        .then(|| format!("显存不够，手画机器贴图降到 {}/{drawn}：{why}", side));
                    return Self {
                        view: array_view(&texture),
                        side,
                        note,
                    };
                }
                Err(e) => why = e,
            }
            side /= 2;
        }
        let note = (!blocks.is_empty()).then(|| format!("显存装不下手画机器贴图，已略过：{why}"));
        Self {
            view: array_view(&page(device, "no atlas", 1, 0)),
            side: 0,
            note,
        }
    }
}

#[cfg(test)]
mod tests;
