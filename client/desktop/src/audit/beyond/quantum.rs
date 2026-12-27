//! 量子机：照玩家的摆法搭一座四级塔，接电接冷水，装满以后看它校准和解题。

use super::{at_offsets, face, feed, power, window, At};
use crate::audit::Audit;

pub(super) fn scene(a: &mut Audit, at: At) -> Result<(), String> {
    // 控制柜站在八格高，旁边搭一座台子好够得着。
    let cabinet = at(60, 7, 0);
    at_offsets(
        a,
        cabinet,
        &[
            ([0, 0, 0], "quantum_cabinet"),
            ([0, -1, 0], "dilution_stage"),
            ([0, -2, 0], "dilution_stage"),
            ([0, -3, 0], "dilution_stage"),
            ([0, -4, 0], "dilution_stage"),
            ([0, -5, 0], "chip_mount"),
            ([0, -6, 0], "chip_mount"),
            ([1, -5, 0], "mu_panel"),
            ([1, -6, 0], "mu_panel"),
            ([0, 1, 0], "cable_t7"),
            ([0, 2, 0], "creative_source"),
            ([-1, 0, 0], "cold_pipe_lagged"),
            ([-2, 0, 0], "chiller_water_t4"),
            ([-4, 0, 0], "air_cooler_bank_t4"),
            ([-4, 1, 0], "cooling_water_pipe"),
            ([-3, 1, 0], "cooling_water_pipe"),
            ([-2, 1, 0], "cooling_water_pipe"),
            ([-2, -1, 0], "cable_t4"),
            ([-3, -1, 0], "cable_t4"),
            ([-4, -1, 0], "cable_t4"),
            ([-3, -2, 0], "creative_source"),
            ([0, -1, -2], "stone"),
            ([0, -1, -3], "stone"),
            ([1, -1, -2], "stone"),
        ],
    )?;
    let stand = at(60, 7, -2);
    // 电缆是七档，创造电源从四档拨三次。
    for _ in 0..3 {
        power(a, stand, cabinet.offset([0, 2, 0]))?;
    }
    face(a, stand, cabinet)?;
    window(a, "空的量子控制柜", "51-quantum-empty")?;
    feed(
        a,
        &[
            ("qubit_pair", 4),
            ("control_harness_mux", 4),
            ("helium3_charge", 4),
            ("problem_tape", 2),
        ],
    )?;
    a.wait_secs(36.);
    window(a, "解题中的量子控制柜", "52-quantum-running")?;
    face(a, at(63, 1, -6), cabinet.offset([0, -4, 0]))?;
    a.shot("53-quantum-tower")
}
