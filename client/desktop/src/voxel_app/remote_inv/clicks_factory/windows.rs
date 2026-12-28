//! 面件、调度、频道、控制器四个窗口从点击开始：
//! 各开窗改一项设置，应用后关窗重开，设置仍在且服务端一致。

use super::rig::Rig;
use mw_play::{FrequencyWindow, LockWindow, PipeWindow};
use mw_ui::i18n::tr;
use mw_ui::{FormField, Screen};

fn pipe_lines(rig: &mut Rig, rel: [i32; 3]) -> Vec<String> {
    let data = rig.server_machine(rel).expect("窗口有内容");
    let (_, inner) = LockWindow::window(&data).unwrap();
    let (covers, rest) = PipeWindow::split_covers(inner).unwrap_or((Vec::new(), inner));
    let mut lines = covers;
    if !rest.is_empty() && PipeWindow::is_pipe(rest) {
        lines.extend(PipeWindow::decode(rest).unwrap().lines);
    }
    lines
}

#[test]
fn clicks_cover_window_changes_setting_and_persists_after_reopen() {
    let mut rig = Rig::open(37274);
    rig.clear_stage();
    let machine = [0, 0, 2];
    rig.set_block(machine, "base:crusher");
    rig.beats(5);

    rig.hold("cover_push_t1", 1);
    rig.use_block(machine);
    rig.until("打开面件窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Form(_))
    });
    // 默认是推送，点分段开关里的“拉取”切换过去（避开标题栏同名的只读徽标）。
    rig.click_ui_text(&tr("ui.cover.dir.pull"));
    rig.click_ui_text(&tr("ui.label.apply"));
    rig.until("关窗", |r| matches!(r.vui.ui.ui.screen, Screen::Hud));
    rig.settle_all();

    let lines = pipe_lines(&mut rig, machine);
    assert!(
        lines.iter().any(|l| l.contains(":push:pull:")),
        "服务端应保存面件设置：{lines:?}"
    );

    // 关掉重开：仍显示拉取（选项下标 1）。
    rig.hold("cover_push_t1", 1);
    rig.use_block(machine);
    rig.until("重开面件窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Form(_))
    });
    let at = match &rig.vui.ui.ui.screen {
        Screen::Form(f) => match &f.fields()[0] {
            FormField::Choice { at, .. } => *at,
            other => panic!("意外字段：{other:?}"),
        },
        _ => panic!("面件窗口没开"),
    };
    assert_eq!(at, 1, "重开后方向应仍为拉取");
    rig.close_window();
}

#[test]
fn clicks_route_window_changes_setting_and_persists_after_reopen() {
    let mut rig = Rig::open(37275);
    rig.clear_stage();
    let node = [0, 0, 2];
    rig.set_block(node, "base:route_node");
    rig.beats(5);

    // 模块要有实物才装得上。
    rig.hold("route_mod_desk", 1);
    rig.empty_hand();
    rig.use_block(node);
    rig.until("打开调度窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Route(_))
    });
    // 点“加请求台”模块按钮添加一项，再点应用。
    rig.click_ui_text(&tr("ui.route.add.desk"));
    rig.click_ui_text(&tr("ui.label.apply"));
    rig.until("关窗", |r| matches!(r.vui.ui.ui.screen, Screen::Hud));
    rig.settle_all();

    let lines = pipe_lines(&mut rig, node);
    assert!(
        lines.iter().any(|l| l == "route:add:desk"),
        "服务端应保存调度模块：{lines:?}"
    );

    rig.use_block(node);
    rig.until("重开调度窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Route(_))
    });
    let list = rig.draw_list();
    let desk_name = tr("ui.route.add.desk");
    assert!(
        list.cmds.iter().any(|c| matches!(
            c,
            mw_ui::DrawCmd::Text { text, .. } if text.contains(&desk_name)
        )),
        "重开后调度窗口应仍显示已添加的模块"
    );
    rig.close_window();
}

#[test]
fn clicks_frequency_window_changes_code_and_persists_after_reopen() {
    let mut rig = Rig::open(37276);
    rig.clear_stage();
    let chest = [0, 0, 2];
    rig.set_block(chest, "base:freq_chest");
    rig.beats(5);

    rig.empty_hand();
    rig.use_block(chest);
    rig.until("打开频道窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Frequency(_))
    });
    // 默认编辑值 1，点 +10 变成 11，再点应用配对。
    rig.click_ui_text("+10");
    rig.click_ui_text(&tr("ui.label.apply"));
    rig.settle_all();

    let data = rig.server_machine(chest).expect("频道箱有内容");
    let (_, inner) = LockWindow::window(&data).unwrap();
    let win = FrequencyWindow::decode(inner).expect("频道窗口");
    assert_eq!(win.code, 11, "服务端频道码应为 11");

    rig.close_window();
    rig.use_block(chest);
    rig.until("重开频道窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Frequency(_))
    });
    let list = rig.draw_list();
    // 顶部三位数码管使用 FONT_TITLE 等宽数字绘制 "0" "1" "1"。
    let digits: String = list
        .cmds
        .iter()
        .filter_map(|c| match c {
            mw_ui::DrawCmd::Text {
                text,
                size,
                style: mw_ui::draw::FontStyle::MonoNumeric,
                ..
            } if *size == mw_ui::tokens::FONT_TITLE
                && text.len() == 1
                && text.chars().all(|ch| ch.is_ascii_digit()) =>
            {
                Some(text.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(digits, "011", "重开后窗口应仍显示频道 011");
    rig.close_window();
}

#[test]
fn clicks_controller_window_names_device_and_persists_after_reopen() {
    controller_window_names_device(37277, "base:controller");
}

#[test]
fn clicks_dispatch_controller_opens_the_program_window() {
    controller_window_names_device(37278, "base:dispatch_controller");
}

fn controller_window_names_device(seed: i64, block: &str) {
    let mut rig = Rig::open(seed);
    rig.clear_stage();
    let ctrl = [0, 0, 2];
    let chest = [1, 0, 2];
    rig.set_block(ctrl, block);
    rig.set_block(chest, "base:chest");
    rig.beats(5);

    rig.empty_hand();
    rig.use_block(ctrl);
    rig.until("打开控制器窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::External) && r.has_egui_text(&tr("ui.controller.save"))
    });
    let title = if block == "base:dispatch_controller" {
        "ui.controller.title_dispatch"
    } else {
        "ui.controller.title"
    };
    assert!(rig.has_egui_text(&tr(title)), "窗口标题应认得是哪种控制器");
    // 给相连的箱子起名并点保存。
    let hint = tr("ui.controller.name_hint");
    rig.click_egui_text(&hint);
    rig.type_text("源箱");
    let save = tr("ui.controller.save");
    rig.click_egui_text(&save);
    rig.settle_all();
    rig.close_window();

    let lines = pipe_lines(&mut rig, ctrl);
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("ctl:at:") && l.ends_with(":源箱")),
        "服务端应保存设备名字：{lines:?}"
    );

    rig.use_block(ctrl);
    rig.until("重开控制器窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::External) && r.has_egui_text(&tr("ui.controller.save"))
    });
    assert!(rig.has_egui_text("源箱"), "重开后控制器窗口应保留设备名");
    rig.close_window();
}
