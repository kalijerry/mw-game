//! 接在电路灯上的灯头。转角和警示呼吸都用同一游戏时刻，不随绘制次数累加。

use glam::{DVec3, Vec3};
use mw_graphics::voxel::lighting::{Beam, LocalLight};
use mw_items::tools_floodlights_later::BEAM_LENGTH;
use mw_play::ControlledFixture;

pub(super) fn project(id: u64, at: DVec3, fixture: ControlledFixture, now: u64) -> LocalLight {
    let warm = Vec3::new(1., 0.91, 0.76);
    let mut lamp = LocalLight {
        id,
        at,
        color: warm,
        intensity: 5.,
        range: BEAM_LENGTH as f32,
        beam: Beam::Point,
    };
    let direction = match fixture {
        ControlledFixture::Ceiling => {
            lamp.intensity = 1.5;
            lamp.range = 15.;
            return lamp;
        }
        ControlledFixture::Warning { red } => {
            lamp.color = if red {
                Vec3::new(1., 0.035, 0.01)
            } else {
                Vec3::new(1., 0.52, 0.025)
            };
            let phase = (now % 1500) as f32 / 1500.;
            lamp.intensity = 1.5 + (phase * std::f32::consts::TAU).cos();
            lamp.range = 10.;
            return lamp;
        }
        ControlledFixture::Fixed(facing) => {
            let (x, y, z) = facing.dir();
            Vec3::new(x as f32, y as f32, z as f32)
        }
        ControlledFixture::Rotating => {
            let angle = (now % 8000) as f32 / 8000. * std::f32::consts::TAU;
            Vec3::new(angle.cos(), 0., angle.sin())
        }
    };
    lamp.beam = Beam::Spot {
        direction,
        inner: 10_f32.to_radians(),
        outer: 18_f32.to_radians(),
    };
    lamp
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_items::tools_floodlights_later::Facing;

    #[test]
    fn a_quarter_turn_and_a_warning_cycle_use_game_time() {
        let at = DVec3::new(4_000_000_000.5, 4.5, 12.5);
        let axis = |fixture, now| {
            let lamp = project(7, at, fixture, now);
            assert_eq!(lamp.at, at);
            let Beam::Spot { direction, .. } = lamp.beam else {
                panic!("探照灯应为聚光");
            };
            direction
        };
        let fixed = ControlledFixture::Fixed(Facing::North);
        assert_eq!(axis(fixed, 0), Vec3::NEG_Z);
        assert_eq!(axis(fixed, 2000), Vec3::NEG_Z);
        let sweep = ControlledFixture::Rotating;
        assert_eq!(axis(sweep, 8000), Vec3::X);
        assert!(axis(sweep, 2000).distance(Vec3::Z) < 1e-5);

        let red = ControlledFixture::Warning { red: true };
        let yellow = ControlledFixture::Warning { red: false };
        let peak = project(7, at, red, 0);
        assert!(matches!(peak.beam, Beam::Point));
        assert_eq!(project(7, at, red, 1500).intensity, peak.intensity);
        assert!(project(7, at, red, 750).intensity < peak.intensity);
        assert!(project(7, at, yellow, 0).color.y > peak.color.y);
    }
}
