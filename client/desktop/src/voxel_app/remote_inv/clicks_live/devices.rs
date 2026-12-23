//! 盘架和机柜：手持盘右键插入，窗口里点击弹出和放入。

use super::rig::*;
use mw_net::RemotePage;
use mw_ui::Screen;

/// 服务端盘架第一个盘位里的盘。
fn first_bay(rig: &mut Rig) -> Option<String> {
    match rig.server_view(RACK).page {
        Some(RemotePage::Drive(bays)) => bays[0].as_ref().map(|d| d.item.clone()),
        other => panic!("不是盘架内容：{other:?}"),
    }
}

fn click_bay(rig: &mut Rig) {
    let rect = match &rig.vui.ui.ui.screen {
        Screen::Drive(s) => s.slot_rect(0),
        _ => panic!("盘架窗口没开"),
    };
    rig.click(rect);
}

#[test]
fn clicks_put_a_disk_in_the_rack_eject_it_and_put_it_back() {
    let mut rig = Rig::open();
    rig.build();
    rig.hold("vault_disk_1", 1);
    rig.use_block(RACK);
    rig.until("盘离手", |r| r.count("vault_disk_1") == 0);
    assert_eq!(first_bay(&mut rig).as_deref(), Some("vault_disk_1"));

    rig.empty_hand();
    rig.use_block(RACK);
    rig.until("开盘架窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Drive(_))
    });
    click_bay(&mut rig);
    rig.until("盘弹回手上", |r| r.count("vault_disk_1") == 1);
    assert_eq!(first_bay(&mut rig), None);
    rig.until(
        "窗口里盘位空了",
        |r| matches!(&r.vui.ui.ui.screen, Screen::Drive(s) if s.disks()[0].is_none()),
    );
    click_bay(&mut rig);
    rig.until("盘又插进去", |r| r.count("vault_disk_1") == 0);
    assert_eq!(first_bay(&mut rig).as_deref(), Some("vault_disk_1"));
    rig.close_window();
}

/// 服务端机柜里装着的部件。
fn installed(rig: &mut Rig) -> Vec<String> {
    match rig.server_view(CABINET).page {
        Some(RemotePage::Cabinet(c)) => c.slots.into_iter().flatten().flatten().collect(),
        other => panic!("不是机柜内容：{other:?}"),
    }
}

fn click_socket(rig: &mut Rig) {
    let rect = match &rig.vui.ui.ui.screen {
        Screen::Cabinet(s) => s.row_rect(0),
        _ => panic!("机柜窗口没开"),
    };
    rig.click(rect);
}

#[test]
fn clicks_in_the_cabinet_window_fit_a_part_and_take_it_out() {
    let mut rig = Rig::open();
    rig.build();
    rig.hold("rack_server", 1);
    rig.use_block(CABINET);
    rig.until("开机柜窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Cabinet(_))
    });
    click_socket(&mut rig);
    rig.until("部件装进去", |r| r.count("rack_server") == 0);
    assert_eq!(installed(&mut rig), ["rack_server"]);
    rig.until("窗口里插槽装上了", |r| {
        matches!(&r.vui.ui.ui.screen, Screen::Cabinet(s) if s.data().slots[0].iter().any(Option::is_some))
    });
    click_socket(&mut rig);
    rig.until("部件退回手上", |r| r.count("rack_server") == 1);
    assert!(installed(&mut rig).is_empty());
    rig.close_window();
}
