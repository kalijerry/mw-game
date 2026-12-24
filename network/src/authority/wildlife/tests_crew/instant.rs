//! 创造模式整座直接放：不要工程仓、不派飞行机、不管多远；生存照旧要仓。

use super::*;
use mw_construct::BuildPlan;
use mw_world::{BlockPos, AIR};

/// 离下令者很远的几层平台，跨多个区块，超过一个步长的量。
fn far_slab() -> BuildPlan {
    let cell = |i: i32| {
        let at = BlockPos::new(
            coord(16 + i % 64),
            coord(17 + i / (64 * 48)),
            coord(16 + i / 64 % 48),
        );
        (at, STONE)
    };
    BuildPlan::new((0..64 * 48 * 3).map(cell))
}

fn right(st: &AuthorityState, plan: &BuildPlan) -> usize {
    let ok = |(p, b): &&(BlockPos, BlockId)| st.block_at([p.x, p.y, p.z]) == Some(*b);
    plan.cells().iter().filter(ok).count()
}

#[test]
fn creative_lands_everything_at_once_without_a_depot() {
    let mut st = host(6);
    creative(&mut st, P);
    st.land_bulk(&group(&[(DEPOT_AT, AIR)])).unwrap();
    let plan = far_slab();
    st.crew_instant(P, POST_AT, plan.clone()).unwrap();
    run(&mut st, 4);
    assert_eq!(right(&st, &plan), plan.cells().len());
    assert_eq!(st.crew_unbuilt(P), 0);
    assert_eq!(units(&st), (0, 0), "不派飞行机");
    assert!(told(&st, P).contains("搭建完成"));
}

#[test]
fn an_unfinished_instant_build_survives_a_restart() {
    let mut st = host(6);
    creative(&mut st, P);
    let plan = far_slab();
    st.crew_instant(P, POST_AT, plan.clone()).unwrap();
    run(&mut st, 1);
    let left = st.crew_unbuilt(P);
    assert!(left > 0 && left < plan.cells().len(), "{left}");
    st.wildlife = restart::reopen(&st);
    run(&mut st, 4);
    assert_eq!(right(&st, &plan), plan.cells().len());
}

#[test]
fn leaving_creative_drops_the_rest() {
    let mut st = host(6);
    creative(&mut st, P);
    let plan = far_slab();
    st.crew_instant(P, POST_AT, plan.clone()).unwrap();
    run(&mut st, 1);
    let done = right(&st, &plan);
    let mut core = st.players.core(P).unwrap().clone();
    core.mode = Mode::Survival;
    st.players.state.insert(P.0, core, 0);
    run(&mut st, 4);
    assert_eq!((right(&st, &plan), st.crew_unbuilt(P)), (done, 0));
    assert!(told(&st, P).contains("已离开创造模式"));
}

/// 占住的格子留着，让开后补上；撤销就不再补。
#[test]
fn blocked_cells_wait_and_can_be_cancelled() {
    let mut st = host(1);
    creative(&mut st, P);
    st.land_bulk(&group(&[([8, 16, 8], MACHINE)])).unwrap();
    let cells = [8, 9].map(|x| (BlockPos::new(x, 16, 8), DIRT));
    st.crew_instant(P, POST_AT, BuildPlan::new(cells)).unwrap();
    run(&mut st, 100);
    assert_eq!(
        (st.crew_unbuilt(P), st.block_at([9, 16, 8])),
        (1, Some(DIRT))
    );
    assert!(told(&st, P).contains("被占住"));
    send(&mut st, P, 1, Order::Cancel).unwrap();
    st.land_bulk(&group(&[([8, 16, 8], AIR)])).unwrap();
    run(&mut st, 50);
    assert_eq!(st.block_at([8, 16, 8]), Some(AIR));
}

/// 站在一格里被整座围住（#4061）：挪到走得开的地方，原来占着的格子补上。
#[test]
fn a_walled_in_player_is_moved_out_and_the_cells_are_filled() {
    let mut st = host(2);
    creative(&mut st, P);
    st.stand_for_test(P, [8.5, 16.0, 8.5]);
    // 脚下这一格四周三层高、头顶封死，人占的两格也在清单里。
    let cells = (16..19).flat_map(|y| {
        (7..10).flat_map(move |x| (7..10).map(move |z| (BlockPos::new(x, y, z), STONE)))
    });
    let plan = BuildPlan::new(cells);
    st.crew_instant(P, POST_AT, plan.clone()).unwrap();
    run(&mut st, 100);
    assert_eq!(right(&st, &plan), plan.cells().len());
    let feet = st.player_feet(P).unwrap();
    assert!((feet[0] - 8.5).hypot(feet[2] - 8.5) > 1.0, "{feet:?}");
    assert!(told(&st, P).contains("已挪到旁边"));
}
