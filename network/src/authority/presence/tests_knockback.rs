//! 饥饿禁疾跑玩家受敌怪击退时服务端移动核验防回弹测试。

use crate::authority::combat::{CombatServer, MobHit};
use crate::authority::presence::*;
use crate::authority::TerrainModule;
use crate::dimension::DimScope;
use mw_mod_diet::PlayerDiet;
use mw_runtime::{ModuleSet, WorldConfig};
use mw_wire::{PathStep, PlayerMove, PlayerPath, PlayerPose};
use mw_world::{BlockId, Chunk, ChunkPos, LocalPos, NameTable};
use std::sync::Arc;

#[test]
fn starving_player_receiving_mob_knockback_is_not_rejected_for_speed() {
    let mut chunk = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), BlockId(1));
        }
    }
    let names = Arc::new(NameTable::from_names(vec![
        "base:air".to_owned(),
        "base:stone".to_owned(),
    ]));
    let origin = ChunkPos::new(0, 0, 0);
    let mut modules = ModuleSet::new();
    modules.add(TerrainModule::new(
        (*names).clone(),
        [(origin, chunk)].into(),
    ));
    let world = modules
        .build(WorldConfig {
            tick_ms: 50,
            ..WorldConfig::default()
        })
        .unwrap();
    let mut st = AuthorityState::for_test(
        world,
        names.clone(),
        names,
        Default::default(),
        Default::default(),
    );
    st.combat = Some(CombatServer::bare());
    let me = PlayerId(7);
    let ticket = [33u8; 32];
    st.grants
        .grant(hash_ticket(&ticket), me, 1, origin)
        .unwrap();
    st.players.admit(me, None, [2.5, 1.0, 2.5], 0);
    st.life.vitals.admit(me.0, 0);
    let diet = PlayerDiet::from_text("standard 0").expect("valid starving diet");
    st.life.diets.state.insert(me.0, diet);
    st.life.diets.present.insert(me.0);
    assert!(
        st.life.diets.sprint_blocked(me.0),
        "饥饿应触发禁疾跑 5.8 m/s 上限"
    );

    let join = st
        .update_presence(&ticket, &DimScope::main(), PlayerMove::default())
        .unwrap();
    let lease = join.lease;
    st.presence.0.get_mut(&me).unwrap().pose.feet = [2.5, 1.0, 2.5];
    st.presence.0.get_mut(&me).unwrap().published = true;

    // 服务端注入敌怪命中并推进体征：应写入 hurt 行并放行 5 m/s 击退宽限。
    st.world.step().unwrap();
    st.dim.combat.as_mut().unwrap().push_hit(MobHit {
        at_ms: st.dim.world.now_ms(),
        mob: 9,
        player: me,
        damage: 2,
        attacker_pos_mm: [1_500, 1_000, 2_500],
        knockback_mm_s: [5_000, 2_770, 0],
    });
    st.tick_life().unwrap();
    let status = crate::authority::death_query::status(&st, me);
    assert!(
        status.contains("hurt 1 mob 2 5000 2770 0 1 1500 1000 2500"),
        "状态文本应携带击退与来源坐标: {status}"
    );

    // 玩家在击退作用下以 9.0 m/s（远超饥饿上限 5.8）沿 +X 连续走 8 步（400 ms，共 3.6 格）。
    let mut steps = Vec::new();
    for i in 1..=8u64 {
        st.world.step().unwrap();
        steps.push(PathStep {
            sequence: i,
            age_ms: (8 - i as u32) * 50,
            pose: PlayerPose {
                feet: [2.5 + i as f64 * 0.45, 1.0, 2.5],
                ..Default::default()
            },
        });
    }
    let path = PlayerPath {
        lease,
        turn: 0,
        unsettled: false,
        steps,
    };
    let reply = st
        .follow_path(&ticket, &DimScope::main(), &path)
        .expect("击退轨迹应通过核验");
    assert_eq!(reply.sequence, 8, "全部 8 步击退位移都应被采纳");
    assert_eq!(
        st.presence.reject_counts(),
        MoveRejectCounts::default(),
        "不应触发 RejectReason::Speed 回弹"
    );
}
