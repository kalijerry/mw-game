//! 光学参数放在介质表的第二行，与各层静态系数分开更新。
use super::{media, VoxelRenderer};
use crate::voxel::pack::Tier;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassOptics {
    /// 随档、关闭 (0)、近层简化 (1)、双界面 (2)。
    pub mode: Option<u8>,
    pub reflection: f32,
    pub glass_focus: f32,
    pub ice_focus: f32,
}

impl Default for GlassOptics {
    fn default() -> Self {
        Self {
            mode: None,
            reflection: 0.04,
            glass_focus: 0.65,
            ice_focus: 0.8,
        }
    }
}

impl GlassOptics {
    fn values(self, tier: Tier) -> [f32; 4] {
        let mode = self
            .mode
            .unwrap_or(if tier == Tier::Cinema { 2 } else { 0 })
            .min(2);
        if mode == 0 {
            return [0.; 4];
        }
        let finite = |v: f32, hi| if v.is_finite() { v.clamp(0., hi) } else { 0. };
        [
            f32::from(mode),
            finite(self.reflection, 1.),
            finite(self.glass_focus, 2.),
            finite(self.ice_focus, 2.),
        ]
    }
}

impl VoxelRenderer {
    pub fn set_glass_optics(&mut self, next: GlassOptics) {
        if self.glass == next {
            return;
        }
        let tier = self.tier();
        // 反射率和折射仅影响观察方向。聚光改变时才更新近场太阳染色图。
        if self.glass.values(tier)[2..] != next.values(tier)[2..] {
            self.casters[0].cache.reset();
        }
        self.glass = next;
    }

    pub(in crate::voxel) fn sync_glass_optics(&mut self, device: &wgpu::Device) {
        let values = self.glass.values(self.tier());
        if self.glass_sent != values {
            self.queue.write_buffer(
                self.surfaces.media(device),
                media::OPTICS_OFFSET,
                bytemuck::bytes_of(&values),
            );
            self.glass_sent = values;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_cinema_enables_glass_by_default() {
        let mut o = GlassOptics::default();
        for tier in [
            Tier::Baseline,
            Tier::Low,
            Tier::Medium,
            Tier::High,
            Tier::Top,
        ] {
            assert_eq!(o.values(tier), [0.; 4]);
        }
        assert_eq!(o.values(Tier::Cinema)[0], 2.);
        o.mode = Some(1);
        o.reflection = 2.;
        o.glass_focus = f32::NAN;
        assert_eq!(o.values(Tier::Top), [1., 1., 0., 0.8]);
        o.mode = Some(0);
        assert_eq!(o.values(Tier::Cinema), [0.; 4]);
    }
}
