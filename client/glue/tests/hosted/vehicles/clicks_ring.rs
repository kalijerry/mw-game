//! 从输入开始：上大环、在环上走、挖一格再放一块、重开。
use crate::{creative, view, world, World};
use mw_net_glue::Stepper;
use mw_player::{FrameInput, MoveInput};
use mw_world::{coord, BlockPos, AIR};

/// 走一帧、服务端走一拍。环按服务端时间转、客户端按实际时间估，所以照实际快慢推进。
pub(super) fn step(b: &mut Stepper, input: FrameInput) {
    b.frame(input);
    b.net.tick().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(48));
}

fn run(b: &mut Stepper, input: FrameInput, what: &str, done: impl Fn(&Stepper) -> bool) {
    for _ in 0..400 {
        if done(b) {
            return;
        }
        step(b, input);
    }
    panic!("{what}: {:?}", b.game.deck_pose());
}

pub(super) fn stay(b: &mut Stepper, steps: usize) {
    for _ in 0..steps {
        step(b, FrameInput::default());
    }
}

/// `/ring go` 在联机里发的就是这一句。
///
/// 主世界的重力还在：环带着人升到顶上时两边抵消，人会掉下去（新旧单机一样）。下面环上的
/// 步骤都要赶在那之前做完，大约传送后 14 秒。
pub(super) fn go(b: &mut Stepper) {
    run(b, FrameInput::default(), "看到大环", |b| {
        b.game.ring_landing().is_some()
    });
    let at = b.game.ring_landing().unwrap();
    b.net
        .server_command(format!("/tp {} {} {}", at.x, at.y, at.z));
    run(b, FrameInput::default(), "上环", |b| {
        b.game.deck_pose().is_some()
    });
    // 落到环面上站稳。环越往上转，主世界的重力越往旁边拉，丢下的东西会滑，所以不多等。
    stay(b, 40);
}

fn on_ring(b: &Stepper) -> [f32; 3] {
    b.game.deck_pose().expect("掉下环了").feet
}

#[test]
fn a_player_boards_the_ring_and_walks_without_being_pulled_back() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    creative(&mut b);
    b.net.server_command("/ring".into());
    go(&mut b);

    // 站着不动不被拉回：环上的位置不变。
    let still = on_ring(&b);
    stay(&mut b, 30);
    let now = on_ring(&b);
    assert!((now[0] - still[0]).abs() < 0.5, "{still:?} {now:?}");

    // 走一段。
    let walk = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..Default::default()
        },
        ..Default::default()
    };
    for _ in 0..20 {
        step(&mut b, walk);
    }
    stay(&mut b, 15);
    let walked = on_ring(&b);
    let far = (walked[0] - now[0]).hypot(walked[2] - now[2]);
    assert!(far > 2.0 && far < 10.0, "{now:?} {walked:?}");
}

#[test]
fn a_survival_player_boards_the_ring_and_stands_steady() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    b.net.server_command("/ring".into());
    go(&mut b);

    // 生存模式上环后几秒内应跟上环面并站稳，不再相对环面往后打滑。
    let still = on_ring(&b);
    stay(&mut b, 30);
    let now = on_ring(&b);
    assert!(
        (now[0] - still[0]).abs() < 0.5 && (now[2] - still[2]).abs() < 0.5,
        "survival slipped: still={still:?} now={now:?}"
    );
    stay(&mut b, 20);
    let later = on_ring(&b);
    assert!(
        (later[0] - now[0]).abs() < 0.5 && (later[2] - now[2]).abs() < 0.5,
        "survival slipped later: now={now:?} later={later:?}"
    );
}

#[test]
fn a_cell_dug_and_placed_on_the_ring_is_still_there_after_reopening() {
    let World {
        bench: mut b,
        _tmp,
        dir,
    } = world(2026);
    creative(&mut b);
    b.hold("stone", 1).unwrap();
    b.net.server_command("/ring".into());
    go(&mut b);
    let [x, y, z] = on_ring(&b).map(|v| v.floor() as i32);

    // 低头挖身前一格。
    for _ in 0..15 {
        let off = b.game.deck_pose().unwrap().pitch + 1.0;
        let input = FrameInput {
            mouse_delta: glam::Vec2::new(0.0, off * 200.0),
            ..Default::default()
        };
        step(&mut b, input);
    }
    let space = b.game.on_space().expect("站在环上").0;
    // 脚边一圈格子。
    let around = |b: &Stepper| {
        let mut out = Vec::new();
        for dx in -5..=5 {
            for dy in -2..=1 {
                for dz in -5..=5 {
                    let at = BlockPos::new(coord(x + dx), coord(y + dy), coord(z + dz));
                    out.push((at, b.game.space_block(space, at).unwrap_or(AIR)));
                }
            }
        }
        out
    };
    let before = around(&b);
    let dig = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    step(&mut b, dig);
    stay(&mut b, 15);
    let after = around(&b);
    let holes: Vec<_> = before
        .iter()
        .zip(&after)
        .filter(|(a, z)| a.1 != z.1)
        .collect();
    assert_eq!(holes.len(), 1, "{holes:?}");
    let at = holes[0].0 .0;
    assert_eq!(holes[0].1 .1, AIR);

    // 照着原处放一块石头。
    let stone = b.block_id("base:stone");
    let place = FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    };
    let cell = |b: &Stepper| b.game.space_block(space, at);
    // 挖掉的方块刚没时客户端可能还在冷却，没放上就隔几步再点。
    for n in 0..60 {
        if cell(&b) == Some(stone) {
            break;
        }
        step(
            &mut b,
            if n % 12 == 0 {
                place
            } else {
                Default::default()
            },
        );
    }
    stay(&mut b, 10);
    assert_eq!(cell(&b), Some(stone), "{:?}", b.net.told);

    // 重开前回到出生点。从环上直接 `/tp` 回地面眼下被拒（#3749），走死亡重生。
    let n = b.net.replies.len();
    b.command("/kill".into(), |b| b.net.replies.len() > n)
        .unwrap();
    run(&mut b, FrameInput::default(), "死亡", |b| {
        b.game.vitals_view().dead
    });
    assert!(b.game.request_remote_respawn());
    run(&mut b, FrameInput::default(), "重生在地面", |b| {
        !b.game.vitals_view().dead && b.game.deck_pose().is_none() && b.game.remote_ready()
    });
    stay(&mut b, 20);
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    run(
        &mut b,
        FrameInput::default(),
        "重开后改动还在",
        |b| b.game.space_block(space, at) == Some(stone),
    );
}

/// 环上丢出的东西记在环里：跟着环转，一直在丢它的人身边。
#[test]
fn a_stack_thrown_on_the_ring_stays_beside_the_player_as_the_ring_turns() {
    let World {
        bench: mut b, _tmp, ..
    } = world(2026);
    creative(&mut b);
    b.hold("dirt", 4).unwrap();
    b.net.server_command("/ring".into());
    go(&mut b);
    let dirt = b.items.id("dirt").unwrap().0;
    let slot = b.inv.selected as u8;
    crate::survival::throws::throw(&mut b, slot, 1).unwrap();
    // 服务端答应以后过几拍才看得到地上的东西。
    stay(&mut b, 40);
    // 记在主世界里的话，这几十帧里环早就转走上百格，东西也掉下去了。
    let me = b.game.player().body.pos;
    let off: Vec<_> = b
        .game
        .loose_items()
        .filter(|d| d.item == dirt)
        .map(|d| (glam::DVec3::from_array(d.pos) - me).length())
        .collect();
    assert!(matches!(off[..], [d] if d < 15.0), "{off:?}");
}
