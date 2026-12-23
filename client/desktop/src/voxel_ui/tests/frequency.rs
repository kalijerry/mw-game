//! 体素局右键入口与联机设置窗口。
use super::*;
use mw_play::{FrequencyWindow, POUCH};
use mw_ui::Screen;

#[test]
fn frequency_pouch_opens_from_the_hand_and_sends_only_window_commands_online() {
    let mut g = crate::test_world::standing();
    let mut vui = VoxelUi::new(&g).unwrap();
    vui.local.online = true;
    vui.ui.with_survival(|s| {
        let id = s.items.id("freq_pouch").unwrap();
        s.inv.inv.set(0, Some(mw_items::ItemStack::new(id, 1)));
    });
    vui.frame(
        &mut g,
        &FrameInput {
            slot_key: Some(0),
            use_pressed: true,
            ..Default::default()
        },
        0.016,
    );
    // 右键只登记请求，服务端内容到了才开窗。
    assert_eq!(vui.take_machine_request(), Some(POUCH));
    assert!(!matches!(vui.ui.ui.screen, Screen::Frequency(_)));
    let reply = |code| {
        FrequencyWindow {
            code,
            charge: Some(16),
            paired: code != 0,
            stock: None,
        }
        .encode()
    };
    vui.adopt_remote_machine(&g, POUCH, &reply(0), true)
        .unwrap();
    assert!(matches!(vui.ui.ui.screen, Screen::Frequency(_)));
    assert!(vui.take_actions().contains(&UiAction::Opened));
    assert_eq!(vui.open_machine_pos(), Some(POUCH));
    let pos = [POUCH.x, POUCH.y, POUCH.z];
    let cmd = |item: &str| MachineCmd {
        pos,
        kind: 6,
        item: item.into(),
        count: 1,
    };
    assert!(vui.apply_frequency(&mut g, pos, "freq:tune:999".into()));
    assert_eq!(vui.take_machine_cmds(), [cmd("freq:tune:999")]);
    vui.adopt_remote_machine(&g, POUCH, &reply(999), true)
        .unwrap();
    assert!(vui.apply_frequency(&mut g, pos, "freq:open:999".into()));
    assert_eq!(vui.take_machine_cmds(), [cmd("freq:open:999")]);
}
