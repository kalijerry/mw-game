//! 载具上会转的部件：车轮、推进桨和升力桨。每帧按姿态直接生成网格，和掉落物画在一起。
//!
//! 部件坐标原点在正中，-z 朝车头，+y 朝上，单位 1/16 格；大小见各造型。

use super::motion::Axis;
use super::{solid, Drum, Form, Slots, Solid, UNITS};
use crate::voxel::{ChunkMesh, MeshPart, CHUNK};
use glam::{DVec3, Mat4, Quat, Vec3};
use std::collections::BTreeMap;

/// 画哪一种。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Wheel,
    Propeller,
    Rotor,
}

/// 一个部件摆在世界哪里、怎么转。
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub kind: Kind,
    /// 部件正中，世界坐标。
    pub at: DVec3,
    /// 部件坐标到世界的转向，含自转。
    pub turn: Quat,
    /// 方块光与天光，0..=255。
    pub light: [u8; 2],
}

/// 部件用到的贴图槽位。
#[derive(Clone, Copy, Debug)]
pub struct Tiles {
    pub tyre: u16,
    pub hub: u16,
    pub blade: u16,
    pub brass: u16,
}

/// 三种部件的造型。
pub struct Pieces {
    slots: Slots,
    wheel: Vec<Solid>,
    propeller: Vec<Solid>,
    rotor: Vec<Solid>,
}

fn solid(form: Form, all: &str, cap: &str) -> Solid {
    let named = [("all", all), ("cap", cap)];
    Solid {
        skin: Vec::new(),
        form,
        tex: named.map(|(k, v)| (k.to_string(), v.to_string())).into(),
        turn: None,
        glow: false,
        usage: None,
    }
}

fn drum(axis: Axis, radius: f32, span: [f32; 2], sides: u32) -> Form {
    Form::Drum(Drum {
        axis,
        at: [0.; 3],
        radius,
        hollow: 0.,
        span,
        sides,
        stretch: [1.; 2],
        phase: 0.,
    })
}

impl Pieces {
    /// `radius` 是车轮半径，格。
    pub fn new(tiles: Tiles, radius: f32) -> Self {
        let r = radius * UNITS;
        let slots = [
            ("tyre", tiles.tyre),
            ("hub", tiles.hub),
            ("blade", tiles.blade),
            ("brass", tiles.brass),
        ];
        let bar = |b: [f32; 6]| solid(Form::Box(b), "blade", "blade");
        Self {
            slots: slots.map(|(k, v)| (k.to_string(), v)).into(),
            wheel: vec![
                solid(drum(Axis::X, r, [-5., 5.], 16), "tyre", "tyre"),
                solid(drum(Axis::X, r * 0.6, [-6., 6.], 12), "hub", "hub"),
                solid(drum(Axis::X, r * 0.18, [-7., 7.], 8), "brass", "brass"),
            ],
            propeller: vec![
                solid(drum(Axis::Z, 3., [-6., 8.], 8), "brass", "brass"),
                bar([-1.5, -20., -5., 1.5, 20., -3.5]),
                bar([-20., -1.5, -5., 20., 1.5, -3.5]),
            ],
            rotor: vec![
                solid(drum(Axis::Y, 2., [-8., 6.], 8), "brass", "brass"),
                bar([-24., 4., -1.5, 24., 5., 1.5]),
                bar([-1.5, 4., -24., 1.5, 5., 24.]),
            ],
        }
    }

    /// 按所在区块分好的网格。
    pub fn meshes(&self, pieces: &[Piece], revision: u64) -> Vec<ChunkMesh> {
        let mut out: BTreeMap<[i64; 3], MeshPart> = BTreeMap::new();
        for p in pieces {
            let key = (p.at / f64::from(CHUNK)).floor();
            let inside = (p.at - key * f64::from(CHUNK)).as_vec3();
            let world = Mat4::from_rotation_translation(p.turn, inside)
                * Mat4::from_scale(Vec3::splat(1. / UNITS));
            let solids = match p.kind {
                Kind::Wheel => &self.wheel,
                Kind::Propeller => &self.propeller,
                Kind::Rotor => &self.rotor,
            };
            let style = solid::Style {
                slots: &self.slots,
                light: p.light,
                near: None,
                coarse: false,
            };
            let part = out.entry(key.as_i64vec3().to_array()).or_default();
            for s in solids {
                solid::push(s, world, &style, part);
            }
        }
        out.into_iter()
            .map(|(key, opaque)| ChunkMesh {
                key,
                revision,
                opaque,
                ..Default::default()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wheel_is_as_big_as_the_physics_says_and_stays_in_place() {
        let tiles = Tiles {
            tyre: 1,
            hub: 2,
            blade: 3,
            brass: 4,
        };
        let pieces = Pieces::new(tiles, 1.);
        let at = DVec3::new(20., 65., -3.);
        let wheel = |at| Piece {
            kind: Kind::Wheel,
            at,
            turn: Quat::from_rotation_x(0.7),
            light: [0, 255],
        };
        let meshes = pieces.meshes(&[wheel(at)], 1);
        assert_eq!(meshes.len(), 1);
        assert_eq!(meshes[0].key, [1, 4, -1]);
        assert!(meshes[0].opaque.is_valid());
        let origin = DVec3::from(meshes[0].origin());
        let far = |v: &crate::voxel::ChunkVertex| {
            let d = Vec3::from(v.pos) + (origin - at).as_vec3();
            d.y.hypot(d.z)
        };
        let most = meshes[0].opaque.vertices.iter().map(far).fold(0., f32::max);
        assert!((most - 1.).abs() < 0.02, "{most}");

        // 区块边长的整数倍以外，形状一模一样。
        let far = 6_243_750_000 * i64::from(CHUNK);
        let away = pieces.meshes(&[wheel(at + DVec3::X * far as f64)], 1);
        assert_eq!(away[0].key, [6_243_750_001, 4, -1]);
        assert_eq!(away[0].opaque.vertices, meshes[0].opaque.vertices);
    }
}
