//! 储罐窗口从点击开始：右键开窗，液位与服务端一致；取水机灌水后重开窗口随之变化。
//! 说明：旧单机与新单机均不支持手持水桶直接右键储罐倒水，这里走取水机+流体管灌水。

use super::rig::Rig;
use mw_play::{LockWindow, PipeWindow, TankWindow};
use mw_ui::Screen;

fn server_tank(rig: &mut Rig, rel: [i32; 3]) -> TankWindow {
    let data = rig.server_machine(rel).expect("储罐有内容");
    let (_, inner) = LockWindow::window(&data).unwrap();
    let (_, inner) = match PipeWindow::split_covers(inner) {
        Ok((_, rest)) => ((), rest),
        Err(_) => ((), inner),
    };
    TankWindow::decode(inner).expect("储罐窗口")
}

fn tank_row_label(rig: &Rig) -> String {
    match &rig.vui.ui.ui.screen {
        Screen::Tank(s) => s.rows()[0].label.clone(),
        _ => panic!("储罐窗口没开"),
    }
}

#[test]
fn clicks_tank_window_matches_server_before_and_after_pump_fills_it() {
    let mut rig = Rig::open(37271);
    rig.clear_stage();
    // 沿 +x 排在 z=2：水源 [0,0,2] -> 取水机 [1,0,2] -> 流体管 [2,0,2] -> 储罐 [3,0,2]。
    // 站在 [0,0,0] 看管道与储罐的 -z 面均无遮挡，看向管道的视线主分量是 +x（朝储罐）。
    let water = [0, 0, 2];
    let pump = [1, 0, 2];
    let pipe = [2, 0, 2];
    let tank = [3, 0, 2];
    for side in [[-1, 0, 2], [0, 0, 1], [0, 0, 3], [0, -1, 2]] {
        rig.set_block(side, "base:stone");
    }
    rig.set_block(water, "base:water");
    rig.set_block(pump, "base:water_pump_t0");
    rig.set_block(pipe, "base:fluid_pipe_t0");
    rig.set_block(tank, "base:tank");
    rig.beats(5);

    // 初始空罐：右键打开储罐窗口，与服务端液位一致（0 mL）。
    rig.empty_hand();
    rig.aim([3.5, 0.5, 2.0]);
    rig.right_click();
    rig.until("打开储罐窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Tank(_))
    });
    let empty_srv = server_tank(&mut rig, tank);
    assert_eq!(empty_srv.total(), 0);
    let empty_label = tank_row_label(&rig);
    assert!(
        empty_label.contains(&empty_srv.capacity().to_string()),
        "{empty_label}"
    );
    rig.close_window();

    // 手持流向扳手右键管道 -z 面，让液体流向 +x（储罐方向）。
    rig.hold("flow_tool", 1);
    rig.aim([2.5, 0.5, 2.0]);
    rig.right_click();
    rig.settle_all();

    // 推进 25 秒游戏时间让泵把水打进储罐。
    rig.beats(500);

    let filled_srv = server_tank(&mut rig, tank);
    assert_eq!(filled_srv.cells[0].fluid.as_deref(), Some("water"));
    assert!(filled_srv.total() > 0, "取水机应已向储罐灌水");

    rig.empty_hand();
    rig.aim([3.5, 0.5, 2.0]);
    rig.right_click();
    rig.until("重开储罐窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Tank(_))
    });
    let label = tank_row_label(&rig);
    let amount = filled_srv.total().to_string();
    assert!(
        label.contains(&amount),
        "窗口显示 {label:?}，服务端液位 {amount}"
    );
    rig.close_window();
}
