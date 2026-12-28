//! 从 `tests` 拆出：`lease_zero_tracks_position_immediately_for_regional_grants`、`aborted_landing_approach_expires_and_releases_in_use`、`low_food_tightens_server_horizontal_speed_cap`。

use super::*;

#[test]
fn lease_zero_tracks_position_immediately_for_regional_grants() -> Result<()> {
    let ticket = [21; 32];
    let (mut st, _dir) = state_with_regional_grant(ticket, 1)?;
    let neighbor = ChunkPos::new(1, 0, 0);
    assert!(st.grants.authorize(&ticket, neighbor).is_none());
    let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
    assert_eq!(join.sequence, 0);
    assert!(
        st.grants.authorize(&ticket, neighbor).is_some(),
        "lease == 0 首登后出生点周边视距块应立即可授权"
    );
    assert!(st.grants.in_use(neighbor));
    Ok(())
}

#[test]
fn aborted_landing_approach_expires_and_releases_in_use() -> Result<()> {
    let ticket = [22; 32];
    let (mut st, _dir) = state_with_regional_grant(ticket, 1)?;
    let remembered = [195.5, 66.0, -189.5];
    let near_remembered = ChunkPos::new(13, 4, -12);
    st.ensure_player(PlayerId(1), &ticket, 0)?;
    st.players
        .change_dimension(PlayerId(1), st.route.cur_dim.as_str(), Some(remembered));
    assert!(!st.grants.in_use(near_remembered));

    // 模拟仅完成 fetch_spawn 后直接断线，未建立位姿租约。
    super::super::super::spawn::prepare_landing(&mut st, &ticket);
    assert!(st.grants.in_use(near_remembered));

    // 超时前仍保留着陆视距，供正常客户端拉取碰撞块。
    st.expire_players();
    assert!(st.grants.in_use(near_remembered));

    // 超过 APPROACH_LEASE_MS 后自动回收，不永久占用 in_use。
    st.server.started -= std::time::Duration::from_millis(APPROACH_LEASE_MS + 100);
    st.expire_players();
    assert!(
        !st.grants.in_use(near_remembered),
        "未建租约的着陆窗口超时后必须释放 in_use"
    );
    Ok(())
}

#[test]
fn low_food_tightens_server_horizontal_speed_cap() -> Result<()> {
    let ticket = [42; 32];
    let (mut st, _dir) = state_with_regional_grant(ticket, 1)?;
    st.life
        .diets
        .state
        .insert(1, mw_mod_diet::PlayerDiet::from_text("standard 6").unwrap());
    assert!(st.life.diets.sprint_blocked(1));
    let join = st.update_presence(&ticket, &DimScope::main(), PlayerMove::default())?;
    let step = |seq, dx: f64| PlayerPath {
        lease: join.lease,
        turn: 0,
        unsettled: false,
        steps: vec![mw_wire::PathStep {
            sequence: seq,
            age_ms: 0,
            pose: PlayerPose {
                feet: [join.pose.feet[0] + dx, join.pose.feet[1], join.pose.feet[2]],
                ..join.pose
            },
        }],
    };
    // 初始 0.1 s 额度：低饱食上限 5.8 m/s，走 1.0 m 被拒（不采纳），走 0.4 m 允许。
    let rejected = st.follow_path(&ticket, &DimScope::main(), &step(1, 1.0))?;
    assert_eq!(rejected.sequence, 0, "低饱食时拒绝疾跑速度步");
    let turn = rejected.turn;
    let ok = st.follow_path(
        &ticket,
        &DimScope::main(),
        &PlayerPath {
            turn,
            ..step(2, 0.4)
        },
    )?;
    assert_eq!(ok.sequence, 2, "低饱食时正常步行速度可通过");
    Ok(())
}
