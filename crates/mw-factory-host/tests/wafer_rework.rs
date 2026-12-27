//! 量测返工：八片量出七好一偏，偏的四片去胶回到镀膜片。

mod clean_hall;
mod hall_kit;

use clean_hall::{build, load, out, TERMINAL};
use hall_kit::Hall;

#[test]
fn gauging_splits_and_stripping_returns_the_wafer() {
    let mut hall = Hall::open(None);
    let devices = ["wafer_gauge_t5+plant_control+plant_power"];
    let out = out(build(&mut hall, "plant_terminal_wafer", &[], &devices));
    hall.run(120_000);
    load(&mut hall, &[("wafer_g2", 8)], &[]);
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let made = ["wafer_g2_checked", "wafer_rework"].map(|k| hall.output(out, k));
    assert_eq!(made, [7, 1], "{view:?}");
}
