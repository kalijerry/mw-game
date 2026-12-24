//! 厂房图纸：放下终端，右键开窗，点图纸看清单，一键搭起整座芯片车间。

use super::Audit;
use crate::survival::Mode;
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::Key;
use mw_world::{coord, BlockPos, BlockRegistry};
use std::time::{Duration, Instant};

/// 等服务端把车间搭完最多这么久。
const BUILD_LIMIT: Duration = Duration::from_secs(600);

pub(super) fn scene(a: &mut Audit) -> Result<(), String> {
    a.lines.push("## 厂房图纸".into());
    a.mode(Mode::Creative)?;
    // 界面头一次排版会关掉开着的窗口，先画一帧。
    a.shot("10-hall-before")?;
    let feet = a.game.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as i32);
    // 玩家朝南，厂房从终端往南铺开。
    let terminal = BlockPos::new(coord(x), coord(y), coord(z + 2));
    let id = a.game.registry().lookup("base:plant_terminal_wafer");
    a.put(terminal, id.ok_or("缺少厂房终端")?)?;
    let middle = [terminal.x, terminal.y, terminal.z].map(|v| v as f32 + 0.5);
    open(a, middle)?;
    a.check(a.vui.ui.ui.site_open(), "右键厂房终端打开窗口");
    a.shot("11-hall-terminal")?;

    let button = a.vui.site_button("print_chip_shop");
    a.check(button.is_some(), "终端窗口里有芯片车间的图纸");
    let Some(button) = button else {
        return Ok(());
    };
    a.vui.press_site(&mut a.game, button);
    a.shot("12-hall-print")?;
    let said = a.vui.press_site(&mut a.game, 0);
    a.lines
        .push(format!("  - 提示：{}", said.unwrap_or_default()));
    let notices = a.sync();
    a.press(Key::Escape);
    if let Some(why) = notices.iter().find(|n| n.starts_with("没有下达")) {
        let why = format!("一键搭建被服务端拒绝：{why}");
        a.fail(&why);
        return Ok(());
    }
    // 施工由服务端的工程单位按拍推进，隔一阵开窗看厂房认出来没有。
    let start = Instant::now();
    let mut formed = false;
    while !formed && start.elapsed() < BUILD_LIMIT {
        a.wait_secs(10.);
        open(a, middle)?;
        formed = a.vui.ui.ui.site_open() && a.vui.site_button("print_chip_shop").is_none();
        a.press(Key::Escape);
    }
    a.check(formed, "照图纸搭好，厂房成形");
    // 人站在北墙外，沿墙往东看。
    let far = [20, 1, 9].map(|v| v as f32);
    a.aim(Vec3::from(middle) + Vec3::from(far));
    a.idle(5);
    a.shot("13-hall-built")?;
    gap(a, terminal)
}

/// 在墙上拆掉一格：窗口给出看缺口的按钮，按下去视线正对那一格。
/// 对着终端右键，等服务端把页面送到。
fn open(a: &mut Audit, middle: [f32; 3]) -> Result<(), String> {
    a.aim(Vec3::from(middle));
    a.frame(&FrameInput {
        slot_key: Some(8),
        ..FrameInput::default()
    });
    a.frame(&FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    });
    a.sync();
    a.wait_secs(0.5);
    Ok(())
}

fn gap(a: &mut Audit, terminal: BlockPos) -> Result<(), String> {
    let hole = BlockPos::new(terminal.x + 3, terminal.y + 1, terminal.z - 1);
    a.put(hole, mw_world::BlockId(0))?;
    a.wait_secs(2.);
    let middle = [terminal.x, terminal.y, terminal.z].map(|v| v as f32 + 0.5);
    open(a, middle)?;
    a.shot("14-hall-gap-window")?;
    let button = a.vui.site_button("gap_look");
    a.check(button.is_some(), "墙上缺一格，窗口里有看缺口的按钮");
    let said = button.and_then(|b| a.vui.press_site(&mut a.game, b));
    a.lines
        .push(format!("  - 提示：{}", said.unwrap_or_default()));
    let look = a.game.player().look;
    let (yaw, pitch) = (look.yaw, look.pitch);
    a.aim(Vec3::new(hole.x as f32, hole.y as f32, hole.z as f32) + 0.5);
    let want = a.game.player().look;
    let near = (want.yaw - yaw).abs() < 0.01 && (want.pitch - pitch).abs() < 0.01;
    a.check(near, "视线转到缺口正中");
    a.idle(2);
    a.shot("15-hall-gap")
}
