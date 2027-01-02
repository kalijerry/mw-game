//! 天上飞的。
use super::kit::*;
use super::{Cell, Plan};

/// 椭球气囊，下面吊舱。只用蒸汽时代造得出的部件：没有机翼和陀螺仪，靠吊舱的重量保持平稳。
pub fn airship() -> Plan {
    let mut p = Plan::default();
    let inside = |[x, y, z]: Cell| {
        let q = [x as f32 / 5.6, (y - 11) as f32 / 4.6, z as f32 / 12.6];
        q.iter().map(|v| v * v).sum::<f32>() < 1.0
    };
    let skin = |c: Cell| {
        let beside = |i: usize, d: i32| {
            let mut n = c;
            n[i] += d;
            n
        };
        inside(c) && (0..3).any(|i| !inside(beside(i, 1)) || !inside(beside(i, -1)))
    };
    // 立柱只到气囊外皮。
    for z in [-6, 0, 6] {
        p.both([3, 3, z], [3, 8, z], PLANK);
    }
    for x in -6..=6 {
        for y in 5..=17 {
            for z in -13..=13 {
                let c = [x, y, z];
                if skin(c) {
                    p.put(c, CLOTH);
                } else if inside(c) {
                    p.0.remove(&c);
                }
            }
        }
    }
    p.fill([-3, 1, -7], [3, 1, 7], PLANK);
    p.both([3, 2, -6], [3, 2, 6], PLANK);
    p.fill([-2, 2, -7], [2, 2, -7], PLANK);
    p.fill([-2, 2, 7], [2, 2, 7], PLANK);
    p.put([0, 2, -5], CORE);
    p.put([0, 2, -3], ENGINE);
    p.put([0, 2, 1], BURNER);
    p.both([2, 2, 3], [2, 2, 3], ENGINE);
    p.both([2, 2, 8], [2, 2, 8], BLADE);
    for z in 11..=15 {
        for y in 11..=16 {
            if !inside([0, y, z]) && y - 11 <= z - 9 {
                p.put([0, y, z], FIN);
            }
        }
        for x in 1..=5 {
            if z < 15 && !inside([x, 11, z]) && x <= z - 9 {
                p.both([x, 11, z], [x, 11, z], FIN);
            }
        }
    }
    p
}

/// 双翼飞机，三点起落架。
pub fn plane() -> Plan {
    let mut p = Plan::default();
    // 实心铜块在材质密度表下过重；机身改用木板，主翼后移至质心后方保持正俯仰静稳定裕度。
    p.fill([-1, 1, -5], [1, 1, 2], PLANK);
    p.fill([-1, 2, -5], [1, 2, -3], PLANK);
    p.fill([-1, 2, -4], [1, 2, -3], ENGINE);
    p.put([0, 2, -6], BLADE);
    p.put([0, 1, -6], PLANK);
    p.both([1, 2, -2], [1, 2, 2], PLANK);
    p.put([0, 2, 2], PLANK);
    p.put([0, 3, -3], GLASS);
    p.fill([0, 2, 3], [0, 2, 9], PLANK);
    p.put([0, 2, 4], GYRO);
    p.fill([0, 1, 3], [0, 1, 4], PLANK);
    p.both([2, 1, -2], [9, 1, 0], WING);
    p.fill([-9, 5, -2], [9, 5, 0], WING);
    for x in [2, 6] {
        p.both([x, 2, -1], [x, 4, -1], PLANK);
    }
    p.both([1, 2, 8], [5, 2, 9], WING);
    p.fill([0, 3, 8], [0, 5, 9], FIN);
    p.both([2, 1, 0], [2, 1, 0], PLANK);
    p.both([2, 0, 0], [2, 0, 0], WHEEL);
    p.put([0, 0, -5], WHEEL);
    p.put([0, 2, 0], CORE);
    p
}

/// 热气球：下部吊篮装燃烧器与驾驶座，四根木柱承托球形气囊。
pub fn balloon() -> Plan {
    let mut p = Plan::default();
    let inside = |[x, y, z]: Cell| {
        let q = [x as f32 / 4.2, (y - 9) as f32 / 4.6, z as f32 / 4.2];
        q.iter().map(|v| v * v).sum::<f32>() < 1.0
    };
    let skin = |c: Cell| {
        let beside = |i: usize, d: i32| {
            let mut n = c;
            n[i] += d;
            n
        };
        inside(c) && (0..3).any(|i| !inside(beside(i, 1)) || !inside(beside(i, -1)))
    };
    // 吊篮底板与四面围栏。
    p.fill([-1, 0, -1], [1, 0, 1], PLANK);
    for x in [-1, 1] {
        p.put([x, 1, -1], PLANK);
        p.put([x, 1, 1], PLANK);
    }
    p.put([0, 1, -1], PLANK);
    p.put([0, 1, 1], PLANK);
    p.put([-1, 1, 0], PLANK);
    p.put([1, 1, 0], PLANK);
    p.put([0, 1, 0], CORE);
    p.put([0, 2, 0], BURNER);
    // 四根连接吊篮与气囊的立柱。
    for x in [-1, 1] {
        for z in [-1, 1] {
            p.fill([x, 2, z], [x, 5, z], PLANK);
        }
    }
    for x in -5..=5 {
        for y in 4..=14 {
            for z in -5..=5 {
                let c = [x, y, z];
                if skin(c) {
                    p.put(c, CLOTH);
                } else if inside(c) {
                    p.0.remove(&c);
                }
            }
        }
    }
    p
}
