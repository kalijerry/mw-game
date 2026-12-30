//! 固定光刻间机位和同一区块内的闭合移动路线。

use glam::Vec3;
use mw_play::VistaView;
use mw_scene::scene::{Cube, Frame};
use serde_json::{json, Value};

pub(super) const CHUNKS: (i32, i32) = (17, 7);
pub(super) const PERIOD: u32 = 120;
const STRIDE: f32 = 1.5;
const TURN: f32 = 8.;
const TILT: f32 = 1.;

pub(super) struct Station {
    pub key: String,
    pub at: VistaView,
}

impl Station {
    pub fn walking(&self) -> bool {
        self.key == "walk"
    }

    pub fn frame<'a>(&self, index: i32, cubes: &'a [Cube]) -> Frame<'a> {
        let phase = index as f32 * std::f32::consts::TAU / PERIOD as f32;
        let (stride, turn, tilt) = if self.walking() {
            (STRIDE * phase.sin(), TURN * phase.sin(), TILT * phase.cos())
        } else {
            (0., 0., 0.)
        };
        let at = &self.at;
        let direction = |yaw, pitch| mw_player::Look { yaw, pitch }.direction();
        let center = direction(at.yaw.to_radians(), at.pitch.to_radians());
        let side = center.cross(Vec3::Y).normalize();
        Frame {
            eye: (Vec3::from(at.eye) + side * stride).as_dvec3(),
            forward: direction((at.yaw + turn).to_radians(), (at.pitch + tilt).to_radians()),
            up: Vec3::Y,
            seconds: if self.walking() {
                index as f32 / 60.
            } else {
                0.
            },
            landscape: &[],
            structures: cubes,
            revision: 1,
            moving: &[],
            fov: 0.,
            far: at.chunks.0 as f32 * 16. * 1.5,
        }
    }

    pub fn metadata(&self) -> Value {
        json!({
            "eye": self.at.eye, "yaw": self.at.yaw, "pitch": self.at.pitch,
            "hours": self.at.hours, "weather": self.at.weather, "chunks": self.at.chunks,
            "motion": self.walking().then_some(json!({
                "period_frames": PERIOD, "seconds_per_frame": 1. / 60.,
                "side_amplitude_blocks": STRIDE, "yaw_amplitude_degrees": TURN,
                "pitch_amplitude_degrees": TILT
            }))
        })
    }

    pub fn shot_frames(&self, samples: u32) -> Vec<u32> {
        let mut frames = vec![0];
        if self.walking() {
            frames.extend([samples / 4, samples / 2, samples * 3 / 4, samples - 1]);
            frames.dedup();
        }
        frames
    }
}
