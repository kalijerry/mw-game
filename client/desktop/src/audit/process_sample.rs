//! 工艺样例结构无头自查（#6051）：
//! 摆出残缺结构（缺 2 块、错 1 块）→ 右键控制器看到缺块提示与坐标 → 补齐成形接电 →
//! 右键开窗投料（铁锭）→ 等待产出到达出料口 → 右键出料口取到铁板。

use super::Audit;
use crate::survival::Mode;
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::Key;
use mw_world::{coord, BlockPos, BlockRegistry, AIR};
use std::time::{Duration, Instant};

fn aim_block(a: &mut Audit, at: BlockPos) {
    a.aim(Vec3::new(
        at.x as f32 + 0.5,
        at.y as f32 + 0.5,
        at.z as f32 + 0.5,
    ));
    a.wait_secs(0.3);
}

fn right_click(a: &mut Audit, at: BlockPos, slot: Option<usize>) {
    aim_block(a, at);
    if let Some(s) = slot {
        a.frame(&FrameInput {
            slot_key: Some(s),
            ..FrameInput::default()
        });
    }
    a.frame(&FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    });
    a.sync();
    a.sync();
    a.wait_secs(0.4);
}

fn query_window(a: &mut Audit, at: BlockPos) -> Option<Vec<u8>> {
    a.link.asked = Some((at, None));
    a.link.session.query_machine([at.x, at.y, at.z]);
    let deadline = Instant::now() + Duration::from_secs(15);
    while a.link.asked.as_ref().is_some_and(|(_, d)| d.is_none()) {
        if Instant::now() > deadline {
            return None;
        }
        a.idle(1);
    }
    a.link.asked.take().and_then(|(_, d)| d.flatten())
}

pub(super) fn scene(a: &mut Audit) -> Result<(), String> {
    a.lines.push("## 工艺样例结构（#6051）".into());
    a.mode(Mode::Survival)?;
    a.clear()?;
    a.shot("process-0-before")?;

    let feet = a.game.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as i32);
    let ctrl = BlockPos::new(coord(x), coord(y + 1), coord(z + 3));
    let id = |a: &Audit, name: &str| {
        a.game
            .registry()
            .lookup(name)
            .ok_or_else(|| format!("缺少方块 {name}"))
    };
    let b_ctrl = id(a, "base:process_sample_ctrl")?;
    let b_shell = id(a, "base:shell_t1")?;
    let b_in = id(a, "base:port_item_in")?;
    let b_out = id(a, "base:port_item_out")?;
    let b_pwr = id(a, "base:port_energy_t1")?;
    let b_cable = id(a, "base:cable_t1")?;
    let b_gen = id(a, "base:generator")?;
    let b_wrong = id(a, "base:stone")?;

    // 清空附近再摆残缺结构：缺 [2,0,0] 与 [3,0,0]，[1,0,0] 放错成石头。
    for dx in -2..=6 {
        for dy in -1..=2 {
            for dz in -2..=3 {
                a.put(ctrl.offset([dx, dy, dz]), AIR)?;
            }
        }
    }
    a.put(ctrl, b_ctrl)?;
    a.put(ctrl.offset([0, -1, 0]), b_shell)?;
    a.put(ctrl.offset([0, 0, -1]), b_in)?;
    a.put(ctrl.offset([0, 0, 1]), b_pwr)?;
    a.put(ctrl.offset([1, 0, 0]), b_wrong)?;
    a.put(ctrl.offset([4, 0, 0]), b_out)?;
    a.sync();

    // 站到控制器西侧（[-1,0,0] 为空），避开北侧物品入口直接瞄准控制器。
    a.command(&format!("/tp {} {} {}", ctrl.x - 2, ctrl.y - 1, ctrl.z))?;
    a.sync();
    a.wait_secs(0.6);

    right_click(a, ctrl, Some(8));
    let plan_data = query_window(a, ctrl);
    let has_plan = plan_data
        .as_deref()
        .is_some_and(mw_play::PlanSheet::matches);
    let site_open = a.vui.ui.ui.site_open();
    a.lines.push(format!(
        "  - missing: has_plan={has_plan} site_open={site_open}"
    ));
    a.check(has_plan && site_open, "残缺结构右键控制器打开缺块清单");
    a.shot("process-1-missing")?;
    a.press(Key::Escape);
    a.wait_secs(0.3);

    // 修错块、补缺块，并给能量口接电缆与一档发电机，用煤加料。
    a.put(ctrl.offset([1, 0, 0]), b_shell)?;
    a.put(ctrl.offset([2, 0, 0]), b_shell)?;
    a.put(ctrl.offset([3, 0, 0]), b_shell)?;
    a.put(ctrl.offset([0, 0, 2]), b_cable)?;
    let gen_pos = ctrl.offset([0, 0, 3]);
    a.put(gen_pos, b_gen)?;
    a.sync();
    a.command(&format!(
        "/tp {} {} {}",
        gen_pos.x - 2,
        gen_pos.y - 1,
        gen_pos.z
    ))?;
    a.sync();
    a.wait_secs(0.5);
    a.clear()?;
    a.give("coal", 4)?;
    right_click(a, gen_pos, Some(0));
    a.command(&format!("/tp {} {} {}", ctrl.x - 2, ctrl.y - 1, ctrl.z))?;
    a.sync();
    a.wait_secs(0.6);

    right_click(a, ctrl, Some(8));
    let formed_win = query_window(a, ctrl).and_then(|d| mw_play::MachineWindow::decode(&d).ok());
    let formed = formed_win
        .as_ref()
        .and_then(|w| w.process.as_ref())
        .is_some_and(|p| p.formed && p.segments == 3);
    a.check(formed, "补齐后成形且窗口显示 3 层");
    a.shot("process-2-formed")?;
    a.press(Key::Escape);
    a.wait_secs(0.3);

    // 手持锡锭（base:press 无歧义配方：1 锡锭 -> 1 锡板）右键控制器投入，等待产出进入出料口。
    a.clear()?;
    a.give("ingot_tin", 1)?;
    right_click(a, ctrl, Some(0));
    a.check(a.held_count() == 0, "手持锡锭右键控制器投入原料");
    a.press(Key::Escape);

    let out_pos = ctrl.offset([4, 0, 0]);
    let start = Instant::now();
    let mut produced = false;
    while start.elapsed() < Duration::from_secs(30) && !produced {
        a.wait_secs(0.5);
        if let Some(w) = query_window(a, ctrl).and_then(|d| mw_play::MachineWindow::decode(&d).ok())
        {
            if let Some(p) = &w.process {
                produced = p.ports.iter().any(|port| {
                    port.kind == 1
                        && port
                            .contents
                            .iter()
                            .any(|(k, n, _)| k == "plate_tin" && *n > 0)
                });
            }
        }
    }
    a.check(produced, "工艺样例结构加工完毕且控制器窗口显示出料口锡板");
    right_click(a, ctrl, Some(8));
    a.shot("process-3-running")?;
    a.press(Key::Escape);
    a.wait_secs(0.3);

    // 走到出料口北侧地面上，空手潜行右键取到产物。
    a.command(&format!(
        "/tp {} {} {}",
        out_pos.x,
        out_pos.y - 1,
        out_pos.z - 2
    ))?;
    a.sync();
    a.wait_secs(0.6);
    a.clear()?;
    aim_block(a, out_pos);
    let mut sneak = FrameInput {
        slot_key: Some(8),
        ..FrameInput::default()
    };
    sneak.movement.sneak = true;
    a.frame(&sneak);
    sneak.use_pressed = true;
    a.frame(&sneak);
    a.sync();
    a.sync();
    a.check(a.held_count() > 0, "空手潜行右键出料口取到产物");
    a.shot("process-4-output")?;
    Ok(())
}
