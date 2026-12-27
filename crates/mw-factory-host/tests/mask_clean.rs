//! 脏掩模版洗回来再用：八张进，七张出。

mod clean_hall;
mod hall_kit;

use clean_hall::{build, load, out, TERMINAL};
use hall_kit::Hall;

#[test]
fn dirty_masks_come_back_minus_one() {
    let mut hall = Hall::open(None);
    let devices = ["mask_cleaner_t5+plant_control+plant_power"];
    let fluids = ["distilled_water"];
    let out = out(build(&mut hall, "plant_terminal_wafer", &fluids, &devices));
    hall.run(120_000);
    load(
        &mut hall,
        &[("photomask_dirty", 8)],
        &[("distilled_water", 200)],
    );
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let made = ["photomask", "photomask_dirty"].map(|k| hall.output(out, k));
    assert_eq!(made, [7, 0], "{view:?}");
}
