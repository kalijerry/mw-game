//! 端到端：在无头客户端编码终端里用鼠标键盘写超过 9 种料且含流体的加工卡，经联机装进接了两台机器的供料口并核对回读。

use super::rig::*;
use mw_net::RemotePage;
use mw_ui::Screen;

const BLANK: &str = "vault_rcard_blank";
const PROC: &str = "vault_rcard_proc";
const FEED_PORT: [i32; 3] = [-1, 1, 3];
const M1: [i32; 3] = [-2, 1, 3];
const M2: [i32; 3] = [-1, 2, 3];

fn pattern(rig: &Rig) -> &mw_ui::PatternScreen {
    match &rig.vui.ui.ui.screen {
        Screen::Pattern(s) => s,
        _ => panic!("编码窗口没开"),
    }
}

#[test]
fn clicks_write_over_nine_items_and_fluid_card_and_install_on_dual_machine_port() {
    let mut rig = Rig::open();
    rig.build();
    rig.set_block(FEED_PORT, "base:vault_port_feed");
    rig.set_block(M1, "base:refinery_vacuum_tower_t4");
    rig.set_block(M2, "base:refinery_vacuum_tower_t4");
    rig.beats(10);

    rig.hold(BLANK, 1);
    rig.use_block(ENCODER);
    rig.until("开编码窗口", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Pattern(_))
    });

    // 切到加工模式，先摆 9 种料进 3×3，再摆第 10 种料进额外输入栏，摆 1 种主产物。
    let mode = pattern(&rig).mode_rect();
    rig.click(mode);
    assert!(pattern(&rig).cells().processing);

    for i in 0..9 {
        let pick = pattern(&rig).pick_rect(i);
        let cell = pattern(&rig).input_rect(i);
        rig.click(pick);
        rig.click(cell);
    }
    let pick9 = pattern(&rig).pick_rect(9);
    let extra0 = pattern(&rig).extra_in_rect(0);
    rig.click(pick9);
    rig.click(extra0);
    let pick10 = pattern(&rig).pick_rect(10);
    let out0 = pattern(&rig).output_rect(0);
    rig.click(pick10);
    rig.click(out0);
    assert_eq!(pattern(&rig).cells().inputs.iter().flatten().count(), 9);
    assert_eq!(pattern(&rig).cells().extra_inputs.len(), 1);

    // 切到流体选择器，搜水并点进流体输入栏。
    let pmode = pattern(&rig).picker_mode_rect();
    rig.click(pmode);
    assert!(pattern(&rig).picker_fluid());
    let search = pattern(&rig).search_rect();
    rig.click(search);
    rig.type_text("water");
    let fpick = pattern(&rig).pick_rect(0);
    let fin0 = pattern(&rig).fluid_in_rect(0);
    rig.click(fpick);
    rig.click(fin0);
    assert_eq!(
        pattern(&rig).cells().fluid_inputs,
        vec![("water".into(), 1000)]
    );

    // 写入工艺卡：经联机发 tag 17 扩展 CardWrite，服务端生成加工卡物品回到背包。
    let write = pattern(&rig).write_rect();
    rig.click(write);
    rig.until("含流体超九料加工卡写好", |r| r.count(PROC) == 1);
    assert_eq!(rig.count(BLANK), 0);
    rig.close_window();

    // 手持加工卡放进接了两台减压塔的供料口，核对联机回读的卡片包含 10 种物品与水。
    rig.hold(PROC, 1);
    rig.use_block(FEED_PORT);
    rig.until("加工卡装进供料口", |r| r.count(PROC) == 0);
    let view = rig.server_view(FEED);
    let Some(RemotePage::Providers(groups)) = view.page else {
        panic!("应返回供料终端分组");
    };
    let port_pos = rig.at(FEED_PORT);
    let group = groups
        .iter()
        .find(|g| g.pos == [port_pos.x, port_pos.y, port_pos.z])
        .expect("供料口应出现在供料终端里");
    let card = group.cards[0].as_ref().expect("槽 0 应有刚装入的卡");
    assert_eq!(card.inputs.len(), 10, "应完整保留 10 种物品输入");
    assert_eq!(card.fluid_inputs, vec![("water".into(), 1000)]);
    assert_eq!(card.outputs.len(), 1);
}
