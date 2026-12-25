//! V2 低显存缓冲与槽位复用分配器，并提供精确的逻辑显存统计。
//!
//! 全部骨干张量仅复用 2 个半分辨率特征池（`A0`/`A1`）并在潜在状态更新前复用 `latent[now]`
//! 暂存 1/4 分辨率特征，确保每个调度读写的都是独立缓冲句柄且 4K 逻辑显存 `<= 220 MiB`。

use crate::v2::layout::{V2Widths, LATENT_CHANNELS};
use wgpu::*;

/// 某分辨率下的逻辑显存占用明细（单位：字节）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryReport {
    /// 双缓冲紧凑 10-10-10-2 RGB 历史缓冲（显示分辨率）。
    pub history_bytes: u64,
    /// `correct` 模式的通用超分 `Rgba16Float` 贴图（`scratch` 为 0）。
    pub general_bytes: u64,
    /// 双缓冲 1/2 分辨率 8 通道半精度潜在状态（同时在 `enc2` 阶段复用 `latent[now]`）。
    pub latent_bytes: u64,
    /// 扩张运动（`f16×2`）与对数深度对（`curr|prev` `u16`）。
    pub guides_bytes: u64,
    /// 槽位复用特征缓冲池（`A0 + A1`，位于 1/2 渲染分辨率）。
    pub arena_bytes: u64,
    /// 逻辑显存总计。
    pub total_bytes: u64,
}

impl MemoryReport {
    /// 以 MiB 返回总逻辑显存。
    pub fn total_mib(self) -> f64 {
        self.total_bytes as f64 / (1024.0 * 1024.0)
    }
}

/// 4K 逻辑显存上限（220 MiB）。
pub const MAX_4K_BYTES: u64 = 220 * 1024 * 1024;

/// 纯计算某档位与分辨率下的 V2 逻辑显存占用与双池尺寸（无需创建显卡设备）。
pub fn estimate_v2_memory(
    widths: [usize; 2],
    correct: bool,
    render: [u32; 2],
) -> (MemoryReport, u64) {
    let half = |s: [u32; 2]| s.map(|v| (v / 2).max(1));
    let levels = [render, half(render), half(half(render))];
    let px = |l: usize| u64::from(levels[l][0]) * u64::from(levels[l][1]);
    let feat = |l: usize, ch: usize| px(l) * (ch as u64) * 2;
    let [b, c] = widths;
    let out_px = u64::from(render[0]) * 2 * u64::from(render[1]) * 2;

    let history_bytes = out_px * 4 * 2;
    let general_bytes = if correct { out_px * 8 } else { 0 };
    let latent_single = px(1) * (LATENT_CHANNELS as u64) * 2;
    let latent_bytes = latent_single * 2;
    let guides_bytes = px(0) * 4 * 2;

    debug_assert!(
        feat(2, c) <= latent_single,
        "c 通道超出 latent[now] 复用槽位"
    );
    let arena_single = feat(1, b).max(feat(2, c));
    let arena_bytes = arena_single * 2;
    let total_bytes = history_bytes + general_bytes + latent_bytes + guides_bytes + arena_bytes;
    (
        MemoryReport {
            history_bytes,
            general_bytes,
            latent_bytes,
            guides_bytes,
            arena_bytes,
            total_bytes,
        },
        arena_single,
    )
}

pub struct BuffersV2 {
    pub render: [u32; 2],
    pub display: [u32; 2],
    pub levels: [[u32; 2]; 3],
    pub arenas: [Buffer; 2],
    pub motion: Buffer,
    pub depth_pair: Buffer,
    pub latent: [Buffer; 2],
    pub history: [Buffer; 2],
    pub general: Option<Texture>,
    pub report: MemoryReport,
}

impl BuffersV2 {
    pub fn new(
        device: &Device,
        widths: V2Widths,
        correct: bool,
        render: [u32; 2],
        display: [u32; 2],
    ) -> Result<Self, String> {
        let half = |s: [u32; 2]| s.map(|v| v / 2);
        let levels = [render, half(render), half(half(render))];
        if levels[2].contains(&0) {
            return Err("画面尺寸过小，无法构建 V2 金字塔".into());
        }
        let px0 = u64::from(levels[0][0]) * u64::from(levels[0][1]);
        let px1 = u64::from(levels[1][0]) * u64::from(levels[1][1]);
        let px2 = u64::from(levels[2][0]) * u64::from(levels[2][1]);
        let lat_sz = px1 * (LATENT_CHANNELS as u64) * 2;
        if px2 * (widths.0[1] as u64) * 2 > lat_sz {
            return Err("V2 最深层通道超出 latent[now] 复用槽位容量".into());
        }
        let limits = device.limits();
        let (report, arena_single) = estimate_v2_memory(widths.0, correct, render);
        let cap = limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size);
        let out_px = u64::from(render[0]) * 2 * u64::from(render[1]) * 2;
        let max_buf = arena_single.max(out_px * 4);
        if max_buf > cap {
            return Err(format!(
                "V2 缓冲超出显卡上限（要 {} MiB，上限 {} MiB）",
                max_buf >> 20,
                cap >> 20
            ));
        }
        if correct
            && render
                .iter()
                .any(|v| v * 2 > limits.max_texture_dimension_2d)
        {
            return Err("画面尺寸超出显卡贴图上限".into());
        }
        let storage = |label, size| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            })
        };
        let general = correct.then(|| {
            device.create_texture(&TextureDescriptor {
                label: Some("tsr v2 general"),
                size: Extent3d {
                    width: render[0] * 2,
                    height: render[1] * 2,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba16Float,
                usage: TextureUsages::STORAGE_BINDING
                    | TextureUsages::TEXTURE_BINDING
                    | TextureUsages::COPY_DST,
                view_formats: &[],
            })
        });
        let hist_sz = out_px * 4;
        Ok(Self {
            render,
            display,
            levels,
            arenas: [
                storage("tsr v2 arena0", arena_single),
                storage("tsr v2 arena1", arena_single),
            ],
            motion: storage("tsr v2 motion", px0 * 4),
            depth_pair: storage("tsr v2 depth pair", px0 * 4),
            latent: [
                storage("tsr v2 latent0", lat_sz),
                storage("tsr v2 latent1", lat_sz),
            ],
            history: [
                storage("tsr v2 history0", hist_sz),
                storage("tsr v2 history1", hist_sz),
            ],
            general,
            report,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_4k_fits_within_220_mib_for_all_tiers() {
        for (label, widths, correct) in [
            ("correct-std", [24, 32], true),
            ("correct-lite", [16, 24], true),
            ("scratch-std", [24, 32], false),
            ("scratch-lite", [16, 24], false),
        ] {
            let (report, _) = estimate_v2_memory(widths, correct, [1920, 1080]);
            assert!(
                report.total_bytes <= MAX_4K_BYTES,
                "{label} 4K 逻辑显存超限：{:.2} MiB > 220.00 MiB",
                report.total_mib()
            );
            if !correct {
                assert_eq!(report.general_bytes, 0);
            }
        }
    }

    #[test]
    fn memory_2k_is_substantially_smaller_than_4k() {
        let (m2k, _) = estimate_v2_memory([24, 32], true, [1280, 720]);
        let (m4k, _) = estimate_v2_memory([24, 32], true, [1920, 1080]);
        assert!(m2k.total_mib() < 100.0);
        assert!(m2k.total_bytes < m4k.total_bytes);
    }
}
