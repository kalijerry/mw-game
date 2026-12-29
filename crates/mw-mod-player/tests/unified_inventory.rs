//! 统一背包回归测试：生存与创造共享同一份 `PlayerInv`，切换模式内容和位置不变。

mod common;
use common::*;
use mw_mod_player::{InvKind, Mode, Op, PlayerCore};
use mw_runtime::ResKey;

#[test]
fn switching_modes_shares_one_inventory_and_keeps_positions() {
    let mut st = state_with(&[]);
    let r = st.registry();
    let mut core = PlayerCore::new(pose());
    core.inv.inv.set(0, Some(stack(r, "log", 60)));
    core.inv.inv.set(1, Some(stack(r, "log", 10)));
    core.inv.inv.set(2, Some(stack(r, "stone", 5)));
    core.inv.inv.set(12, Some(stack(r, "stone", 20)));
    st.insert(7, core, 0);

    let before = st.core(7).unwrap().inv.clone();
    // 生存拒绝取物。
    assert!(run(
        &mut st,
        &intent(
            7,
            Op::Palette {
                key: ResKey::plain("stone"),
                button: 2,
            },
        ),
    )
    .is_err());
    // 切到创造：背包内容与位置完全不变。
    run(&mut st, &intent(7, Op::SwitchMode(Mode::Creative))).unwrap();
    assert_eq!(st.core(7).unwrap().mode, Mode::Creative);
    assert_eq!(st.core(7).unwrap().inv, before);
    // 创造里取一整组 stone 放进背包，再点击第 0 格拿起原木。
    run(
        &mut st,
        &intent(
            7,
            Op::Palette {
                key: ResKey::plain("stone"),
                button: 2,
            },
        ),
    )
    .unwrap();
    run(&mut st, &intent(7, inv(InvKind::Click, 0, 0, 0))).unwrap();
    let creative_inv = st.core(7).unwrap().inv.clone();
    assert_eq!(creative_inv.cursor.0.map(|s| s.count), Some(60));
    assert_eq!(creative_inv.inv.get(0), None);
    // 切回生存：原木、光标和创造里取的石头都在原位，生存下再次拒绝取物。
    run(&mut st, &intent(7, Op::SwitchMode(Mode::Survival))).unwrap();
    let c = st.core(7).unwrap();
    assert_eq!(c.mode, Mode::Survival);
    assert_eq!(c.inv, creative_inv);
    assert!(run(
        &mut st,
        &intent(
            7,
            Op::Palette {
                key: ResKey::plain("stone"),
                button: 2,
            },
        ),
    )
    .is_err());
    assert_eq!(total(&st, 7, "stone"), 5 + 20 + 64);
}
