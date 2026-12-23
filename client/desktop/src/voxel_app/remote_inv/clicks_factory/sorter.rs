//! 分拣名单与筛选脚本从点击开始：
//! 1) 右键分拣管开名单页，点击设置名单并应用，箱里的货按名单分流到对应出口箱；
//! 2) 从名单页点进筛选脚本编辑器，保存后关掉重开仍在。

use super::rig::Rig;
use mw_play::{LockWindow, PipeWindow};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::Screen;

fn pipe_lines(rig: &mut Rig, rel: [i32; 3]) -> Vec<String> {
    let data = rig.server_machine(rel).expect("管件有内容");
    let (_, inner) = LockWindow::window(&data).unwrap();
    let (_, inner) = match PipeWindow::split_covers(inner) {
        Ok((_, rest)) => ((), rest),
        Err(_) => ((), inner),
    };
    PipeWindow::decode(inner).expect("管件窗口").lines
}

#[test]
fn clicks_sorter_list_routes_items_to_matching_chests() {
    let mut rig = Rig::open(37272);
    rig.clear_stage();
    // 源箱 [-2,0,2] -> 管 [-1,0,2] -> 分拣管 [0,0,2] -> 出口0 [1,0,2] -> 箱A [2,0,2]
    //                                                -> 出口1 [0,0,3] -> 箱B [0,0,4]
    let src = [-2, 0, 2];
    let feed = [-1, 0, 2];
    let sorter = [0, 0, 2];
    let br_a = [1, 0, 2];
    let dst_a = [2, 0, 2];
    let br_b = [0, 0, 3];
    let dst_b = [0, 0, 4];
    rig.set_block(src, "base:chest");
    rig.set_block(feed, "base:pipe_t0");
    rig.set_block(sorter, "base:pipe_sorter");
    rig.set_block(br_a, "base:pipe_t0");
    rig.set_block(dst_a, "base:chest");
    rig.set_block(br_b, "base:pipe_t0");
    rig.set_block(dst_b, "base:chest");
    rig.beats(5);

    // 背包里备好铁矿和煤，作为名单页候选。
    rig.hold("iron_ore", 2);
    rig.hold("coal", 2);
    rig.empty_hand();

    // 右键分拣管开名单页，给出口 1 设铁矿，出口 2 设煤。
    rig.use_block(sorter);
    rig.until("打开分拣名单页", |r| {
        matches!(r.vui.ui.ui.screen, Screen::List(_))
    });
    let exit1 = tr_args("ui.list.row.exit", &[("n", "1")]);
    let exit2 = tr_args("ui.list.row.exit", &[("n", "2")]);
    rig.click_ui_text(&exit1);
    rig.click_ui_item_last("iron_ore");
    rig.click_ui_text(&exit2);
    rig.click_ui_item_last("coal");
    rig.click_ui_text(&tr("ui.label.apply"));
    rig.until("关窗", |r| matches!(r.vui.ui.ui.screen, Screen::Hud));
    rig.settle_all();

    let lines = pipe_lines(&mut rig, sorter);
    assert!(
        lines.iter().any(|l| l == "list:0:iron_ore") && lines.iter().any(|l| l == "list:1:coal"),
        "服务端分拣名单：{lines:?}"
    );

    // 往源箱放入铁矿与煤：在真实源箱窗口里按住 Shift 点击背包格快速移入。
    rig.use_block(src);
    let src_pos = rig.at(src);
    rig.until("打开源箱", |r| r.vui.open_box_pos() == Some(src_pos));
    let k = rig.vui.ui.scale();
    let mut slot_center = |key: &str| {
        let id = rig.game.items().id(key).unwrap();
        let idx = rig
            .vui
            .ui
            .with_survival(|s| (0..36).find(|&i| s.inv.inv.get(i).is_some_and(|st| st.item == id)))
            .expect("背包里有物品");
        let rect = match &rig.vui.ui.ui.screen {
            Screen::Machine(m) => m
                .panel
                .slots
                .iter()
                .find_map(|(r, t)| {
                    (t.region == mw_ui::slots::Region::Player && t.index == idx).then_some(*r)
                })
                .expect("源箱窗口里有该背包格"),
            _ => panic!("源箱窗口没开"),
        };
        egui::pos2((rect.x + rect.w / 2.0) * k, (rect.y + rect.h / 2.0) * k)
    };
    let iron_pos = slot_center("iron_ore");
    let coal_pos = slot_center("coal");
    rig.shift_click_pos(iron_pos);
    rig.shift_click_pos(coal_pos);
    rig.settle_all();
    rig.close_window();
    assert_eq!(rig.count("iron_ore"), 0, "铁矿应已从背包移入源箱");
    assert_eq!(rig.count("coal"), 0, "煤应已从背包移入源箱");

    // 推进管线，确认源箱清空、铁矿与煤各按名单进了不同的出口箱。
    rig.beats(400);
    assert_eq!(
        rig.server_chest_count(src, "iron_ore") + rig.server_chest_count(src, "coal"),
        0,
        "源箱应已清空"
    );
    let got = [dst_a, dst_b].map(|at| {
        (
            rig.server_chest_count(at, "iron_ore"),
            rig.server_chest_count(at, "coal"),
        )
    });
    assert!(
        got == [(2, 0), (0, 2)] || got == [(0, 2), (2, 0)],
        "两个出口箱应各只收一种货：{got:?}"
    );
}

#[test]
fn clicks_script_editor_saves_and_persists_after_reopen() {
    let mut rig = Rig::open(37273);
    rig.clear_stage();
    let filter = [0, 0, 2];
    rig.set_block(filter, "base:pipe_filter");
    rig.beats(5);

    rig.empty_hand();
    rig.use_block(filter);
    rig.until("打开筛管窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::List(_))
    });
    // 点规则按钮打开规则编辑器，再点代码按钮进筛选脚本窗口。
    rig.click_ui_text(&tr("ui.rule.button"));
    rig.click_ui_text(&tr("ui.rule.code"));
    rig.until("打开筛选脚本窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::External) && r.has_egui_text(&tr("ui.script.save"))
    });
    // 点保存（默认模板会筛名称含“锭”的物品），等关窗与服务端落定。
    let save_label = tr("ui.script.save");
    rig.click_egui_text(&save_label);
    rig.until("关窗", |r| matches!(r.vui.ui.ui.screen, Screen::Hud));
    rig.settle_all();

    let lines = pipe_lines(&mut rig, filter);
    assert!(
        lines.iter().any(|l| l.starts_with("rule:in:lua:")),
        "服务端应保存脚本规则：{lines:?}"
    );

    // 重开筛管窗口，再点规则按钮进脚本窗口，确认原文还在。
    rig.use_block(filter);
    rig.until("重开筛管窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::List(_))
    });
    rig.click_ui_text(&tr("ui.rule.button"));
    rig.until("重开脚本窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::External) && r.has_egui_text(&tr("ui.script.save"))
    });
    assert!(
        rig.has_egui_text("function accept(item)"),
        "重开后应保留脚本内容"
    );
    rig.close_window();
}
