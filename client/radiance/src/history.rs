//! 先排除不连续的帧，再交给逐像素重投影。视点按渲染原点拆开，跨原点不损失精度。
use glam::Vec3;
use mw_graphics::effect::GeometryInputs;

#[derive(Clone, Copy)]
pub struct Stamp {
    revision: [u64; 2],
    origin: [i64; 2],
    eye: Vec3,
    direction: Vec3,
    light: Vec3,
}

impl Stamp {
    pub fn of(input: &GeometryInputs<'_>, revision: [u64; 2]) -> Self {
        let frame = &input.frame;
        let day = input.daylight;
        Self {
            revision,
            origin: frame.origin,
            eye: frame.eye,
            direction: frame.eye_proj.row(3).truncate().normalize_or_zero(),
            light: day.main_on_average() + day.sky[0],
        }
    }

    pub fn accepts(self, last: Self) -> bool {
        let delta = self.eye - last.eye
            + Vec3::new(
                self.origin[0].wrapping_sub(last.origin[0]) as f32,
                0.,
                self.origin[1].wrapping_sub(last.origin[1]) as f32,
            );
        // 单帧跨两格、转过约 25°、光源突变或拆改后，探针与屏幕历史一起作废。
        self.revision == last.revision
            && delta.length_squared() <= 4.
            && self.direction.dot(last.direction) >= 0.906
            && (self.light - last.light).abs().max_element()
                <= 0.04 + 0.25 * self.light.max_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_motion_reprojects_but_edits_cuts_and_flashes_reset() {
        let a = Stamp {
            revision: [1, 2],
            origin: [0, 0],
            eye: Vec3::X * 4095.,
            direction: Vec3::Z,
            light: Vec3::ONE,
        };
        let b = Stamp {
            origin: [4096, 0],
            eye: Vec3::ZERO,
            ..a
        };
        assert!(b.accepts(a));
        assert!(!Stamp {
            eye: Vec3::X * 2.,
            ..b
        }
        .accepts(a));
        assert!(!Stamp {
            direction: Vec3::X,
            ..b
        }
        .accepts(a));
        assert!(!Stamp {
            revision: [1, 3],
            ..b
        }
        .accepts(a));
        assert!(!Stamp {
            light: Vec3::ZERO,
            ..b
        }
        .accepts(a));
    }
}
