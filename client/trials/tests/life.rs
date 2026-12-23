//! 生命谐质祭坛场景进场后：核心从反应釜取生质，灌出空白符文。

mod served;

use served::{at, Served};

#[test]
fn the_core_infuses_a_blank_rune_from_the_reactor() {
    let trial = Served::trial("life_altar");
    let core = at(0, 1, -5);
    let made = || {
        trial
            .page(core)
            .actions
            .iter()
            .any(|a| a.key.contains("rune_blank") && mw_play::parse_take(&a.key).is_some())
    };
    for _ in 0..600 {
        trial.frames(5);
        if made() {
            break;
        }
    }
    assert!(made(), "核心：{:?}", trial.page(core).rows);
}
