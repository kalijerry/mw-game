//! “整车”物品：拿着右键地面，服务端放下整车、扣掉一件。
use crate::{world, World};
use mw_net_glue::Stepper;

/// 把相对出生点的一个长方体整个填成 `block`。
fn fill(b: &mut Stepper, lo: [i32; 3], hi: [i32; 3], block: &str) {
    let (from, to) = (b.at(lo[0], lo[1], lo[2]), b.at(hi[0], hi[1], hi[2]));
    let lines = [
        format!("/edit pos1 {} {} {}", from.x, from.y, from.z),
        format!("/edit pos2 {} {} {}", to.x, to.y, to.z),
        format!("/edit set {block}"),
    ];
    for line in lines {
        let seen = b.net.replies.len();
        b.command(line, |b| b.net.replies.len() > seen).unwrap();
        let (ok, said) = &b.net.replies[seen];
        assert!(*ok, "{said}");
    }
    let id = b.block_id(block);
    b.beats_until("填好", 200, |b| {
        b.game.block(from) == Some(id) && b.game.block(to) == Some(id)
    })
    .unwrap();
}

#[test]
fn right_clicking_the_ground_with_a_kit_puts_a_truck_there() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    // 天然地形起伏不定，车头前面另铺一块够大的平地。
    for dx in -3..=3 {
        for dz in -9..=-1 {
            b.set([dx, -1, dz], "base:stone").unwrap();
            for dy in 0..5 {
                b.set([dx, dy, dz], "base:air").unwrap();
            }
        }
    }
    let item = mw_vehicle_plan::item_of("truck");
    b.hold(&item, 1).unwrap();
    b.aim([0.5, 0.0, -1.5]);
    b.click().unwrap();
    b.beats_until("车出来", 100, |b| b.game.vehicles().len() == 1)
        .unwrap();
    b.until("扣掉一件", |b| b.count(&item) == 0).unwrap();
}

/// 站在岸上对着水面右键下水：放得下、扣掉一件。浮沉见 `mw-fleet` 的蓝图物理用例。
#[test]
fn a_boat_kit_is_launched_from_the_quay() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    // 岸和脚下同高，北边挖一口四面围住、三格深的水池，装得下整条船。
    fill(&mut b, [-8, -4, -30], [8, -1, 0], "base:stone");
    fill(&mut b, [-8, 0, -30], [8, 6, 0], "base:air");
    fill(&mut b, [-7, -3, -29], [7, -1, -2], "base:water");
    b.beats(20).unwrap();
    let near = b.at(0, -1, -3);
    b.sync(near).unwrap();
    let item = mw_vehicle_plan::item_of("boat");
    b.hold(&item, 1).unwrap();
    b.aim([0.5, -0.1, -3.5]);
    // 手里的东西先让服务端认到，再右键。
    b.beats(5).unwrap();
    b.settle().unwrap();
    b.click().unwrap();
    b.beats_until("下水", 300, |b| b.game.vehicles().len() == 1)
        .unwrap();
    b.until("扣掉一件", |b| b.count(&item) == 0).unwrap();
}
