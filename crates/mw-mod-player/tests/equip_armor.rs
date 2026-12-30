//! `Op::EquipArmor` 的穿戴、占用拒绝与非护甲拒绝单元测试。

use mw_items::Catalog;
use mw_mod_player::{commit, Intent, Op, PlayerCore, PlayerDomain, PlayersState, Pose};
use mw_runtime::action::{Domain, Reject, ResKey};
use std::sync::Arc;

fn build_state() -> PlayersState {
    let data = r#"{
        "items": [
            {
                "key": "iron_helmet",
                "name": "铁头盔",
                "category": "tool",
                "max_stack": 1,
                "armor": {"slot": "head", "defense": 2, "toughness": 0, "max_durability": 165}
            },
            {
                "key": "cobble",
                "name": "圆石",
                "category": "block",
                "max_stack": 64
            }
        ],
        "recipes": []
    }"#;
    let mut cat = Catalog::default();
    cat.append(data, data).unwrap();
    let (reg, _) = cat.build().unwrap();
    PlayersState::new(Arc::new(reg))
}

#[test]
fn equip_armor_fills_empty_slot_and_rejects_occupied_or_non_armor() {
    let mut st = build_state();
    st.insert(
        1,
        PlayerCore::new(Pose {
            pos: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
        }),
        0,
    );
    let run = |st: &mut PlayersState, key: &str| -> Result<(), Reject> {
        let intent = Intent {
            player: 1,
            expect_rev: None,
            op: Op::EquipArmor {
                key: ResKey::plain(key.to_owned()),
            },
        };
        let checked = PlayerDomain::check(st, &intent)?;
        let mut stage = Default::default();
        PlayerDomain::apply(st, &mut stage, &checked.plan)?;
        commit(st, stage, 100);
        Ok(())
    };

    assert!(run(&mut st, "cobble").is_err());
    assert!(run(&mut st, "iron_helmet").is_ok());
    assert_eq!(
        st.core(1)
            .unwrap()
            .active()
            .armor
            .get(0)
            .map(|s| st.registry().get(s.item).key.as_str()),
        Some("iron_helmet")
    );
    assert!(run(&mut st, "iron_helmet").is_err());
}
