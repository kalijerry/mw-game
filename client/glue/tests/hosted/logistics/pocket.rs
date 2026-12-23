//! 随身终端：附近没有接入点时右键要有提示。
use crate::world;
use mw_play::Survival;
use mw_player::FrameInput;

#[test]
fn the_pocket_terminal_says_so_when_no_access_point_is_near() {
    let mut w = world(2026);
    let b = &mut w.bench;
    b.hold("vault_tool_pocket", 1).unwrap();
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let mut survival = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    let out = b.game.frame_with(&click, 0.05, &mut survival);
    assert_eq!(
        out.notices,
        [mw_play::i18n::tr("play.vault.pocket.no_point")]
    );
}
