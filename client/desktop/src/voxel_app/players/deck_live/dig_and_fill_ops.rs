//! 从 `deck_live` 拆出：`dig_and_fill`、`wait`、`scan`。

use super::*;

/// 低头挖开身前一格，另一人看到缺口；把挖下的补上，再挖开。返回哪座环、哪一格，
/// 和留在旁边接着转的粉碎机。
pub(super) fn dig_and_fill(pair: &mut [Client; 2]) -> (u32, BlockPos, plant::Mill) {
    let space = pair[0].game.deck_pose().unwrap().space;
    // 登上来的地方是圆边，不能改，先走到甲板上。
    // 护栏每 32 格里占第 4 到 15 格，登上来正对着哪一段看环转到了哪，先横着挪到缺口前。
    let level = |c: &mut Client| {
        let along = c.game.deck_pose().unwrap().feet[0];
        let off = (24.0 - along + 16.0).rem_euclid(32.0) - 16.0;
        let step = |go: bool| if go { 1.0 } else { 0.0 };
        FrameInput {
            movement: MoveInput {
                forward: step(off.abs() < 1.0),
                right: step(off.abs() > 0.3) * off.signum(),
                ..Default::default()
            },
            ..Default::default()
        }
    };
    // 截面每 40 列里前 21 列是甲板，其余是圆边。
    let deck = |c: &Client| {
        let [_, h, s] = c.game.deck_pose().unwrap().feet;
        (0.0..0.5).contains(&h) && (4.0..17.0).contains(&s.rem_euclid(40.0))
    };
    run(pair, "走上甲板", 60, level, |pair| deck(&pair[0]));
    // 视线压到脚前一两格。
    let tilt = |c: &mut Client| {
        let off = c.game.deck_pose().unwrap().pitch + 1.0;
        FrameInput {
            mouse_delta: glam::Vec2::new(0.0, off * 200.0),
            ..Default::default()
        }
    };
    run(pair, "低头", 20, tilt, |pair| {
        (pair[0].game.deck_pose().unwrap().pitch + 1.0).abs() < 0.05
    });
    let feet = pair[0].game.deck_pose().unwrap().feet;
    let before = scan(&pair[0], space, feet);
    let dig = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    run(
        pair,
        "挖开一格",
        60,
        |_| dig,
        |pair| scan(&pair[0], space, feet) != before,
    );
    let after = scan(&pair[0], space, feet);
    let changed = before.iter().zip(&after).find(|(a, b)| a != b);
    let (&(at, old), &(_, hole)) = changed.unwrap();
    assert!(old != AIR && hole == AIR);
    // 挖下来的掉在缺口里，走过去捡起来再退回原处。补的时候只点一次，不能丢。
    run(pair, "另一人也看到缺口", 60, still, |pair| {
        pair[1].cell(space, at) == Some(AIR)
    });
    fetch(pair, "挖下的到手", at, |c| c.bag.held().is_some());
    let click = std::cell::Cell::new(true);
    let put = |_: &mut Client| {
        let now = click.replace(false);
        FrameInput {
            use_pressed: now,
            use_held: now,
            ..Default::default()
        }
    };
    run(pair, "补上，另一人也看到", 60, put, |pair| {
        pair.iter().all(|c| c.cell(space, at) == Some(old))
    });
    // 本机先画的过了期限还在，说明服务端认了，也扣了东西。
    wait(pair, 3);
    assert!(pair.iter().all(|c| c.cell(space, at) == Some(old)));
    assert!(pair[0].bag.held().is_none(), "没扣东西");
    trunk::store_and_dig(pair, space, at);
    let open = plant::place_and_dig(pair, space, at);
    // 再挖开，留着缺口等重开。
    dig_out(pair, "再挖开", space, at);
    wait(pair, 3);
    assert!(pair.iter().all(|c| c.cell(space, at) == Some(AIR)));
    plant::wide(pair, space);
    let mill = plant::power_up(pair, space, at, open);
    (space, at, mill)
}

pub(super) fn wait(pair: &mut [Client; 2], seconds: u64) {
    let start = Instant::now();
    run(pair, "时间到", seconds + 5, still, |_| {
        start.elapsed() > Duration::from_secs(seconds)
    });
}

/// `feet` 身边的方块。
pub(super) fn scan(c: &Client, space: u32, feet: [f32; 3]) -> Vec<(BlockPos, BlockId)> {
    let [x, y, z] = feet.map(|v| v.floor() as i32);
    let mut out = Vec::new();
    for dx in -4..=4 {
        for dy in -3..=2 {
            for dz in -4..=4 {
                let at = BlockPos::new(coord(x + dx), coord(y + dy), coord(z + dz));
                out.push((at, c.cell(space, at).unwrap_or(AIR)));
            }
        }
    }
    out
}
