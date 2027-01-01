//! 影视水光学。沿用水面档位和帧常量，无需增建贴图或切换管线。
use crate::voxel::VoxelRenderer;

/// 仅在影视水面启用的近景光学。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterOptics {
    /// 水面折射追踪。
    pub refraction: bool,
    /// 光影弯折。
    pub bending: bool,
    /// 日月焦散。
    pub sun: bool,
    /// 焦散色散。
    pub dispersion: bool,
    /// 灯光入水。
    pub from_above: bool,
    /// 水下灯反投。
    pub from_below: bool,
    /// 水中聚光束。
    pub beams: bool,
    /// 积水反光。
    pub puddles: bool,
    /// 作用半径，单位为格。
    pub range: f32,
}

impl Default for WaterOptics {
    fn default() -> Self {
        Self {
            refraction: true,
            bending: true,
            sun: true,
            dispersion: true,
            from_above: true,
            from_below: true,
            beams: true,
            puddles: true,
            range: 40.,
        }
    }
}

impl VoxelRenderer {
    /// 只改后续帧的水光学常量。
    pub fn set_water_optics(&mut self, mut opts: WaterOptics) {
        opts.range = if opts.range.is_finite() {
            opts.range.clamp(8., 96.)
        } else {
            WaterOptics::default().range
        };
        self.water.optics = opts;
    }

    pub(in crate::voxel) fn water_optics(&self) -> [f32; 4] {
        if !self.cinematic_water() {
            return [0.; 4];
        }
        let o = self.water.optics;
        // 顺序与 water_caustic_rt.wgsl 的位标志一致。半径同时区分旧档与影视全关。
        let flags = [
            o.refraction,
            o.bending,
            o.sun,
            o.dispersion,
            o.from_above,
            o.from_below,
            o.beams,
            o.puddles,
        ]
        .iter()
        .enumerate()
        .fold(0u8, |bits, (i, enabled)| bits | (u8::from(*enabled) << i));
        [
            o.range,
            f32::from(flags),
            0.,
            self.water.over.map_or(-1e6, |s| s.surface),
        ]
    }
}
