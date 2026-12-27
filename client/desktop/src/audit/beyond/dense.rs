//! 致密核：分级压机带两座去应力炉，约束烧结炉接冷却水和屏蔽板，喂料看两个窗口。

use super::{at_offsets, face, feed, power, window, At};
use crate::audit::Audit;

pub(super) fn scene(a: &mut Audit, at: At) -> Result<(), String> {
    let furnace = at(80, 0, 0);
    let press = furnace.offset([3, 0, 0]);
    let sources = [furnace.offset([0, 0, 2]), furnace.offset([2, 0, 1])];
    at_offsets(
        a,
        furnace,
        &[
            ([0, 0, 0], "constraint_furnace"),
            ([1, 0, 0], "mu_panel"),
            ([-3, 0, 0], "air_cooler_bank_t4"),
            ([-3, 1, 0], "cooling_water_main"),
            ([-2, 1, 0], "cooling_water_main"),
            ([-1, 1, 0], "cooling_water_main"),
            ([0, 1, 0], "cooling_water_main"),
            ([-3, 0, 1], "cable_t4"),
            ([-3, 0, 2], "creative_source"),
            ([3, 0, 0], "dense_press"),
            ([4, 0, 0], "relief_oven"),
            ([3, 1, 0], "relief_oven"),
            ([0, 0, 1], "cable_t5"),
            ([0, 0, 2], "creative_source"),
            ([2, 0, 1], "creative_source"),
            ([3, 0, 1], "cable_t5"),
        ],
    )?;
    // 两台设备各接一座电源；都要五档，创造电源从四档拨一次。
    power(a, at(80, 0, 5), sources[0])?;
    power(a, at(82, 0, 4), sources[1])?;
    face(a, at(83, 0, -2), press)?;
    window(a, "空的分级压机", "61-dense-press-empty")?;
    let powder = [("clean_iron", 64); 16];
    feed(a, &[("powder_sleeve", 1)])?;
    feed(a, &powder)?;
    face(a, at(80, 0, -2), furnace)?;
    feed(a, &[("dense_blank_copper", 1)])?;
    a.wait_secs(3.);
    window(a, "烧结中的约束烧结炉", "62-dense-furnace-running")?;
    face(a, at(83, 0, -2), press)?;
    window(a, "加压中的分级压机", "63-dense-press-running")?;
    face(a, at(84, 3, -5), furnace.offset([1, 0, 0]))?;
    a.shot("64-dense-around")
}
