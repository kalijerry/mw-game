//! 从 `tests_knockback` 拆出：`walk_steps`、`server_applies_sprint_knockback_bonus_only_while_sprinting`。

use super::*;

pub(super) fn walk_steps(
    st: &mut crate::authority::state::AuthorityState,
    ticket: &[u8; 32],
    lease: u64,
    start_seq: u64,
    start_x: f64,
    speed_m_s: f64,
    steps: u64,
) -> f64 {
    let scope = crate::dimension::DimScope::main();
    let dx = speed_m_s * 0.05;
    let mut path_steps = Vec::with_capacity(steps as usize);
    for i in 1..=steps {
        st.world.step().unwrap();
        let feet = [start_x + dx * i as f64, 5.0, 2.0];
        path_steps.push(mw_wire::PathStep {
            sequence: start_seq + i,
            age_ms: ((steps - i) * 50) as u32,
            pose: mw_wire::PlayerPose {
                feet,
                ..Default::default()
            },
        });
    }
    let path = mw_wire::PlayerPath {
        lease,
        turn: 1,
        unsettled: false,
        steps: path_steps,
    };
    assert_eq!(
        st.follow_path(ticket, &scope, &path).unwrap().sequence,
        start_seq + steps
    );
    start_x + dx * steps as f64
}

#[test]
fn server_applies_sprint_knockback_bonus_only_while_sprinting() {
    let (mut st, me, ticket, mob_id, _) = make_authority();
    let scope = crate::dimension::DimScope::main();
    let lease = st
        .update_presence(&ticket, &scope, mw_wire::PlayerMove::default())
        .unwrap()
        .lease;
    assert!(st.place_player(me, [2.0, 5.0, 2.0]));
    // 服务端挪过人，客户端第一次上报只换到新的校正号，之后的路才作数。
    let sync = mw_wire::PlayerPath {
        lease,
        turn: 0,
        unsettled: false,
        steps: Vec::new(),
    };
    st.follow_path(&ticket, &scope, &sync).unwrap();
    let cmd = AuthorityCommand::Attack {
        actor_id: mob_id,
        seen: None,
        at_ms: 0,
    };
    let hit = |st: &mut crate::authority::state::AuthorityState, x: f64, op: u64| {
        let pos_mm = [(x * 1_000.0).round() as Coord + 1_500, 5_000, 2_000];
        st.wildlife.set_pose(
            mob_id,
            mw_runtime::ActorPose {
                pos_mm,
                vel_mm_s: [0, 0, 0],
                yaw_mdeg: 0,
            },
        );
        let t = st.world.now_ms();
        attack::run(st, &ticket, (me, OpId(op), t, Digest(0)), &cmd).expect("攻击应结算");
        st.wildlife.actor_record(mob_id).unwrap().pose.vel_mm_s
    };

    // 步行（4.3 m/s）攻击：只有基础击退，无疾跑加成。
    let x = walk_steps(&mut st, &ticket, lease, 0, 2.0, 4.3, 4);
    let walk_vel = hit(&mut st, x, 1);
    assert_eq!(walk_vel[0], DEFAULT_WEAPON_KNOCKBACK.horiz_mm_s);
    assert_eq!(walk_vel[1], DEFAULT_WEAPON_KNOCKBACK.vert_mm_s);

    // 疾跑（5.6 m/s）跨过冷却后攻击：应叠加疾跑击退加成且伤害不变。
    let x = walk_steps(&mut st, &ticket, lease, 4, x, 5.6, 8);
    let sprint_vel = hit(&mut st, x, 2);
    assert_eq!(
        sprint_vel[0],
        DEFAULT_WEAPON_KNOCKBACK.horiz_mm_s + DEFAULT_WEAPON_KNOCKBACK.sprint_horiz_mm_s,
        "疾跑攻击应叠加疾跑水平击退"
    );
    assert_eq!(sprint_vel[1], DEFAULT_WEAPON_KNOCKBACK.vert_mm_s);
    let hp = st.combat.as_ref().unwrap().host.view().enemies[&mob_id]
        .fighter
        .hp;
    assert_eq!(hp, BASE_MOB_HP - FIST_DAMAGE * 2);

    // 停下超过疾跑宽限窗口后再攻击：回到基础击退。
    for _ in 0..8 {
        st.world.step().unwrap();
    }
    assert_eq!(hit(&mut st, x, 3)[0], DEFAULT_WEAPON_KNOCKBACK.horiz_mm_s);
}
