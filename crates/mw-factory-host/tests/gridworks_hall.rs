//! 电网器材厂：从黏土和沙走到绝缘子。

mod hall_kit;
mod works_kit;

use works_kit::{raise, TERMINAL};

const ROW: [&str; 13] = [
    "porcelain_mill_t4",
    "porcelain_crusher_t4",
    "plant_control",
    "plant_power",
    "porcelain_press_t4",
    "porcelain_dryer_t4",
    "plant_control",
    "plant_power",
    "porcelain_glazer_t4",
    "porcelain_kiln_t4",
    "plant_control",
    "plant_power",
    "hipot_bench_t4",
];

/// 四炉瓷泥过耐压出 60 只绝缘子；4 件碎瓷磨回瓷泥，留在厂里等下一批。
#[test]
fn clay_and_sand_become_insulators() {
    let items = [("clay", 49), ("sand", 16), ("ash_glaze", 8), ("coal", 16)];
    let mut works = raise("plant_terminal_gridworks", &ROW, &items, &[], 0, ("", 0));
    works.hall.run(900_000);
    let view = works
        .hall
        .state
        .plant_view(works.hall.at(TERMINAL))
        .unwrap();
    assert!(view.formed, "{view:?}");
    assert_eq!(works.made("insulator"), 60, "{view:?}");
}
