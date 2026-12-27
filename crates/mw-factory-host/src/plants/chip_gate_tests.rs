//! 五档控制板只能用成品芯片装：没有封装厂做不出来，配好厂房就走得通。

use super::survival_tests::{have_with_plants, survival_table};

#[test]
fn tier5_boards_need_the_chip_halls() {
    let (items, recipes) = survival_table();
    let crafted = mw_content::survival::reachable(&items, &recipes, |_| true).unwrap();
    assert!(
        !crafted.contains("control_board_t5"),
        "不建厂也能做出五档板"
    );

    let have = have_with_plants(&items, &recipes);
    for key in ["chip_g2", "ic_g2", "control_board_t5", "control_board_t7"] {
        assert!(have.contains(key), "有厂房仍拿不到 {key}");
    }
}
