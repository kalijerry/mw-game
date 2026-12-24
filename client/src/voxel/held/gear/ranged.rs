//! 弓、弩和箭。弓臂是几段短条，拉得越满每段弯得越多。

use super::{bar, solid, Gear, CORD, FEATHER, HEAD, WOOD, WRAP};
use crate::voxel::held::Quad;
use glam::{Mat4, Vec3};

/// 箭从尾到尖的长度。
const ARROW: f32 = 0.62;
/// 弓臂每段长度和段数。
const SEGMENT: f32 = 0.125;
const SEGMENTS: usize = 3;
/// 握把的半高。
const GRIP: f32 = 0.06;
/// 箭搭在握把手的上沿，不穿过手心。
const SHELF: f32 = 0.045;

/// 尾在 `tail`、朝 +Z 的一支箭。
fn arrow(out: &mut Vec<Quad>, tail: Vec3) {
    let at = |d: f32| Mat4::from_translation(tail + Vec3::Z * d);
    solid(out, at(ARROW / 2.), [0.018, 0.018, ARROW], WOOD);
    // 箭头：一宽一窄两截，收出尖。
    solid(out, at(ARROW + 0.014), [0.022, 0.066, 0.04], HEAD);
    solid(out, at(ARROW + 0.048), [0.018, 0.032, 0.032], HEAD);
    // 两片交叉的尾羽。
    solid(out, at(0.085), [0.006, 0.075, 0.11], FEATHER);
    solid(out, at(0.085), [0.075, 0.006, 0.11], FEATHER);
}

/// 一条弓臂：`side` 为 1 是上臂，-1 是下臂。返回弦挂的那一点。
fn limb(out: &mut Vec<Quad>, side: f32, draw: f32) -> Vec3 {
    // 每段相对竖直方向向拿弓人（-Z）偏的角度；梢段反翘回去。
    let angles = [0.14 + 0.16 * draw, 0.36 + 0.28 * draw, 0.30 + 0.45 * draw];
    let mut at = Vec3::new(0., side * GRIP, 0.);
    for (i, angle) in angles.into_iter().enumerate().take(SEGMENTS) {
        let next = at + Vec3::new(0., side * angle.cos(), -angle.sin()) * SEGMENT;
        // 越靠梢越细。
        let thick = 0.048 - 0.009 * i as f32;
        bar(out, at, next, thick * 0.85, thick, WOOD);
        at = next;
    }
    solid(out, Mat4::from_translation(at), [0.04, 0.035, 0.035], WRAP);
    at
}

pub(super) fn bow(draw: f32) -> Gear {
    let mut out = Vec::new();
    // 握把缠皮，上下各一道弦色的箍。
    solid(&mut out, Mat4::IDENTITY, [0.052, 2. * GRIP, 0.062], WRAP);
    for side in [-1., 1.] {
        let at = Mat4::from_translation(Vec3::Y * side * GRIP);
        solid(&mut out, at, [0.058, 0.014, 0.068], CORD);
    }
    let top = limb(&mut out, 1., draw);
    let bottom = limb(&mut out, -1., draw);
    let rest = (top.z + bottom.z) / 2.;
    let nock = Vec3::new(0., SHELF, rest + (-0.44 - rest) * draw);
    bar(&mut out, top, nock, 0.008, 0.008, CORD);
    bar(&mut out, nock, bottom, 0.008, 0.008, CORD);
    let loaded = draw > 0.;
    if loaded {
        arrow(&mut out, nock);
    }
    Gear {
        quads: out,
        nock: Some(nock.to_array()),
        off_hand: None,
        muzzle: loaded.then(|| (nock + Vec3::Z * ARROW).to_array()),
    }
}

/// 弩：托沿 +Z，横臂在前端水平张开，弦往后挂到机括上。
pub(super) fn crossbow(draw: f32) -> Gear {
    let mut out = Vec::new();
    let place = |x: f32, y: f32, z: f32| Mat4::from_translation(Vec3::new(x, y, z));
    // 弩托、握把、机括和脚镫。
    solid(&mut out, place(0., 0.075, 0.09), [0.062, 0.058, 0.52], WOOD);
    solid(&mut out, place(0., 0.04, -0.17), [0.066, 0.085, 0.12], WOOD);
    let lean = Mat4::from_rotation_x(0.35);
    solid(
        &mut out,
        place(0., 0.005, 0.) * lean,
        [0.044, 0.11, 0.05],
        WRAP,
    );
    solid(
        &mut out,
        place(0., 0.112, -0.015),
        [0.03, 0.022, 0.04],
        HEAD,
    );
    solid(&mut out, place(0., 0.075, 0.375), [0.09, 0.07, 0.05], HEAD);
    let tips = [-1.0_f32, 1.].map(|side| {
        let mut at = Vec3::new(side * 0.04, 0.075, 0.355);
        for i in 0..3 {
            let angle = [0.10, 0.30, 0.52][i] + 0.2 * draw * (i + 1) as f32 / 3.;
            let step = Vec3::new(side * angle.cos(), 0., -angle.sin()) * 0.095;
            let turn = Mat4::from_rotation_y(side * angle);
            let thick = 0.04 - 0.007 * i as f32;
            solid(
                &mut out,
                Mat4::from_translation(at + step / 2.) * turn,
                [0.095, thick, thick * 0.8],
                if i == 0 { HEAD } else { WOOD },
            );
            at += step;
        }
        at
    });
    let rest = tips[0].z;
    let nock = Vec3::new(0., 0.11, rest + (-0.015 - rest) * draw);
    for tip in tips {
        let from = Vec3::new(tip.x, 0.075, tip.z);
        let along = nock - from;
        let turn = Mat4::from_rotation_y(along.x.atan2(along.z))
            * Mat4::from_rotation_x(-(along.y / along.length()).asin());
        let at = Mat4::from_translation((from + nock) / 2.) * turn;
        solid(&mut out, at, [0.008, 0.008, along.length()], CORD);
    }
    // 上好弦才摆弩矢。
    let loaded = draw >= 1.;
    let tail = nock + Vec3::Y * 0.006;
    if loaded {
        arrow(&mut out, tail);
    }
    Gear {
        quads: out,
        nock: Some(nock.to_array()),
        off_hand: Some([0., 0.045, 0.22]),
        muzzle: loaded.then(|| (tail + Vec3::Z * ARROW).to_array()),
    }
}

/// 手里单拿的箭：握在中段，斜着朝前上方。
pub(super) fn loose_arrow() -> Gear {
    let mut out = Vec::new();
    arrow(&mut out, Vec3::Z * -0.2);
    let turn = Mat4::from_rotation_x(-0.75);
    for q in &mut out {
        q.pos = q
            .pos
            .map(|p| turn.transform_point3(Vec3::from(p)).to_array());
        q.normal = turn.transform_vector3(Vec3::from(q.normal)).to_array();
    }
    Gear {
        quads: out,
        nock: None,
        off_hand: None,
        muzzle: None,
    }
}
