//! 塑封坯走老化和分选出三档芯片；中档仍是原来的成品芯片。

mod clean_hall;
mod hall_kit;

use clean_hall::{build, load, out, TERMINAL};
use hall_kit::Hall;

#[test]
fn burned_in_parts_sort_into_three_grades() {
    let mut hall = Hall::open(None);
    let devices = ["burn_in_oven_t5+chip_sorter_t5+plant_control+plant_power"];
    let out = out(build(&mut hall, "plant_terminal_pack", &[], &devices));
    hall.run(120_000);
    load(&mut hall, &[("ic_molded", 16)], &[]);
    hall.run(120_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let made = ["ic_g2_prime", "ic_g2", "ic_g2_down", "ic_burned"].map(|k| hall.output(out, k));
    assert_eq!(made, [4, 10, 2, 0], "{view:?}");
}

#[test]
fn later_generations_share_the_oven_and_sorter() {
    let mut hall = Hall::open(None);
    let devices = ["burn_in_oven_t5+chip_sorter_t5+plant_control+plant_power"];
    let out = out(build(&mut hall, "plant_terminal_pack", &[], &devices));
    hall.run(120_000);
    load(&mut hall, &[("ic_molded", 16), ("ic_g3_raw", 16)], &[]);
    hall.run(240_000);
    let view = hall.state.plant_view(TERMINAL).unwrap();
    let made = ["ic_g2_prime", "ic_g3_prime", "ic_g3", "ic_g3_down"].map(|k| hall.output(out, k));
    assert_eq!(made, [4, 4, 10, 2], "{view:?}");
}
