//! 熬釜场景进场后：能出一瓶药；背包里的药剂饱着也能喝，喝下有增益。

mod served;

use served::{at, Served};

#[test]
fn the_cauldron_bottles_a_potion() {
    let trial = Served::trial("brew");
    let pot = at(0, 1, -3);
    let page = trial.page(pot);
    let finish = page.actions.into_iter().find(|a| a.key == "finish");
    trial.press(pot, &finish.expect("熬釜有出药按钮").key);
    trial.frames(20);
    let page = trial.page(pot);
    assert!(
        page.actions
            .iter()
            .any(|a| mw_play::parse_take(&a.key).is_some()),
        "出药盘：{:?}",
        page.rows
    );
}
