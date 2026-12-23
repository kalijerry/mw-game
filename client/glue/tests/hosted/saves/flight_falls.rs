//! 坠落伤害按落差算；有飞行许可时落地无伤，熔岩、弹跳垫和谐盾护符照常。
use super::hunger::catch_up;
use crate::{world, World};
use glam::DVec3;
use mw_net_glue::{Stepper, Window};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;
use mw_vitals::{fall_damage, VitalsConfig};
use mw_world::AIR;
use std::time::Duration;

/// 按真实时间走一帧。服务端按墙钟判移动速度，下落时不能快进。
pub(super) fn paced(b: &mut Stepper, input: FrameInput) {
    b.frame(input);
    b.net.tick().unwrap();
    std::thread::sleep(Duration::from_millis(48));
}

/// 相对出生点的脚底坐标。
fn point(b: &Stepper, rel: [f64; 3]) -> DVec3 {
    let o = b.at(0, 0, 0);
    DVec3::new(o.x as f64, o.y as f64, o.z as f64) + DVec3::from_array(rel)
}

/// 传送到相对出生点的一点，返回绝对高度。
pub(super) fn tp(b: &mut Stepper, rel: [f64; 3]) -> f64 {
    let to = point(b, rel);
    b.command(format!("/tp {} {} {}", to.x, to.y, to.z), |b| {
        b.game.player().body.pos.distance(to) < 1.5
    })
    .unwrap();
    to.y
}

/// 走到离地又落地，返回 (落地高度, 损失生命)。`forward` 时离地前一直往前走。
fn settle_fall(b: &mut Stepper, forward: bool) -> (f64, u32) {
    let before = b.game.vitals_view().health;
    let walk = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut air, mut landed) = (false, false);
    for _ in 0..200 {
        paced(
            b,
            if forward && !air {
                walk
            } else {
                Default::default()
            },
        );
        if !b.game.player().body.on_ground {
            air = true;
        } else if air {
            landed = true;
            break;
        }
    }
    assert!(air && landed, "应经历离地并实际落地");
    let at = b.game.player().body.pos.y;
    for _ in 0..10 {
        paced(b, Default::default());
    }
    catch_up(b);
    (at, before - b.game.vitals_view().health)
}

/// 从高度 `apex` 落到 `landed` 按规则该扣多少。
fn formula(apex: f64, landed: f64) -> u32 {
    let cfg = VitalsConfig::default();
    let fell = (apex - landed) as f32;
    assert!(fell > cfg.safe_fall + 1.0, "落下的高度 {fell}");
    (fell - cfg.safe_fall).ceil() as u32
}

/// 清出 z 从 -2 到 0、到 `top` 高的空气柱。
fn clear(b: &mut Stepper, top: i32) {
    for dz in -2..=0 {
        for dy in 0..=top {
            let at = b.at(0, dy, dz);
            if b.game.block(at).is_some_and(|x| x != AIR) {
                b.set([0, dy, dz], "base:air").unwrap();
            }
        }
    }
}

fn fly(b: &mut Stepper, on: bool) {
    let seen = b.net.replies.len();
    let line = format!("/fly {}", if on { "on" } else { "off" });
    b.command(line, |b| b.net.replies.len() > seen).unwrap();
    b.game.allow_flight(on);
}

/// 补满生命，再走一段游戏时间过掉受击保护。
fn recover(b: &mut Stepper) {
    b.command("/heal".into(), |b| b.game.vitals_view().health == 20)
        .unwrap();
    b.beats(40).unwrap();
}

#[test]
fn falling_damage_is_the_fixed_formula_of_the_drop_height() {
    let mut w = world(2026);
    let b = &mut w.bench;
    clear(b, 11);
    let apex = tp(b, [0.5, 9.5, 0.5]);
    let (landed, loss) = settle_fall(b, false);
    assert_eq!(loss, formula(apex, landed));
}

#[test]
fn flight_permission_skips_fall_damage_and_keeps_other_rules() {
    let mut w = world(2026);
    let b = &mut w.bench;
    clear(b, 12);
    let apex = tp(b, [0.5, 9.5, 0.5]);
    let (landed, plain) = settle_fall(b, false);
    assert_eq!(plain, formula(apex, landed));

    // 有许可，空中停飞后落下。
    recover(b);
    fly(b, true);
    assert!(b.game.set_flying(true));
    tp(b, [0.5, 9.5, 0.5]);
    assert!(b.game.flying() && !b.game.player().body.on_ground);
    assert!(b.game.set_flying(false) && b.game.player().body.can_fly);
    assert_eq!(settle_fall(b, false).1, 0);

    // 有许可，从未起飞直接走下高台。
    b.set([0, 9, 0], "base:stone").unwrap();
    tp(b, [0.5, 10.0, 0.5]);
    b.game.player_mut().look.yaw = 0.0;
    for _ in 0..10 {
        paced(b, Default::default());
    }
    assert!(b.game.player().body.on_ground && !b.game.flying());
    assert_eq!(settle_fall(b, true).1, 0);

    // 撤销许可后恢复原伤害。
    b.set([0, 9, 0], "base:air").unwrap();
    fly(b, false);
    recover(b);
    let apex = tp(b, [0.5, 9.5, 0.5]);
    let (landed, revoked) = settle_fall(b, false);
    assert_eq!(revoked, formula(apex, landed));
    assert_eq!(revoked, plain);

    // 有许可时熔岩与弹跳垫照常。
    recover(b);
    fly(b, true);
    b.set([0, 0, 0], "base:lava").unwrap();
    b.beats(30).unwrap();
    catch_up(b);
    assert!(b.game.vitals_view().health < 20, "熔岩仍应扣血");
    b.set([0, 0, 0], "base:bounce_pad").unwrap();
    recover(b);
    tp(b, [0.5, 10.5, 0.5]);
    let bounced = (0..100).any(|_| {
        paced(b, Default::default());
        b.game.player().body.vel.y > 0.0
    });
    assert!(bounced, "有飞行许可时弹跳垫仍应弹起玩家");
}

#[test]
fn flight_permission_skips_a_lethal_fall_and_the_shield_still_absorbs() {
    let World { bench, dir, _tmp } = world(2026);
    bench.close(&dir).unwrap();
    let tall = StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..Default::default()
    };
    let mut b = Stepper::open(&dir, tall).unwrap();
    clear(&mut b, 28);
    fly(&mut b, true);
    let apex = tp(&mut b, [0.5, 26.0, 0.5]);
    let (landed, loss) = settle_fall(&mut b, false);
    let cfg = VitalsConfig::default();
    assert!(fall_damage(&cfg, (apex - landed) as f32) >= 20);
    assert!(loss == 0 && !b.game.vitals_view().dead);
    fly(&mut b, false);

    b.hold("charm_shield", 1).unwrap();
    let charm = b.items.id("charm_shield").unwrap();
    let from = (0..9)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == charm))
        .expect("在快捷栏里");
    let click = |region, slot| SlotOp {
        region,
        kind: KIND_CLICK,
        slot,
        slot2: 0,
        button: 0,
        count: 0,
    };
    let ops = [
        click(Region::Player, from as u16),
        click(Region::Trinket, 5),
    ];
    b.slots(Window::Inventory, &ops).unwrap();
    b.until("护符戴上", |b| b.inv.loadout(&b.items).shielded())
        .unwrap();
    // 护盾容量 20：先挨 15 全吸收，紧接着挨 8 只透过 3。两次之间不推进游戏时间。
    let apex = tp(&mut b, [0.5, 17.5, 0.5]);
    let (landed, loss) = settle_fall(&mut b, false);
    assert_eq!((formula(apex, landed), loss), (15, 0));
    let apex = tp(&mut b, [0.5, 10.5, 0.5]);
    let (landed, loss) = settle_fall(&mut b, false);
    assert_eq!((formula(apex, landed), loss), (8, 3));
}
