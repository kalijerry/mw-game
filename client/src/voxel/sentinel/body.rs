//! 甲胄、头盔和长戟的盒子。

use super::motion::Motion;
use crate::voxel::boxes::{joint, Rig, Tile};

// 贴图位沿用 Rig 的名字：Plate=玄武岩，Body=布，Gold=铜，Deep=暗铁，Blade=熔晶，Core=熔光。
use Tile::{Blade, Body, Core, Deep, Gold, Plate};

pub(super) fn build(r: &mut Rig, m: &Motion) {
    let Motion {
        stride, lean, arm, ..
    } = *m;
    // 扑倒：整只绕脚尖往前倒。
    let tipped = joint(r.root(), [0., 0., -8.], [-m.fall, 0., 0.]);
    let root = joint(tipped, [0., 0., 8.], [0.; 3]);
    // 腿
    for side in [-1., 1.] {
        let hip = joint(
            root,
            [side * 7., 36. - m.sink, 0.],
            [side * stride, 0., side * 0.05],
        );
        r.cube(hip, [0., -9., 0.], [9., 18., 10.], Body);
        r.cube(hip, [0., -9., -5.5], [8., 12., 2.], Plate);
        let bend = stride.abs() * 0.5 + m.sink * 0.1;
        let knee = joint(hip, [0., -18., 0.], [bend, 0., 0.]);
        r.cube(knee, [0., -8., 0.], [10., 16., 11.], Plate);
        r.cube(knee, [0., -1., -6.], [8., 6., 3.], Gold);
        r.cube(knee, [0., -9., -6.], [1.6, 9., 1.], Core);
        r.cube(knee, [0., -16., -2.], [12., 5., 16.], Deep);
    }
    // 腰和前后下摆
    let pelvis = joint(root, [0., 36. - m.sink, 0.], [lean, 0., 0.]);
    r.cube(pelvis, [0., 2., 0.], [20., 7., 12.], Deep);
    r.cube(pelvis, [0., 3., -6.5], [8., 6., 2.], Gold);
    let tab = joint(pelvis, [0., 0., -7.], [-stride * 0.5, 0., 0.]);
    r.cube(tab, [0., -9., 0.], [9., 18., 1.6], Body);
    r.cube(tab, [0., -18., 0.], [10., 2., 2.4], Gold);
    let cape = joint(pelvis, [0., 24., 9.], [0.16 + stride * 0.4, 0., 0.]);
    r.cube(cape, [0., -17., 0.], [20., 34., 1.6], Body);
    r.cube(cape, [0., -34., 0.], [21., 2., 2.4], Gold);
    // 胸
    r.cube(pelvis, [0., 9., 0.], [15., 8., 10.], Deep);
    r.cube(pelvis, [0., 9., -5.6], [13., 1.6, 1.], Core);
    r.cube(pelvis, [0., 20., 0.], [26., 15., 15.], Plate);
    r.cube(pelvis, [0., 28., 0.], [28., 2., 16.], Gold);
    r.cube(pelvis, [0., 20., -8.], [9., 9., 2.], Gold);
    r.cube(pelvis, [0., 20., -9.2], [5., 5., 1.4], Core);
    for side in [-1., 1.] {
        let seam = joint(pelvis, [side * 8., 21., -7.8], [0., 0., side * 0.6]);
        r.cube(seam, [0., 0., 0.], [1.4, 9., 1.], Core);
    }
    // 头盔：一道横缝和三片冠
    let neck = joint(pelvis, [0., 29., -1.], [-lean * 0.7, 0., 0.]);
    r.cube(neck, [0., 7., 0.], [13., 13., 13.], Plate);
    r.cube(neck, [0., 7.5, -6.8], [11., 2.4, 1.], Core);
    r.cube(neck, [0., 10.4, -7.], [14., 2.6, 2.], Gold);
    r.cube(neck, [0., 2.5, -6.6], [9., 4., 2.], Deep);
    for (x, h, roll) in [(0., 12., 0.), (-5., 8., 0.35), (5., 8., -0.35)] {
        let crest = joint(neck, [x, 13., 1.], [0.25, 0., roll]);
        r.cube(crest, [0., h / 2., 0.], [3., h, 4.], Blade);
    }
    // 肩甲和悬浮的碎岩
    for side in [-1., 1.] {
        let pad = joint(pelvis, [side * 17., 26., 0.], [0., 0., -side * 0.22]);
        r.cube(pad, [0., 1., 0.], [13., 10., 17.], Plate);
        r.cube(pad, [0., 6.5, 0.], [14., 2., 18.], Gold);
        r.cube(pad, [0., -4.5, 0.], [11., 1.4, 15.], Core);
        let height = 45. + side * m.bob * 1.5 - m.drop;
        let shard = joint(
            pelvis,
            [side * 27., height, 3.],
            [0.3, side * 0.5, -side * 0.4],
        );
        r.cube(shard, [0., 0., 0.], [6., 9., 6.], Deep);
        r.cube(shard, [0., 0., -3.2], [2., 5., 1.], Core);
    }
    // 手臂；右手持戟
    for side in [-1., 1.] {
        let swing = if side > 0. { arm } else { m.off_arm };
        let shoulder = joint(pelvis, [side * 17., 22., 0.], [-swing, 0., side * 0.12]);
        r.cube(shoulder, [0., -7., 0.], [8., 14., 9.], Body);
        let elbow = joint(
            shoulder,
            [0., -13., 0.],
            [if side > 0. { 0.55 } else { 0.25 }, 0., 0.],
        );
        r.cube(elbow, [0., -7., 0.], [10., 15., 11.], Plate);
        r.cube(elbow, [0., -1., 0.], [11., 3., 12.], Gold);
        r.cube(elbow, [0., -16., 0.], [8., 6., 9.], Deep);
        if side > 0. {
            let tilt = swing - 0.55 + m.halberd;
            let grip = joint(elbow, [1., -16., -1.], [tilt, 0., 0.]);
            r.cube(grip, [0., 6., 0.], [3., 40., 3.], Deep);
            r.cube(grip, [0., 34., 0.], [3., 24., 3.], Deep);
            r.cube(grip, [0., -15., 0.], [4.4, 4., 4.4], Gold);
            r.cube(grip, [0., 46., 0.], [6., 5., 6.], Gold);
            r.cube(grip, [0., 58., -3.], [2.4, 20., 9.], Blade);
            r.cube(grip, [0., 70., -1.5], [2., 6., 5.], Blade);
            r.cube(grip, [0., 58., -3.], [3., 14., 1.6], Core);
            r.cube(grip, [0., 52., 4.], [2.4, 5., 7.], Blade);
        }
    }
}
