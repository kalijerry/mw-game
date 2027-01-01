//! 这一帧的参数和曝光贴图，三步各写各的一份。
use super::kit;
use crate::caps::Level;
use crate::lens::LensInputs;
use wgpu::*;

/// 可见比例跟随的时间常数，毫秒。
const FOLLOW_MS: f32 = 80.;

/// 质量只决定分辨率和取样数。
pub(super) struct Cost {
    pub visibility_samples: u32,
    /// 亮点图相对画面缩几倍。
    pub highlight_shrink: u32,
    spot_rings: u32,
    halo_taps: u32,
}

impl Cost {
    pub(super) fn of(quality: Level) -> Self {
        let (visibility_samples, highlight_shrink, spot_rings, halo_taps) = match quality {
            Level::Off | Level::Low => (8, 8, 3, 16),
            Level::Medium => (16, 4, 3, 24),
            Level::High => (32, 4, 4, 28),
            Level::Top | Level::Cinema => (32, 4, 4, 32),
        };
        Self {
            visibility_samples,
            highlight_shrink,
            spot_rings,
            halo_taps,
        }
    }
}

/// 布局同着色器里的 `Frame`。
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Data {
    at: [[f32; 4]; 2],
    color: [[f32; 4]; 2],
    a: [f32; 4],
    b: [f32; 4],
    view: [f32; 4],
    q: [f32; 4],
}

/// 强度里的非数和负数当 0。
pub(super) fn strength(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0., 4.)
    } else {
        0.
    }
}

pub(super) struct FrameBuffer {
    pub buffer: Buffer,
    /// 没给曝光时占位。
    spare: TextureView,
}

impl FrameBuffer {
    pub(super) fn new(device: &Device) -> Self {
        Self {
            buffer: device.create_buffer(&BufferDescriptor {
                label: Some("optics frame"),
                size: std::mem::size_of::<Data>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            spare: kit::view(&kit::texture(device, [1, 1], 1, kit::MONO)),
        }
    }

    pub(super) fn exposure<'a>(&'a self, inputs: &LensInputs<'a>) -> &'a TextureView {
        inputs.exposure.unwrap_or(&self.spare)
    }

    /// 写这一帧的参数。`first` 时可见比例直接取当前值。
    pub(super) fn write(
        &self,
        queue: &Queue,
        inputs: &LensInputs<'_>,
        size: [u32; 2],
        first: bool,
    ) {
        let cost = Cost::of(inputs.settings.quality);
        let o = inputs.settings.optics;
        let finite = |v: f32| if v.is_finite() { v } else { 0. };
        let at = inputs.sky.map(|s| match s.at {
            Some([x, y]) if x.is_finite() && y.is_finite() => {
                [x, y, finite(s.radius).clamp(0., 0.5), 1.]
            }
            _ => [0.; 4],
        });
        let color = inputs.sky.map(|s| {
            let [r, g, b] = s.color.map(|v| finite(v).clamp(0., 60000.));
            [r, g, b, 0.]
        });
        let follow = 1. - (-finite(inputs.delta_ms).max(0.) / FOLLOW_MS).exp();
        let aspect = size[0] as f32 / size[1].max(1) as f32;
        let data = Data {
            at,
            color,
            a: [o.flare, o.ghosts, o.light_spots, o.starburst].map(strength),
            b: [o.halo, o.dirt, o.haze_glare, o.point_spread].map(strength),
            view: [
                aspect,
                cost.visibility_samples as f32,
                if first { 1. } else { follow },
                f32::from(u8::from(inputs.exposure.is_some())),
            ],
            q: [
                cost.spot_rings as f32,
                cost.halo_taps as f32,
                (cost.highlight_shrink / 2) as f32,
                0.,
            ],
        };
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&data));
    }
}
