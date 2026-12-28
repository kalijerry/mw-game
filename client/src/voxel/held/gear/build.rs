//! 按造型数据拼出网格：弓弩另外在定位点之间拉弦、搭箭。

use super::{model, Gear, GearKind, CORD};
use crate::voxel::arrow_mesh::SHAFT;
use crate::voxel::held::{push_box, Quad, FACES};
use glam::{Mat4, Vec3};

/// 贴图上一格见方的长度：16 像素铺半格，和图标薄片一样大。
const TILE_SPAN: f32 = 0.5;
/// 弦的粗细。
const STRING: f32 = 0.008;
/// 单拿一支箭时：往后挪到握在中段，再朝前上方斜着。
const ARROW_BACK: f32 = -0.2;
const ARROW_TILT: f32 = -0.75;

/// 一个中心在原点、尺寸为 `size` 的盒子，经 `place` 摆放。贴图按实际尺寸裁取，
/// 像素大小在各部件上一致。
fn solid(out: &mut Vec<Quad>, place: Mat4, size: [f32; 3], images: [u16; 6]) {
    let half = Vec3::from(size) / 2.;
    let uvs = std::array::from_fn(|face| {
        let (_, r, u) = FACES[face];
        let span = |axis: [f32; 3]| {
            let len = (Vec3::from(axis).abs() * Vec3::from(size)).element_sum();
            (len / TILE_SPAN).clamp(1. / 16., 1.)
        };
        [0., 0., span(r), span(u)]
    });
    let mut six = Vec::with_capacity(6);
    push_box(&mut six, (-half).to_array(), half.to_array(), images, uvs);
    out.extend(six.into_iter().map(|q| {
        Quad {
            pos: q
                .pos
                .map(|p| place.transform_point3(Vec3::from(p)).to_array()),
            normal: place
                .transform_vector3(Vec3::from(q.normal))
                .normalize_or_zero()
                .to_array(),
            ..q
        }
    }));
}

/// 从弓臂梢 `tip` 拉到搭箭点 `nock` 的一段弦。
fn string(out: &mut Vec<Quad>, tip: Vec3, nock: Vec3) {
    let along = nock - tip;
    let mid = Mat4::from_translation((tip + nock) / 2.);
    let length = along.length();
    // 弓弦在竖直面里，弩弦主要是横向的；两种盒子的长边不同，贴图顺着长边走。
    let (turn, size) = if along.x == 0. {
        let turn = Mat4::from_rotation_x(along.z.atan2(along.y));
        (turn, [STRING, length, STRING])
    } else {
        let turn = Mat4::from_rotation_y(along.x.atan2(along.z))
            * Mat4::from_rotation_x(-(along.y / length).asin());
        (turn, [STRING, STRING, length])
    };
    solid(out, mid * turn, size, [CORD; 6]);
}

fn parts(out: &mut Vec<Quad>, posed: &model::Posed<'_>, shift: Mat4) {
    for (place, size, images) in posed.boxes() {
        solid(out, shift * place, size, images);
    }
}

pub(super) fn assemble(kind: GearKind, draw: f32) -> Gear {
    let mut out = Vec::new();
    if kind == GearKind::Arrow {
        let held = Mat4::from_rotation_x(ARROW_TILT) * Mat4::from_translation(Vec3::Z * ARROW_BACK);
        parts(&mut out, &model::of(kind).pose(0.), held);
        return Gear {
            quads: out,
            nock: None,
            off_hand: None,
            muzzle: None,
        };
    }
    let draw = if kind.draws() { draw } else { 0. };
    let posed = model::of(kind).pose(draw);
    parts(&mut out, &posed, Mat4::IDENTITY);
    let mut nock = None;
    let mut muzzle = None;
    let full = posed.points("nock").next();
    if let Some(full) = full.filter(|_| kind.draws()) {
        // 弦静止时在两个梢的连线上，拉满时到 `nock` 定位点。
        let tips: Vec<Vec3> = posed.points("tip").collect();
        let rest = tips.iter().map(|t| t.z).sum::<f32>() / tips.len().max(1) as f32;
        let at = Vec3::new(full.x, full.y, rest + (full.z - rest) * draw);
        for &tip in &tips {
            // 下弦从搭箭点往下画，上弦从梢往搭箭点画，两段的贴图走向一致。
            if kind == GearKind::Bow && tip.y < at.y {
                string(&mut out, at, tip);
            } else {
                string(&mut out, tip, at);
            }
        }
        // 弓一拉就搭上箭；弩上好弦才摆弩矢。
        let loaded = match kind {
            GearKind::Crossbow => draw >= 1.,
            _ => draw > 0.,
        };
        if loaded {
            let lift = posed.points("bolt").next().map_or(Vec3::ZERO, |b| b - full);
            let tail = at + lift;
            let arrow = model::of(GearKind::Arrow).pose(0.);
            parts(&mut out, &arrow, Mat4::from_translation(tail));
            muzzle = Some((tail + Vec3::Z * SHAFT).to_array());
        }
        nock = Some(at.to_array());
    }
    let off_hand = posed.points("off_hand").next().map(|p| p.to_array());
    Gear {
        quads: out,
        nock,
        off_hand,
        muzzle,
    }
}
