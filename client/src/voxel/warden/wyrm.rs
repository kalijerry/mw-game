//! 方案甲“界翼”：象牙石甲、靛蓝身子、金棱，长颈长尾，一对晶刃翼。

use super::motion::Motion;
use super::rig::{joint, Rig, Tile};
use glam::Affine3A;
use std::f32::consts::{FRAC_PI_4, TAU};
use Tile::{Blade, Body, Core, Deep, Gold, Plate};

pub(super) fn build(rig: &mut Rig<'_>, m: &Motion) {
    let fall = m.collapse;
    let body = joint(
        rig.root(),
        [0., 46. + m.bob - 18. * fall, -8. * m.lunge],
        [m.pitch - 0.05 * fall, 0., 0.22 * fall],
    );
    torso(rig, body, m);
    neck(rig, body, m);
    tail(rig, body, m);
    for side in [-1., 1.] {
        wing(rig, body, m, side);
        leg(rig, body, m, side, -20., 1.);
        leg(rig, body, m, side, 20., 1.15);
    }
    if m.shield {
        shield(rig, m);
    }
}

fn torso(rig: &mut Rig<'_>, body: Affine3A, m: &Motion) {
    rig.cube(body, [0., 0., -16.], [34., 32., 24.], Body);
    rig.cube(body, [0., -2., 8.], [28., 26., 26.], Body);
    rig.cube(body, [0., -2., 27.], [24., 22., 16.], Body);
    // 背甲一片压一片，往后渐小。
    for (z, w, y) in [
        (-19., 30., 17.),
        (-3., 26., 14.),
        (13., 22., 13.),
        (28., 17., 10.),
    ] {
        let tip = joint(body, [0., y, z], [-0.16, 0., 0.]);
        rig.cube(tip, [0., 0., 0.], [w, 6., 17.], Plate);
        rig.cube(tip, [0., 5., 3.], [4., 8., 8.], Gold);
    }
    // 肩甲与腹甲。
    for x in [-19., 19.] {
        rig.cube(body, [x, 7., -17.], [7., 17., 22.], Plate);
        rig.cube(body, [x * 1.14, 7., -17.], [2., 5., 14.], Gold);
    }
    for z in [-9., 5., 19.] {
        rig.cube(body, [0., -15., z], [20., 5., 11.], Plate);
    }
    // 胸口界核：护盾在时合着两扇甲，破了敞开。
    rig.cube(body, [0., -3., -29.], [20., 20., 3.], Gold);
    let gem = joint(body, [0., -3., -31.], [0., 0., FRAC_PI_4]);
    rig.cube(
        gem,
        [0., 0., 0.],
        [11., 11., 5.],
        if m.collapse > 0.7 { Deep } else { Core },
    );
    for side in [-1f32, 1.] {
        let open = if m.shield { 0. } else { 1.9 };
        let door = joint(body, [side * 12., -3., -31.], [0., -side * open, 0.]);
        rig.cube(door, [-side * 8., 0., -2.], [7., 19., 3.], Plate);
    }
}

fn neck(rig: &mut Rig<'_>, body: Affine3A, m: &Motion) {
    let droop = 0.55 * m.collapse;
    let sway = (m.clock * 0.35 * TAU).sin() * 0.06;
    let mut at = joint(
        body,
        [0., 8., -27.],
        [0.75 - 0.35 * m.lunge - droop, sway, 0.],
    );
    for (i, w) in [17., 14.5, 12.5].into_iter().enumerate() {
        rig.cube(at, [0., 0., -8.], [w, w, 19.], Body);
        rig.cube(at, [0., w / 2. + 1., -8.], [w * 0.55, 4., 13.], Plate);
        rig.cube(at, [0., -w / 2., -8.], [w * 0.5, 2., 15.], Gold);
        let bend = [-0.05, -0.35, -0.55][i] + 0.22 * m.lunge - droop * 0.45;
        at = joint(at, [0., 0., -16.], [bend, sway, 0.]);
    }
    head(
        rig,
        joint(at, [0., 0., 0.], [-0.05 - 0.1 * m.open, sway, 0.]),
        m,
    );
}

fn head(rig: &mut Rig<'_>, at: Affine3A, m: &Motion) {
    rig.cube(at, [0., 2., -8.], [19., 13., 17.], Plate);
    rig.cube(at, [0., 1., -22.], [12., 8., 13.], Plate);
    rig.cube(at, [0., 0., -30.], [8., 6., 5.], Deep);
    rig.cube(at, [0., 7.5, -17.], [4., 3., 16.], Gold);
    let jaw = joint(at, [0., -5., -5.], [-0.1 - 0.55 * m.open, 0., 0.]);
    rig.cube(jaw, [0., -2., -13.], [12., 4., 24.], Deep);
    if m.open > 0.3 {
        rig.cube(at, [0., -4.5, -18.], [7., 3., 14.], Core);
    }
    let lit = if m.collapse > 0.7 { Deep } else { Core };
    let crest = joint(at, [0., 9.5, -9.], [0., FRAC_PI_4, 0.]);
    rig.cube(crest, [0., 1., 0.], [6., 6., 6.], lit);
    for side in [-1., 1.] {
        // 青色细长眼。
        rig.cube(at, [side * 9.6, 3., -11.], [1., 3., 7.], lit);
        let horn = joint(at, [side * 7., 7., -2.], [0.35, side * 0.28, 0.]);
        rig.cube(horn, [0., 0., 10.], [7., 7., 22.], Gold);
        let tip = joint(horn, [0., 0., 20.], [0.3, side * 0.12, 0.]);
        rig.cube(tip, [0., 0., 11.], [4.5, 4.5, 23.], Plate);
        rig.cube(at, [side * 10.5, -2., -1.], [4., 9., 7.], Gold);
    }
}

fn tail(rig: &mut Rig<'_>, body: Affine3A, m: &Motion) {
    let mut at = joint(body, [0., 0., 34.], [0.06 - 0.3 * m.tuck * 0.5, 0., 0.]);
    for i in 0..6 {
        let k = i as f32;
        let w = 16. - k * 2.;
        let wave = (m.clock * 0.6 * TAU - k * 0.8).sin();
        rig.cube(at, [0., 0., 8.], [w, w * 0.85, 18.], Body);
        rig.cube(at, [0., w * 0.45, 8.], [w * 0.4, 4., 11.], Plate);
        // 先垂下去，再往上勾。
        let curl = if i < 2 { 0.17 } else { -0.13 };
        let curl = curl * (1. - m.collapse)
            - if i < 2 {
                0.12 * m.collapse
            } else {
                -0.05 * m.collapse
            };
        at = joint(at, [0., 0., 16.], [curl + wave * 0.05, wave * 0.13, 0.]);
    }
    let lit = if m.collapse > 0.7 { Deep } else { Core };
    let fin = joint(at, [0., 0., 8.], [0., FRAC_PI_4, 0.]);
    rig.cube(fin, [0., 0., 0.], [13., 4., 13.], Gold);
    rig.cube(
        joint(at, [0., 0., 19.], [0., FRAC_PI_4, 0.]),
        [0., 0., 0.],
        [9., 3., 9.],
        lit,
    );
}

fn wing(rig: &mut Rig<'_>, body: Affine3A, m: &Motion, side: f32) {
    let f = m.fold;
    let lift = m.flap * (1. - 0.3 * f) + 0.3 + 0.55 * f - 0.25 * m.collapse;
    let shoulder = joint(
        body,
        [side * 17., 14., -16.],
        [0., side * -(0.1 + 0.95 * f), side * lift],
    );
    let x = |v: f32| side * v;
    rig.cube(shoulder, [x(20.), 0., 0.], [40., 9., 10.], Plate);
    rig.cube(shoulder, [x(20.), 5., -1.], [36., 3., 4.], Gold);
    let elbow = joint(
        shoulder,
        [x(40.), 0., 0.],
        [
            0.,
            side * -(0.1 + 0.85 * f),
            side * (m.flap * 0.55 - 0.12 - 0.5 * f),
        ],
    );
    rig.cube(elbow, [0., 0., 0.], [13., 13., 13.], Gold);
    rig.cube(elbow, [x(22.), 0., 0.], [40., 7., 8.], Plate);
    // 晶刃从翼骨往后下方垂，正面看也是一整片翼面。内翼靠身子短，往肘部长。
    let droop = 0.85 - 0.5 * f;
    for (i, len) in [30., 40., 50.].into_iter().enumerate() {
        let k = i as f32;
        let blade = joint(
            shoulder,
            [x(8. + k * 13.), -2. - k * 0.4, 3.],
            [droop, side * 0.1, 0.],
        );
        feather(rig, blade, len, 15.);
    }
    // 外翼五把长刃呈扇形散开。
    for i in 0..5 {
        let k = i as f32;
        let fan = 0.1 + k * 0.27;
        let root = joint(
            elbow,
            [x(3. + k * 8.5), -2. - k * 0.45, 2.],
            [droop * (1. - k * 0.13), side * fan * (1. - 0.5 * f), 0.],
        );
        feather(rig, root, 54. + k * 7., 15. - k);
    }
}

/// 一把朝后伸的晶刃：金根、晶身、亮尖。
fn feather(rig: &mut Rig<'_>, at: Affine3A, len: f32, width: f32) {
    rig.cube(at, [0., 0., 4.], [width * 0.7, 4., 9.], Gold);
    let body = len.min(40.);
    rig.cube(at, [0., 0., 8. + body / 2.], [width, 2.4, body], Blade);
    let mut end = 8. + body;
    if len > 40. {
        rig.cube(
            at,
            [0., 0., end + (len - 40.) / 2.],
            [width * 0.7, 2.2, len - 40.],
            Blade,
        );
        end += len - 40.;
    }
    rig.cube(at, [0., 0., end + 3.], [width * 0.4, 2., 7.], Core);
}

fn leg(rig: &mut Rig<'_>, body: Affine3A, m: &Motion, side: f32, z: f32, bulk: f32) {
    let tuck = m.tuck.max(m.collapse * 0.8);
    let back = if z > 0. { 1. } else { -1. };
    let hip = joint(
        body,
        [side * 16., -7., z],
        [
            0.35 * back * (1. - tuck) + 1.0 * tuck * -1.,
            0.,
            side * (0.14 + 0.5 * m.collapse),
        ],
    );
    rig.cube(hip, [0., -9., 0.], [11. * bulk, 22., 13. * bulk], Body);
    rig.cube(hip, [side * 4.5, -6., 0.], [4., 14., 11.], Plate);
    let knee = joint(
        hip,
        [0., -19., 0.],
        [-0.7 * back * (1. - tuck) + 1.5 * tuck, 0., 0.],
    );
    rig.cube(knee, [0., -8., 0.], [8. * bulk, 19., 9. * bulk], Plate);
    let foot = joint(knee, [0., -17., 0.], [0.35 * back * (1. - tuck), 0., 0.]);
    rig.cube(foot, [0., -2., -3.], [12. * bulk, 6., 15.], Deep);
    for x in [-4., 0., 4.] {
        rig.cube(foot, [x * bulk, -3.5, -13.], [3., 3., 7.], Gold);
    }
}

/// 护盾：四面菱形晶盾绕身子转，下面一圈细环。
fn shield(rig: &mut Rig<'_>, m: &Motion) {
    let hub = joint(
        rig.root(),
        [0., 48. + m.bob, 0.],
        [0., m.clock * 0.9 + FRAC_PI_4, 0.],
    );
    for i in 0..4 {
        let spin = joint(hub, [0., 0., 0.], [0., i as f32 * TAU / 4., 0.]);
        let pane = joint(
            spin,
            [0., (m.clock * 2. + i as f32 * 1.7).sin() * 4., -74.],
            [0., 0., FRAC_PI_4],
        );
        for k in [-1f32, 1.] {
            rig.cube(pane, [k * 11., 0., 0.], [3., 25., 2.5], Core);
            rig.cube(pane, [0., k * 11., 0.], [19., 3., 2.5], Core);
        }
        rig.cube(pane, [0., 0., 0.], [8., 8., 3.], Gold);
    }
    for i in 0..24 {
        let seg = joint(hub, [0., 0., 0.], [0., i as f32 * TAU / 24., 0.]);
        rig.cube(seg, [0., -30., -68.], [10., 1.6, 1.6], Core);
    }
}
