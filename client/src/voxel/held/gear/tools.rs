//! 剑和长柄工具。先竖着拼（柄沿 +Y，刃口朝 +Z），再整体向前放倒。

use super::{solid, Gear, GearKind, HEAD, WOOD, WRAP};
use crate::voxel::held::Quad;
use glam::{Mat4, Vec3};

/// 向前放倒的角度：和斜着画的图标一个走向。
const LEAN: f32 = 0.75;

/// 一个盒子：中心 `(y, z)`、尺寸 `[x, y, z]`。
fn part(out: &mut Vec<Quad>, (y, z): (f32, f32), size: [f32; 3], image: u16) {
    solid(
        out,
        Mat4::from_translation(Vec3::new(0., y, z)),
        size,
        image,
    );
}

/// 同上，在 Y-Z 平面里再转一个角度：用来收刃尖和弯镐头。
fn turned(out: &mut Vec<Quad>, (y, z): (f32, f32), angle: f32, size: [f32; 3], image: u16) {
    let place = Mat4::from_translation(Vec3::new(0., y, z)) * Mat4::from_rotation_x(angle);
    solid(out, place, size, image);
}

/// 长柄：从握点下面一截到 `top`，握处缠皮。
fn haft(out: &mut Vec<Quad>, top: f32) {
    let low = -0.11;
    part(out, ((low + top) / 2., 0.), [0.042, top - low, 0.042], WOOD);
    part(out, (0., 0.), [0.05, 0.13, 0.05], WRAP);
    part(out, (low, 0.), [0.052, 0.024, 0.052], WRAP);
}

fn sword(out: &mut Vec<Quad>) {
    part(out, (0., 0.), [0.042, 0.13, 0.042], WRAP);
    part(out, (-0.08, 0.), [0.062, 0.042, 0.062], HEAD);
    // 护手两端略往上翘。
    part(out, (0.078, 0.), [0.06, 0.036, 0.13], HEAD);
    for side in [-1., 1.] {
        part(out, (0.095, side * 0.082), [0.05, 0.04, 0.036], HEAD);
    }
    // 剑身分两层：宽而薄的刃，中间一道厚脊。
    part(out, (0.31, 0.), [0.016, 0.43, 0.082], HEAD);
    part(out, (0.29, 0.), [0.03, 0.39, 0.022], HEAD);
    part(out, (0.545, 0.), [0.016, 0.045, 0.056], HEAD);
    part(out, (0.585, 0.), [0.016, 0.038, 0.028], HEAD);
}

fn pickaxe(out: &mut Vec<Quad>) {
    haft(out, 0.46);
    part(out, (0.45, 0.), [0.062, 0.07, 0.09], HEAD);
    for side in [-1., 1.] {
        turned(
            out,
            (0.442, side * 0.095),
            side * 0.22,
            [0.044, 0.052, 0.11],
            HEAD,
        );
        turned(
            out,
            (0.405, side * 0.18),
            side * 0.55,
            [0.03, 0.036, 0.09],
            HEAD,
        );
    }
}

fn axe(out: &mut Vec<Quad>) {
    haft(out, 0.47);
    part(out, (0.40, -0.035), [0.06, 0.085, 0.05], HEAD);
    part(out, (0.40, 0.04), [0.046, 0.10, 0.09], HEAD);
    part(out, (0.39, 0.11), [0.028, 0.155, 0.06], HEAD);
    part(out, (0.38, 0.152), [0.012, 0.19, 0.032], HEAD);
}

fn shovel(out: &mut Vec<Quad>) {
    haft(out, 0.36);
    part(out, (0.375, 0.), [0.054, 0.075, 0.05], HEAD);
    part(out, (0.47, 0.), [0.022, 0.13, 0.135], HEAD);
    part(out, (0.55, 0.), [0.022, 0.035, 0.095], HEAD);
}

fn hoe(out: &mut Vec<Quad>) {
    haft(out, 0.47);
    part(out, (0.455, 0.035), [0.05, 0.05, 0.13], HEAD);
    turned(out, (0.415, 0.11), 0.2, [0.10, 0.09, 0.022], HEAD);
}

fn hammer(out: &mut Vec<Quad>) {
    haft(out, 0.40);
    part(out, (0.43, 0.), [0.11, 0.12, 0.19], HEAD);
    for side in [-1., 1.] {
        part(out, (0.43, side * 0.108), [0.09, 0.10, 0.026], HEAD);
    }
}

fn spear(out: &mut Vec<Quad>) {
    haft(out, 0.62);
    part(out, (0.625, 0.), [0.056, 0.03, 0.056], WRAP);
    part(out, (0.70, 0.), [0.018, 0.12, 0.075], HEAD);
    part(out, (0.782, 0.), [0.018, 0.045, 0.045], HEAD);
    part(out, (0.822, 0.), [0.018, 0.036, 0.022], HEAD);
}

pub(super) fn tool(kind: GearKind) -> Gear {
    let mut out = Vec::new();
    match kind {
        GearKind::Sword => sword(&mut out),
        GearKind::Pickaxe => pickaxe(&mut out),
        GearKind::Axe => axe(&mut out),
        GearKind::Shovel => shovel(&mut out),
        GearKind::Hoe => hoe(&mut out),
        GearKind::Hammer => hammer(&mut out),
        GearKind::Spear => spear(&mut out),
        GearKind::Bow | GearKind::Crossbow | GearKind::Arrow => {}
    }
    let lean = Mat4::from_rotation_x(LEAN);
    for q in &mut out {
        q.pos = q
            .pos
            .map(|p| lean.transform_point3(Vec3::from(p)).to_array());
        q.normal = lean.transform_vector3(Vec3::from(q.normal)).to_array();
    }
    // 只有矛要两只手：另一只手扶在柄的前段。
    let off_hand = (kind == GearKind::Spear)
        .then(|| lean.transform_point3(Vec3::new(0., 0.26, 0.)).to_array());
    Gear {
        quads: out,
        nock: None,
        off_hand,
        muzzle: None,
    }
}
