//! 服务端玩家战斗护盾：方向格挡、`MWO1` 状态同步、`combat_state` v4 持久化与无 `factory` 依赖测试。

use super::CombatHost;
use crate::authority::death_query::status;
use crate::authority::{PlayerMove, PlayerPose};
use crate::dimension::DimScope;
use mw_mod_vitals::{DamageSource, VitalsRec};
use mw_runtime::{MemoryStore, StateStore};

struct NoActors;
impl mw_mod_combat::host::ActorLookup for NoActors {
    fn actor(&self, _: u64) -> Option<mw_mod_combat::host::ActorInfo> {
        None
    }
}

#[test]
fn player_shield_blocks_front_hits_syncs_status_and_persists_without_factory() {
    let (mut st, p, ticket, mob, _) = super::tests_knockback::make_authority();
    st.admit_player(p, None, [2.0, 5.0, 2.0], 0);
    st.life
        .vitals
        .state
        .insert(p.0, VitalsRec::fresh(st.life.vitals.state.config()), 0);
    // 确认测试环境中不依赖 factory 也可运行护盾。
    assert!(st.factory.is_none());
    st.combat_shield_set(p, 20).unwrap();
    st.combat_shield_raise(p).unwrap();

    // 经权威位姿入口上报玩家朝东（yaw = PI/2 -> (1, 0)），敌怪位于正东 1.5 格处。
    let base_pose = PlayerPose {
        feet: [2.0, 5.0, 2.0],
        yaw: std::f32::consts::FRAC_PI_2,
        ..PlayerPose::default()
    };
    let joined = st
        .update_presence(
            &ticket,
            &DimScope::main(),
            PlayerMove {
                lease: 0,
                sequence: 1,
                pose: Some(base_pose),
            },
        )
        .unwrap();
    // 经权威位姿确认，模拟首个已校验移动包到达。
    st.update_presence(
        &ticket,
        &DimScope::main(),
        PlayerMove {
            lease: joined.lease,
            sequence: 2,
            pose: Some(base_pose),
        },
    )
    .unwrap();
    let mob_pos = st.wildlife.actor_record(mob).unwrap().pose.pos_mm;

    let status_before = status(&st, p);
    assert!(
        status_before.lines().any(|l| l == "shield 20 20 1 0"),
        "MWO1 状态应携带护盾行：{status_before}"
    );

    // 经权威受击路径：4 点正面伤害全部被 20 点能量挡下（耗电 20，自动收盾并需松开）。
    let passed = st.combat_shield_block(p, 4, Some(mob_pos), 0);
    assert_eq!(passed, 0);
    let status_after = status(&st, p);
    assert!(
        status_after.lines().any(|l| l == "shield 0 20 0 1"),
        "格挡后状态应更新为能量 0 且需松开：{status_after}"
    );

    // 背面攻击（玩家改朝西）不受格挡。
    let back_pose = PlayerPose {
        yaw: -std::f32::consts::FRAC_PI_2,
        ..base_pose
    };
    st.update_presence(
        &ticket,
        &DimScope::main(),
        PlayerMove {
            lease: joined.lease,
            sequence: 3,
            pose: Some(back_pose),
        },
    )
    .unwrap();
    st.combat_shield_lower(p);
    st.world.advance(2_000).unwrap();
    st.combat_shield_raise(p).unwrap();
    assert_eq!(st.combat_shield_block(p, 4, Some(mob_pos), 2_000), 4);
    st.hurt(p, 4, DamageSource::Mob(u32::try_from(mob).unwrap()))
        .unwrap();

    // 存读盘后护盾状态精确恢复。
    let mut store = MemoryStore::default();
    st.combat.as_ref().unwrap().save(&mut store).unwrap();
    let bytes = store
        .read_state(mw_mod_combat::host::COMBAT_STATE_DOMAIN)
        .unwrap()
        .unwrap();
    let (reloaded, note) = CombatHost::open(1, 2_000, Some(&bytes), &NoActors).unwrap();
    assert!(note.is_none());
    assert_eq!(
        reloaded.shield_status_line(p.0, 2_000).as_deref(),
        Some("shield 20 20 1 0")
    );
    assert!(st.combat_shield_drop(p));
    assert!(st.combat_shield_status(p, 2_000).is_none());
}
