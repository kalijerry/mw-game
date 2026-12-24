//! 大环上的东西不丢不多：够不着取不出来，剪断电缆就停，熔炉照烧，
//! 背包满时机器里的东西留在环上。
use super::clicks_ring::{go, stay, step};
use super::ring_works::{swap, PLANKS};
use crate::{creative, view, world, World};
use mw_net_glue::{Stepper, Window};
use mw_network::authority::Scene;
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, AIR};

const COAL: u32 = 12;

/// 在出生点上空放一座大环，返回编号。
fn raise(b: &Stepper) -> u32 {
    let at = b.at(0, 0, 0);
    let feet = [at.x as f64, at.y as f64, at.z as f64];
    b.net
        .stage(move |s: &mut Scene<'_>| s.ring(feet).unwrap())
        .unwrap()
}

#[test]
fn a_chest_on_the_ring_is_out_of_reach_from_the_ground() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    let ring = raise(&b);
    let home = b
        .net
        .stage(move |s: &mut Scene<'_>| {
            let home = s.put_on_ring(ring, [6, 0, 20], "chest").unwrap();
            s.fill(home, 0, "plank", PLANKS).unwrap();
            home
        })
        .unwrap();
    let op = SlotOp {
        region: Region::Machine,
        kind: KIND_QUICK,
        slot: 0,
        slot2: 0,
        button: 0,
        count: 1,
    };
    let _ = b.slots(Window::Container(home), &[op]);
    b.beats(20).unwrap();
    let left = b
        .net
        .stage(move |s: &mut Scene<'_>| s.count(home, "plank").unwrap())
        .unwrap();
    assert_eq!((left, b.count("plank")), (PLANKS, 0));
}

#[test]
fn cutting_the_cable_on_the_ring_stops_the_crusher() {
    let World { bench: b, _tmp, .. } = world(2026);
    let ring = raise(&b);
    let crusher = b
        .net
        .stage(move |s: &mut Scene<'_>| {
            let engine = s.put_on_ring(ring, [3, 0, 20], "generator").unwrap();
            s.put_on_ring(ring, [3, 1, 20], "cable_t1").unwrap();
            let crusher = s.put_on_ring(ring, [3, 2, 20], "crusher").unwrap();
            s.feed(crusher, "coal", COAL).unwrap();
            s.fuel(engine, "coal", 4).unwrap();
            crusher
        })
        .unwrap();
    let made = move |b: &Stepper| {
        b.net
            .stage(move |s: &mut Scene<'_>| {
                let [x, y, z] = crusher;
                let shop = &mut s.factory().unwrap().industry;
                let dust = shop.items().id("powder_coal").unwrap().0;
                shop.read_machine(BlockPos::new(x, y, z), |unit| unit.output.count(dust))
                    .expect("粉碎机还在")
            })
            .unwrap()
    };
    let mut b = b;
    b.beats(60).unwrap();
    assert!(made(&b) > 0, "电从电缆送到了");
    b.net
        .stage(move |s: &mut Scene<'_>| {
            s.put_on_ring(ring, [3, 1, 20], "stone").unwrap();
        })
        .unwrap();
    // 断电前缓冲里剩的做完，之后一点不再增加。
    b.beats(60).unwrap();
    let stopped = made(&b);
    assert!(stopped < COAL, "料还没做完：{stopped}");
    b.beats(100).unwrap();
    assert_eq!(made(&b), stopped, "隔着石头没有电");
}

/// 走到环上，低头看身前一格。
pub(super) fn aboard() -> World {
    let mut w = world(2026);
    let b = &mut w.bench;
    creative(b);
    b.net.server_command("/ring".into());
    go(b);
    look_down(b, -1.0);
    w
}

pub(super) fn look_down(b: &mut Stepper, pitch: f32) {
    for _ in 0..15 {
        let off = b.game.deck_pose().unwrap().pitch - pitch;
        let look = FrameInput {
            mouse_delta: glam::Vec2::new(0.0, off * 200.0),
            ..Default::default()
        };
        step(b, look);
    }
}

pub(super) fn hold() -> FrameInput {
    FrameInput {
        attack_held: true,
        ..Default::default()
    }
}

#[test]
fn a_furnace_on_the_ring_keeps_cooking() {
    let World {
        bench: mut b,
        _tmp,
        dir,
    } = world(2026);
    let ring = raise(&b);
    let home = b
        .net
        .stage(move |s: &mut Scene<'_>| {
            let home = s.put_on_ring(ring, [6, 0, 20], "furnace").unwrap();
            s.fill(home, 0, "cobble", 3).unwrap();
            s.fill(home, 2, "plank", 10).unwrap();
            home
        })
        .unwrap();
    b.beats(700).unwrap();
    // 存盘时熔炉补算到当下；重开读出来就是烧过的。
    b.close(&dir).unwrap();
    let b = Stepper::open(&dir, view()).unwrap();
    let held = b
        .net
        .stage(move |s: &mut Scene<'_>| {
            ["stone", "cobble", "plank"].map(|k| s.count(home, k).unwrap())
        })
        .unwrap();
    let [stone, cobble, plank] = held;
    assert_eq!((stone, cobble), (3, 0), "[石头, 圆石]");
    assert!(plank < 10, "烧掉了燃料");
}

/// 把背包每一格都塞满石头。
fn stuff_bag(b: &mut Stepper) {
    let n = b.net.replies.len();
    b.command("/gamemode survival".into(), |b| b.net.replies.len() > n)
        .unwrap();
    b.mode = mw_play::Mode::Survival;
    while b.inv.inv.slots().iter().any(Option::is_none) {
        let had = b.count("stone");
        b.command("/give stone 64".into(), |b| b.count("stone") == had + 64)
            .unwrap();
    }
}

#[test]
fn a_full_bag_leaves_the_machine_contents_on_the_ring() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    // 先塞满再上环：人随环转到顶上会掉下去，机器慢的时候在环上塞就来不及挖了。
    creative(&mut b);
    stuff_bag(&mut b);
    b.net.server_command("/ring".into());
    go(&mut b);
    look_down(&mut b, -1.0);
    let key = b.game.on_space().unwrap().0;
    let (home, _) = swap(&mut b, "crusher");
    b.net
        .stage(move |s: &mut Scene<'_>| s.feed(home, "coal", COAL).unwrap())
        .unwrap();
    b.beats(5).unwrap();
    let cell = b.game.space_aim().unwrap().cell;
    let cell = BlockPos::new(cell[0], cell[1], cell[2]);
    let gone = (0..400).any(|_| {
        step(&mut b, hold());
        b.game.space_block(key, cell) == Some(AIR)
    });
    assert!(gone, "没有挖掉");
    // 退出循环时只看到了客户端预测，等服务端确认且掉落同步后再断言。
    let settled = (0..100).any(|_| {
        if b.net.pending.is_empty() && b.net.chest_wait == 0 {
            return true;
        }
        step(&mut b, FrameInput::default());
        false
    });
    assert!(settled, "挖掘命令没回话：{:?}", b.net.told);
    b.settle().unwrap();
    assert_eq!(
        b.game.space_block(key, cell),
        Some(AIR),
        "服务端没认挖掉：{:?}",
        b.net.told
    );
    let coal = b.items.id("coal").unwrap().0;
    let coal_sum = |b: &Stepper| {
        b.game
            .loose_items()
            .filter(|d| d.item == coal)
            .map(|d| d.count)
            .sum::<u32>()
    };
    let arrived = (0..100).any(|_| {
        if coal_sum(&b) >= COAL {
            return true;
        }
        step(&mut b, FrameInput::default());
        false
    });
    assert!(arrived, "没等到煤掉出来：{:?}", b.net.told);
    let lying = |b: &Stepper| {
        let all: Vec<_> = b.game.loose_items().filter(|d| d.item == coal).collect();
        assert_eq!(all.iter().map(|d| d.count).sum::<u32>(), COAL, "{all:?}");
        (
            glam::DVec3::from(all[0].pos).as_vec3(),
            b.game.player().body.pos,
        )
    };
    let (first, me) = lying(&b);
    assert_eq!(b.count("coal"), 0);
    stay(&mut b, 30);
    let (later, moved) = lying(&b);
    assert!(first.distance(me.as_vec3()) < 20.0, "{first} {me}");
    assert!(first.distance(later) > 1.0, "没跟着环转：{first} {later}");
    assert!(later.distance(moved.as_vec3()) < 20.0, "{later} {moved}");
}

/// 没存过盘就拆环，烧到一半的熔炉里的东西也照当下的样子还来。
#[test]
fn clearing_the_ring_gives_back_what_the_furnace_has_cooked() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    creative(&mut b);
    let ring = raise(&b);
    b.net
        .stage(move |s: &mut Scene<'_>| {
            let home = s.put_on_ring(ring, [6, 0, 20], "furnace").unwrap();
            s.fill(home, 0, "cobble", 3).unwrap();
            s.fill(home, 2, "plank", 10).unwrap();
        })
        .unwrap();
    b.beats(700).unwrap();
    let had = ["stone", "cobble", "plank"].map(|k| b.count(k));
    b.net.server_command("/ring clear".into());
    b.beats(200).unwrap();
    let now = ["stone", "cobble", "plank"].map(|k| b.count(k));
    let got: [u32; 3] = std::array::from_fn(|i| now[i] - had[i]);
    assert_eq!((got[0], got[1]), (3, 0), "[石头, 圆石, 木板] {got:?}");
    assert!((1..10).contains(&got[2]), "{got:?}");
}
