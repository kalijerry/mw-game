//! 重核热线：照玩家的摆法搭束线和四种设备，喂靶打一炮，看四个窗口。

use super::{at_offsets, face, feed, power, put, window, At};
use crate::audit::Audit;
use mw_world::BlockPos;

/// 二十个加速腔凑足二百兆电子伏，每三个腔配一块四极磁铁。
const CAVITIES: i32 = 20;

pub(super) fn scene(a: &mut Audit, at: At) -> Result<(), String> {
    let target = at(40, 0, 0);
    line(a, target)?;
    beam(a, target)?;
    let source = target.offset([1, 1, 0]);
    // 电缆是七档，创造电源从四档拨三次。
    for _ in 0..3 {
        power(a, at(43, 0, 0), source)?;
    }
    face(a, at(40, 0, -2), target)?;
    window(a, "空的重核靶站", "41-hot-target-empty")?;
    feed(a, &[("heavy_target_thin", 4), ("light_ion_ampoule", 4)])?;
    a.wait_secs(4.);
    window(a, "打靶中的重核靶站", "42-hot-target-running")?;
    for (dx, what, shot) in [
        (-2, "快速分离室", "43-hot-splitter"),
        (-4, "稳定化装置", "44-hot-fixer"),
        (-6, "冷冻锁存柜", "45-hot-latch"),
    ] {
        face(a, at(40 + dx, 0, -2), target.offset([dx, 0, 0]))?;
        if dx == -4 {
            feed(a, &[("neutron_capsule", 2)])?;
        }
        window(a, what, shot)?;
    }
    face(a, at(43, 3, -6), target)?;
    a.shot("46-hot-around")?;
    face(a, at(46, 6, 8), target.offset([0, 0, 10]))?;
    a.shot("47-hot-beam")
}

/// 靶站往 -x 依次是分离室、稳定化装置和锁存柜，电缆压在上面一层。
fn line(a: &mut Audit, target: BlockPos) -> Result<(), String> {
    let devices = [
        ([0, 0, 0], "heavy_target_station"),
        ([-1, 0, 0], "transfer_tube"),
        ([-2, 0, 0], "nuclide_splitter"),
        ([-3, 0, 0], "transfer_tube"),
        ([-4, 0, 0], "nuclide_fixer"),
        ([-5, 0, 0], "transfer_tube"),
        ([-6, 0, 0], "nuclide_latch"),
        ([1, 0, 0], "target_cooler"),
        ([1, 0, -1], "target_cooler"),
        ([1, 0, 1], "target_cooler"),
        ([1, 1, 0], "creative_source"),
    ];
    at_offsets(a, target, &devices)?;
    for x in -6..=0 {
        put(a, target.offset([x, 1, 0]), "cable_t7")?;
    }
    Ok(())
}

/// 束线往 +z：腔、磁铁、尽头的质子源，泵组和配电柜隔着束线各站一边。
fn beam(a: &mut Audit, target: BlockPos) -> Result<(), String> {
    let mut z = 0;
    for n in 1..=CAVITIES {
        z += 1;
        put(a, target.offset([0, 0, z]), "beam_cavity")?;
        if n % 3 == 0 {
            z += 1;
            put(a, target.offset([0, 0, z]), "beam_quad")?;
        }
    }
    for side in (3..=z + 2).step_by(5) {
        put(a, target.offset([2, 0, side]), "plant_pump")?;
        put(a, target.offset([-2, 0, side]), "plant_power")?;
    }
    put(a, target.offset([0, 0, z + 1]), "beam_source_proton")
}
