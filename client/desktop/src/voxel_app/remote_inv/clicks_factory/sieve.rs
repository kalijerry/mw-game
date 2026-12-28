//! 筛分台：拿料右键放进去，空手右键手筛，不开窗；蹲下右键取走成品由快速操作管。

use super::rig::Rig;
use mw_play::MachineWindow;
use mw_ui::Screen;

fn window(rig: &mut Rig, rel: [i32; 3]) -> MachineWindow {
    let data = rig.server_machine(rel).expect("窗口有内容");
    let (_, inner) = mw_play::LockWindow::window(&data).unwrap();
    MachineWindow::decode(inner).unwrap()
}

#[test]
fn empty_handed_right_click_sifts_instead_of_opening_the_window() {
    let mut rig = Rig::open(37281);
    rig.clear_stage();
    let sieve = [0, 0, 2];
    rig.set_block(sieve, "base:sieve");
    rig.beats(5);
    rig.hold("gravel", 4);
    rig.use_block(sieve);
    rig.beats(10);
    rig.settle_all();
    if !matches!(rig.vui.ui.ui.screen, Screen::Hud) {
        rig.close_window();
    }
    assert_eq!(window(&mut rig, sieve).reason, mw_play::HAND_SIEVE);

    rig.empty_hand();
    for _ in 0..2 {
        rig.use_block(sieve);
        rig.beats(10);
        rig.settle_all();
        assert!(matches!(rig.vui.ui.ui.screen, Screen::Hud), "手筛不开窗");
    }
    let done = window(&mut rig, sieve);
    let sand = done.outputs.iter().find(|(k, _)| k == "sand");
    assert_eq!(sand.map(|(_, n)| *n), Some(3), "{done:?}");

    // 筛完了，空手右键照常开窗。
    rig.use_block(sieve);
    rig.until("开窗", |r| !matches!(r.vui.ui.ui.screen, Screen::Hud));
}
