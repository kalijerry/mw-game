//! 固定在世界坐标上的三层稀疏地表。每层只存高度和地表色，移动时复用交集。

use half::f16;
use std::sync::Arc;
use wgpu::*;

const SIDE: usize = 160;
const STEPS: [i64; 3] = [64, 256, 1024];
const AREA: usize = SIDE * SIDE;
type Pixels = Arc<Vec<[u16; 4]>>;

/// 外层共用的中心。保持每一级的采样点锁在相同的世界格上。
pub fn ring_center(at: [i64; 2]) -> [i64; 2] {
    at.map(|v| v.saturating_add(512).div_euclid(1024) * 1024)
}

/// 一份可整体替换的外围地形。只从完整样本打包，取消时保留旧图。
#[derive(Clone)]
pub struct Rings {
    center: [i64; 2],
    high: f32,
    pixels: Pixels,
}

fn encode(height: f16, color: Option<[u8; 3]>) -> [u16; 4] {
    let c = |v: u8| f16::from_f32(f32::from(v) / 255.).to_bits();
    match color {
        Some([r, g, b]) => [c(r), c(g), c(b), height.to_bits()],
        // 红通道为负表示水面，保留临岸插值用的绿色和蓝色。
        None => [
            f16::from_f32(-1.).to_bits(),
            c(73),
            c(111),
            height.to_bits(),
        ],
    }
}

impl Rings {
    /// 在三层各自最近的格点叠加建筑峰顶，返回是否抬高了至少一个样本。
    /// 只在首次真正覆盖时复制像素。自然地形留给下一次移动或拆除建筑时重用。
    pub fn raise(&mut self, at: [i64; 2], top: f32, color: [u8; 3]) -> bool {
        if !top.is_finite() {
            return false;
        }
        let height = f16::from_f32(top.min(f16::MAX.to_f32()));
        let mut raised = false;
        let side = SIDE as i64;
        let delta = [0, 1].map(|i| at[i].saturating_sub(self.center[i]));
        for (level, step) in STEPS.into_iter().enumerate() {
            // 先做整数相对位移，负半格与正半格都向坐标增大的方向取整。
            let [x, z] = delta.map(|v| v.saturating_add(step / 2).div_euclid(step) + side / 2);
            if !(0..side).contains(&x) || !(0..side).contains(&z) {
                continue;
            }
            let i = level * AREA + z as usize * SIDE + x as usize;
            if height > f16::from_bits(self.pixels[i][3]) {
                Arc::make_mut(&mut self.pixels)[i] = encode(height, Some(color));
                raised = true;
            }
        }
        if raised {
            self.high = self.high.max(height.to_f32());
        }
        raised
    }
}

/// 一个世界独占的外层采样缓存。调用方在换世界时丢弃。
#[derive(Default)]
pub struct RingSampler {
    previous: Option<Rings>,
}

impl RingSampler {
    /// 从世界列取顶面高度（方块）和显示编码的颜色。水面用 None，只补上新进入的行列。
    pub fn sample(
        &mut self,
        center: [i64; 2],
        expired: impl Fn() -> bool,
        mut column: impl FnMut(i64, i64) -> (f32, Option<[u8; 3]>),
    ) -> Option<Rings> {
        self.sample_tiered(center, expired, |x, z, _| column(x, z))
    }

    /// 与窗口中每个取样点一起传递其覆盖的格片边长，供极远区域选择概览。
    pub fn sample_tiered(
        &mut self,
        center: [i64; 2],
        expired: impl Fn() -> bool,
        mut column: impl FnMut(i64, i64, i64) -> (f32, Option<[u8; 3]>),
    ) -> Option<Rings> {
        let center = ring_center(center);
        if let Some(previous) = self.previous.as_ref().filter(|r| r.center == center) {
            return (!expired()).then(|| previous.clone());
        }
        let side = SIDE as i64;
        let mut samples = Vec::with_capacity(AREA * STEPS.len());
        let mut high = f32::NEG_INFINITY;
        for (level, step) in STEPS.into_iter().enumerate() {
            let reuse = self.previous.as_ref().map(|old| {
                let shift = |i: usize| center[i].saturating_sub(old.center[i]) / step;
                (shift(0), shift(1), &old.pixels)
            });
            for z in 0..side {
                if expired() {
                    return None;
                }
                for x in 0..side {
                    let sample = reuse
                        .and_then(|(dx, dz, data)| {
                            let (u, v) = (x + dx, z + dz);
                            ((0..side).contains(&u) && (0..side).contains(&v))
                                .then(|| data[level * AREA + (v * side + u) as usize])
                        })
                        .unwrap_or_else(|| {
                            let at = |i: usize, n| center[i].saturating_add((n - side / 2) * step);
                            // 每格独立编码。新进入的山峰不能改变重叠区域的高度精度。
                            let (y, color) = column(at(0, x), at(1, z), step);
                            encode(f16::from_f32(y), color)
                        });
                    high = high.max(f16::from_bits(sample[3]).to_f32());
                    samples.push(sample);
                }
            }
        }
        let rings = Rings {
            center,
            high,
            pixels: Arc::new(samples),
        };
        self.previous = Some(rings.clone());
        Some(rings)
    }
}

/// 三个等大的层纵向排在同一张图上。纹理坐标在各层内部截断。
pub(crate) struct Atlas {
    image: Texture,
    pub view: TextureView,
    pub linear: Sampler,
    loaded: Option<([i64; 2], f32)>,
}

impl Atlas {
    pub fn new(device: &Device) -> Self {
        let image = device.create_texture(&TextureDescriptor {
            label: Some("horizon rings"),
            size: Extent3d {
                width: SIDE as u32,
                height: (SIDE * STEPS.len()) as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = image.create_view(&TextureViewDescriptor::default());
        let linear = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        Self {
            image,
            view,
            linear,
            loaded: None,
        }
    }

    pub fn set(&mut self, queue: &Queue, rings: Rings) {
        self.loaded = Some((rings.center, rings.high));
        queue.write_texture(
            self.image.as_image_copy(),
            bytemuck::cast_slice(rings.pixels.as_slice()),
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIDE as u32 * 8),
                rows_per_image: None,
            },
            self.image.size(),
        );
    }

    pub fn uniform(&self, origin: [i64; 2], eye: [f32; 3]) -> [f32; 4] {
        let Some((center, high)) = self.loaded else {
            return [0.; 4];
        };
        let x = center[0].saturating_sub(origin[0]) as f32;
        let z = center[1].saturating_sub(origin[1]) as f32;
        // 传送到图外时宁可暂时沿用现有地平线，也不能拿边缘一行铺满视野。
        if (x - eye[0]).abs().max((z - eye[2]).abs()) > 960. {
            return [0.; 4];
        }
        [x, z, high, 1.]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_peak_does_not_move_existing_samples() {
        let mut cache = RingSampler::default();
        let sample = |x: i64, _| {
            let height = if x >= 81920 {
                240.
            } else if x < 0 {
                -2.
            } else {
                50.25
            };
            (height, Some([14, 32, 65]))
        };
        let a = cache.sample([0, 0], || false, sample).unwrap();
        let b = cache.sample([1024, 0], || false, sample).unwrap();
        assert!(b.high > a.high);
        for (layer, step) in STEPS.into_iter().enumerate() {
            let i = layer * AREA + 80 * SIDE + 80;
            assert_eq!(a.pixels[i], b.pixels[i - (1024 / step) as usize]);
            assert_eq!(f16::from_bits(a.pixels[i][3]).to_f32(), 50.25);
        }
    }

    #[test]
    fn only_visible_higher_peaks_copy_pixels() {
        let mut sampler = RingSampler::default();
        let mut rings = sampler
            .sample([0, 0], || false, |_, _| (80., None))
            .unwrap();
        let terrain = sampler.previous.as_ref().unwrap();
        assert!(!rings.raise([1 << 40, 0], 200., [1; 3]));
        assert!(!rings.raise([0, 0], 70., [1; 3]));
        assert!(Arc::ptr_eq(&rings.pixels, &terrain.pixels));
        let color = [31, 72, 160];
        assert!(rings.raise([0, 0], 200., color));
        assert_eq!((terrain.high, rings.high), (80., 200.));
        assert!(!Arc::ptr_eq(&rings.pixels, &terrain.pixels));
        for layer in 0..STEPS.len() {
            let index = layer * AREA + 80 * SIDE + 80;
            assert_eq!(
                rings.pixels[index],
                encode(f16::from_f32(200.), Some(color))
            );
            assert_eq!(terrain.pixels[index], encode(f16::from_f32(80.), None));
        }
    }
}
