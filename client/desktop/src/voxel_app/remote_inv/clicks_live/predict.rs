//! 终端存取当场改画面，服务端落定后两边对得上。

use super::rig::*;
use mw_ui::{Screen, UiAction};

fn shown(rig: &mut Rig, key: &str) -> u64 {
    let id = rig.game.items().id(key).expect(key).0;
    match &rig.vui.ui.ui.screen {
        Screen::Vault(s) => s
            .rows()
            .iter()
            .filter(|r| !r.fluid && r.key == id)
            .map(|r| r.count)
            .sum(),
        _ => panic!("终端没开"),
    }
}

#[test]
fn storing_and_taking_change_the_window_before_the_server_answers() {
    let mut rig = Rig::open();
    rig.build();
    rig.hold("vault_disk_1", 1);
    rig.use_block(RACK);
    rig.until("盘进架", |r| r.count("vault_disk_1") == 0);
    rig.hold("stone", 10);
    let slot = rig.vui.ui.with_survival(|s| s.inv.selected);
    rig.use_block(TERM);
    rig.until("开终端", |r| {
        matches!(r.vui.ui.ui.screen, Screen::Vault(_))
    });

    // 只交动作不走帧，命令还没发出去。
    rig.vui
        .vault_action(&mut rig.game, &UiAction::VaultPut { slot });
    assert_eq!(rig.count("stone"), 0);
    assert_eq!(shown(&mut rig, "stone"), 10);
    rig.beats(5);
    assert_eq!(rig.stored("stone"), 10);
    assert_eq!(rig.count("stone"), 0);

    let id = rig.game.items().id("stone").unwrap().0;
    let take = UiAction::VaultTake {
        fluid: false,
        key: id,
        amount: 4,
    };
    rig.vui.vault_action(&mut rig.game, &take);
    assert_eq!(rig.count("stone"), 4);
    assert_eq!(shown(&mut rig, "stone"), 6);
    rig.beats(5);
    assert_eq!(rig.stored("stone"), 6);
    assert_eq!(rig.count("stone"), 4);
    // 只有插盘那句提示，存取没有被拒。
    assert!(
        rig.notices.iter().all(|n| n == "盘已插入"),
        "{:?}",
        rig.notices
    );
}
