//! 水上走的。
use super::kit::*;
use super::Plan;

/// 敞口船壳，船尾水下的螺旋桨和舵。
pub fn boat() -> Plan {
    let mut p = Plan::default();
    for z in -8i32..=7 {
        let wide = (z + 8).min(3);
        for x in -wide..=wide {
            let x: i32 = x;
            let edge = x.abs() == wide || z == 7;
            p.fill([x, 0, z], [x, if edge { 2 } else { 0 }, z], PLANK);
        }
    }
    for z in [0, 4] {
        p.both([2, 1, z], [2, 4, z], PLANK);
    }
    // 实心铜顶棚在材质密度表下过重且抬高重心，改用木板顶棚并只保留龙骨铁压载。
    p.fill([-2, 5, 0], [2, 5, 4], PLANK);
    p.fill([-1, 1, 5], [1, 1, 6], ENGINE);
    p.fill([0, 0, -2], [0, 0, 3], IRON);
    p.put([0, 0, 8], BLADE);
    p.put([0, 1, 8], PLANK);
    p.fill([0, 0, 9], [0, 1, 9], FIN);
    p.put([0, 1, 2], CORE);
    p
}

/// 潜艇：水密耐压壳、玻璃舷窗、活动舱口、压载舱与抽排泵。
pub fn submarine() -> Plan {
    let mut p = Plan::default();
    // 底层铁龙骨与压载舱。
    p.fill([-2, 0, -5], [2, 0, 5], IRON);
    p.both([1, 0, -2], [1, 0, 2], BALLAST);
    // 耐压侧壁与中层甲板（中空保持水密舱容积）。
    p.fill([-2, 1, -5], [2, 2, -5], IRON);
    p.fill([-2, 1, 5], [2, 2, 5], IRON);
    p.both([2, 1, -4], [2, 2, 4], IRON);
    // 前舷玻璃观察窗。
    p.fill([-1, 2, -5], [1, 2, -5], GLASS);
    // 顶盖与默认闭合水密舱口。
    p.fill([-2, 3, -5], [2, 3, 5], IRON);
    p.put([0, 3, 0], HATCH);
    // 舱内驾驶座、引擎与压载泵。
    p.put([0, 1, -2], CORE);
    p.put([0, 1, 2], ENGINE);
    p.put([0, 1, 3], PUMP);
    // 尾部推进与尾舵。
    p.put([0, 1, 6], BLADE);
    p.fill([0, 2, 6], [0, 3, 6], FIN);
    p
}
