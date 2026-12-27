//! 控制室面板：按离面板的远近一台一台停车、开车。

mod circuit_rig;

use circuit_rig::*;
use mw_world::BlockPos;

const PANEL: BlockPos = BlockPos::new(13, 4, 1);
const NEAR: BlockPos = BlockPos::new(10, 4, 4);
const FAR: BlockPos = BlockPos::new(10, 4, 12);

fn rig() -> Rig {
    let mut r = Rig::open();
    for cell in [NEAR, FAR] {
        r.place(cell, "base:electrolyzer_t4");
        r.place(cell.offset([3, 0, 0]), "base:process_regulator");
    }
    r.place(PANEL, "base:control_room_panel");
    r.run(50, 100);
    r
}

/// （近的、远的）是否在运行。
fn running(r: &Rig) -> (bool, bool) {
    let on = |at| {
        let ind = &r.factory.industry;
        ind.read_machine(at, |machine| machine.regulation().0 > 0)
            .unwrap()
    };
    (on(NEAR), on(FAR))
}

#[test]
fn one_click_stops_far_first_and_starts_near_first() {
    let mut r = rig();
    assert_eq!(running(&r), (true, true));

    r.factory.press_site(PANEL, "control_room_stop").unwrap();
    r.run(50, 200);
    assert_eq!(running(&r), (true, false), "远的先停");
    let view = r.factory.industry.control_room_view(PANEL).unwrap();
    assert!(view.stopped);
    let on: Vec<_> = view.loops.iter().map(|l| l.running).collect();
    assert_eq!(on, [true, false], "读数按开车顺序排");
    r.run(50, 2_000);
    assert_eq!(running(&r), (false, false));

    assert!(r.factory.press_site(PANEL, "control_room_stop").is_err());
    r.factory.press_site(PANEL, "control_room_start").unwrap();
    r.run(50, 200);
    assert_eq!(running(&r), (true, false), "近的先开");
    r.run(50, 2_000);
    assert_eq!(running(&r), (true, true));
}
