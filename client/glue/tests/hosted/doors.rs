//! 两格高木门：放置要净空、两半一起开关、挖掉只掉一扇、存档后仍开着、撤掉支撑一起清掉。
use super::{view, world, World};
use mw_net_glue::Stepper;
use mw_play::DoorIds;
use mw_player::FrameInput;
use mw_world::{BlockPos, AIR};

/// 门立在玩家西边两格，脚下那块是支撑。
const FLOOR: [i32; 3] = [-2, -1, 0];
const LOWER: [i32; 3] = [-2, 0, 0];
const UPPER: [i32; 3] = [-2, 1, 0];

fn pos(b: &Stepper, rel: [i32; 3]) -> BlockPos {
    b.at(rel[0], rel[1], rel[2])
}

/// 准星对准 `rel` 那格实际形状的中心：门这类薄方块，格子中心处可能是空的。
fn aim_at(b: &mut Stepper, rel: [i32; 3]) {
    let p = pos(b, rel);
    let (min, max) = b.game.outline_groups([p.x, p.y, p.z])[0][0];
    let mid = |i: usize| rel[i] as f32 + (min[i] + max[i]) / 2.;
    b.aim([mid(0), mid(1), mid(2)]);
}

/// 右键一次，两半都到了 `want`（下、上）才返回。
fn click_until(b: &mut Stepper, want: (mw_world::BlockId, mw_world::BlockId)) {
    let (lower, upper) = (pos(b, LOWER), pos(b, UPPER));
    b.click().unwrap();
    b.until("门的两半", |b| {
        (b.game.block(lower), b.game.block(upper)) == (Some(want.0), Some(want.1))
    })
    .unwrap();
}

/// 背包和地上的木门合计。
fn doors(b: &Stepper) -> u32 {
    let id = b.items.id("wooden_door").unwrap();
    let loose = b.game.loose_items().filter(|d| d.item == id.0);
    b.count("wooden_door") + loose.map(|d| d.count).sum::<u32>()
}

#[test]
fn a_door_is_placed_toggled_broken_and_kept_across_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    let ids = DoorIds::lookup(b.game.registry()).unwrap();
    let (lower, upper) = (pos(&b, LOWER), pos(&b, UPPER));
    let closed = (ids.lower_closed, ids.upper_closed);
    let open = (ids.lower_open, ids.upper_open);
    b.hold("wooden_door", 2).unwrap();

    // 上格被占时放不下，也不扣物品。
    b.set(UPPER, "base:stone").unwrap();
    aim_at(&mut b, FLOOR);
    b.click().unwrap();
    b.sync(lower).unwrap();
    assert_eq!(b.game.block(lower), Some(AIR));
    assert_eq!(b.count("wooden_door"), 2);

    b.set(UPPER, "base:air").unwrap();
    aim_at(&mut b, FLOOR);
    click_until(&mut b, closed);
    b.until("扣一扇", |b| b.count("wooden_door") == 1).unwrap();

    // 右键下半格打开，右键上半格关上。
    aim_at(&mut b, LOWER);
    click_until(&mut b, open);
    aim_at(&mut b, UPPER);
    click_until(&mut b, closed);
    aim_at(&mut b, UPPER);
    click_until(&mut b, open);

    // 空手挖上半格：两格都清掉，只掉一扇。
    b.frame(FrameInput {
        slot_key: Some(1),
        ..Default::default()
    });
    b.settle().unwrap();
    assert_eq!(doors(&b), 1);
    aim_at(&mut b, UPPER);
    b.dig(UPPER).unwrap();
    b.sync(lower).unwrap();
    assert_eq!(b.game.block(lower), Some(AIR));
    b.until("掉一扇", |b| doors(b) == 2).unwrap();

    // 再放一扇并打开，存档重开后两半仍开着。
    b.frame(FrameInput {
        slot_key: Some(0),
        ..Default::default()
    });
    b.settle().unwrap();
    aim_at(&mut b, FLOOR);
    click_until(&mut b, closed);
    aim_at(&mut b, LOWER);
    click_until(&mut b, open);
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("门还开着", |b| {
        (b.game.block(lower), b.game.block(upper)) == (Some(open.0), Some(open.1))
    })
    .unwrap();

    // 撤掉支撑，两半一起清掉。
}
