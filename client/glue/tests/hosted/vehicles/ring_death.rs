//! 生存模式死在车上或环上：遗物箱留在脚边，跟着走，不悬在半空。
use super::carry::{drive, moving, plain};
use super::clicks_ring::{go, stay};
use super::kits::{board, put_down};
use crate::{creative, world, World};
use mw_net_glue::Stepper;
use mw_network::authority::Scene;
use mw_world::BlockPos;

/// 拿 20 块石头死在站着的地方，核对箱子就在脚边、东西都在里面，返回它在哪一格。
fn die(b: &mut Stepper) -> (u32, BlockPos) {
    b.net.server_command("/gamemode survival".into());
    b.mode = mw_play::Mode::Survival;
    b.net.server_command("/give stone 20".into());
    stay(b, 10);
    assert_eq!(b.count("stone"), 20);
    b.net.server_command("/kill".into());
    let (mut last, mut found) = (None, None);
    for _ in 0..40 {
        last = b.game.on_space().or(last);
        stay(b, 1);
        let (key, feet) = last.expect("站在上面");
        let foot = feet.floor();
        let foot = BlockPos::new(foot.x as _, foot.y as _, foot.z as _);
        let around =
            (-3..=3).flat_map(|x| (-1..3).flat_map(move |y| (-3..=3).map(move |z| [x, y, z])));
        let mut cells = around.map(|d| foot.offset(d));
        let boxed = |p: &BlockPos| {
            let (id, cell) = (key.0, [p.x, p.y, p.z]);
            let look = move |s: &mut Scene<'_>| {
                let at = s.aboard(id, cell).unwrap();
                s.count(at, "stone").unwrap_or(0)
            };
            b.net.stage(look).unwrap() == 20
        };
        found = cells.find(boxed).map(|p| (key, p));
        if found.is_some() {
            break;
        }
    }
    let (key, at) = found.expect("箱子在脚边");
    // 大环方块修订按 CLOSE_INTERVAL（300ms）轮询拉取，多等几拍直到客户端同步到新遗物箱。
    for _ in 0..30 {
        if b.count("stone") == 0
            && b.game
                .space_block(key, at)
                .is_some_and(|blk| blk != mw_world::AIR)
        {
            break;
        }
        stay(b, 1);
    }
    assert_eq!(b.count("stone"), 0);
    let block = b.game.space_block(key, at).expect("看得到箱子");
    assert_ne!(block, mw_world::AIR);
    (key.0, at)
}

#[test]
fn dying_on_the_ring_leaves_the_box_on_the_ring() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    creative(&mut b);
    b.net.server_command("/ring".into());
    go(&mut b);
    die(&mut b);
}

#[test]
fn dying_on_a_moving_truck_leaves_the_box_on_the_truck() {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    put_down(&mut b, "vehicle_kit_truck", [0.5, 1.0, -2.5]);
    let truck = b.game.vehicles()[0];
    board(&mut b);
    drive(&mut b, 40);
    b.frame(moving(0.0, true));
    b.until("离座", |b| b.game.driving().is_none()).unwrap();
    let (key, _) = die(&mut b);
    assert_eq!(key, truck.0);
}
