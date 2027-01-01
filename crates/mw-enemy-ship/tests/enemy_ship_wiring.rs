//! `mw-enemy-ship` 跨模块接线集成测试：状态机、拒收路径、换弹、粗细步长、存档续跑与远坐标。

mod common;

use common::*;
use mw_coord::{Coord, HORIZONTAL_LIMIT};
use mw_enemy_ship::*;
use mw_gunnery::{Ammo, Breech, Caliber, Event, Hull, TurretId, WorldPoint, STEP_HZ};

fn duel(seed: u64, skill: Skill, style: Style, origin: Coord, range: f64) -> Battle {
    let at = origin as f64;
    Battle::new(
        captain(seed, skill, style),
        Ship::new(1, [at, 0.0, -at], -90.0),
        Ship::new(2, [at + range, 0.0, -at], -90.0),
    )
}

fn reload_ms() -> u64 {
    u64::from(Caliber::Heavy.spec().reload_steps) * 1000 / u64::from(STEP_HZ)
}

fn step_guns(fight: &mut Battle, to_ms: u64) -> Vec<Event> {
    fight
        .guns
        .advance_to(to_ms, &Sea, &[&fight.enemy, &fight.player])
}

#[test]
fn telegraph_throttle_values() {
    let got = [
        Telegraph::Astern,
        Telegraph::Stop,
        Telegraph::Slow,
        Telegraph::Half,
        Telegraph::Full,
    ]
    .map(Telegraph::throttle);
    assert_eq!(got, [-0.5, 0.0, 0.35, 0.65, 1.0]);
}

#[test]
fn patrol_reengage_and_abandon_state_machine() {
    let mut fight = duel(11, Skill::Veteran, Style::Line, 0, 220.0);
    let views = fight.gun_views();
    let mut patrol = Sight {
        target: None,
        ..fight.sight_at(0, &views, &[])
    };
    // 无目标巡逻：有动力慢进，无动力停车。
    let orders = fight.captain.decide(&patrol).unwrap();
    assert_eq!(fight.captain.memory.phase, Phase::Patrol);
    assert_eq!((orders.telegraph, orders.rudder), (Telegraph::Slow, 0.0));
    assert!(orders.guns.is_empty());
    assert_eq!(fight.captain.due_ms(), DECIDE_MS);

    patrol.now_ms = DECIDE_MS;
    patrol.own.condition.mobility = 0.0;
    assert_eq!(
        fight.captain.decide(&patrol).unwrap().telegraph,
        Telegraph::Stop
    );

    // 首次接敌进入 Approach，递增交战计数并写入初偏差和目标速度。
    fight
        .captain
        .decide(&fight.sight_at(2 * DECIDE_MS, &views, &[]))
        .unwrap();
    let first_bias = fight.captain.memory.bias;
    assert_eq!(fight.captain.memory.engagements, 1);
    assert!(fight.captain.memory.target_velocity.is_some());
    fight.captain.memory.correction = [420.0, -180.0];
    fight.captain.memory.salvo_since = Some(2 * DECIDE_MS);

    // 丢失目标回到 Patrol，清空目标速度与齐射等待。
    patrol.now_ms = 3 * DECIDE_MS;
    patrol.own.condition.mobility = 1.0;
    fight.captain.decide(&patrol).unwrap();
    assert_eq!(fight.captain.memory.phase, Phase::Patrol);
    assert_eq!(fight.captain.memory.target_velocity, None);
    assert_eq!(fight.captain.memory.salvo_since, None);
    assert_eq!(fight.captain.memory.engagements, 1);

    // 再次接敌递增 engagements，清零旧修正量并重掷初偏差。
    fight
        .captain
        .decide(&fight.sight_at(4 * DECIDE_MS, &views, &[]))
        .unwrap();
    assert_eq!(fight.captain.memory.engagements, 2);
    assert_eq!(fight.captain.memory.correction, [0.0, 0.0]);
    assert_ne!(fight.captain.memory.bias, first_bias);

    // 提前调用即使进水达到弃船线也直接返回 None，不改动状态。
    let before = fight.captain.clone();
    let mut early = fight.sight_at(4 * DECIDE_MS + 100, &views, &[]);
    early.own.condition.flooding = 1.0;
    assert_eq!(fight.captain.decide(&early), None);
    assert_eq!(fight.captain, before);

    // 0.84 仍在 Withdraw；到达 0.85 边界立即 Abandon 并清空齐射等待。
    fight.captain.memory.salvo_since = Some(5 * DECIDE_MS);
    let mut s = fight.sight_at(5 * DECIDE_MS, &views, &[]);
    s.own.condition.flooding = 0.84;
    fight.captain.decide(&s).unwrap();
    assert_eq!(fight.captain.memory.phase, Phase::Withdraw);

    let mut sink = fight.sight_at(6 * DECIDE_MS + 123, &views, &[]);
    sink.own.condition.flooding = 0.85;
    assert_eq!(fight.captain.decide(&sink).unwrap(), Orders::default());
    assert_eq!(fight.captain.memory.phase, Phase::Abandon);
    assert_eq!(fight.captain.memory.salvo_since, None);
    assert_eq!(fight.captain.due_ms(), 7 * DECIDE_MS);
}

#[test]
fn man_guns_skips_rejected_orders_and_executes_valid_ones() {
    let mut fight = duel(3, Skill::Regular, Style::Line, 0, 220.0);
    let (ghost, first, second) = (TurretId(99), TurretId(0), TurretId(1));
    let aim = |turret, yaw, pitch| GunOrder::Aim { turret, yaw, pitch };
    let mixed = Orders {
        guns: vec![
            GunOrder::Fire(first),
            GunOrder::Unload(first),
            aim(ghost, 0, 0),
            GunOrder::Load(ghost, Ammo::Ap),
            GunOrder::Load(first, Ammo::Ap),
            aim(first, 5_000, 3_000),
        ],
        ..Orders::default()
    };
    assert!(mixed.man_guns(&mut fight.guns, &fight.enemy).is_empty());
    assert!(matches!(
        fight.guns.turret(first).unwrap().breech,
        Breech::Loading { ammo: Ammo::Ap, .. }
    ));

    step_guns(&mut fight, reload_ms() + 2_000);
    let guns = vec![
        GunOrder::Fire(second),
        GunOrder::Fire(ghost),
        GunOrder::Fire(first),
    ];
    let fired = Orders {
        guns,
        ..Orders::default()
    }
    .man_guns(&mut fight.guns, &fight.enemy);
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].0, first);
    assert_eq!(fight.guns.turret(first).unwrap().breech, Breech::Empty);
}

#[test]
fn ammo_fallback_and_unload_reload_wiring() {
    // 近距离（200 <= 280）AP 归零时回退选 HE。
    let mut close = duel(4, Skill::Veteran, Style::Line, 0, 200.0);
    let mut gun = close.gun_views()[0];
    (gun.ap, gun.he) = (0, 5);
    let sight = close.sight_at(0, std::slice::from_ref(&gun), &[]);
    let orders = close.captain.decide(&sight).unwrap();
    assert!(orders.guns.contains(&GunOrder::Load(gun.id, Ammo::He)));

    // 近距离膛内已装 HE 且有 AP 库存：先退弹再重装 AP。
    close.guns.load(gun.id, Ammo::He).unwrap();
    step_guns(&mut close, reload_ms());
    let loaded = close.gun_views()[0];
    assert_eq!(loaded.turret.breech, Breech::Loaded(Ammo::He));
    let sw = close
        .captain
        .decide(&close.sight_at(DECIDE_MS, &[loaded], &[]))
        .unwrap();
    let u = sw
        .guns
        .iter()
        .position(|o| *o == GunOrder::Unload(gun.id))
        .unwrap();
    let l = sw
        .guns
        .iter()
        .position(|o| *o == GunOrder::Load(gun.id, Ammo::Ap))
        .unwrap();
    assert!(u < l);
    assert!(sw.man_guns(&mut close.guns, &close.enemy).is_empty());
    assert!(matches!(
        close.guns.turret(gun.id).unwrap().breech,
        Breech::Loading { ammo: Ammo::Ap, .. }
    ));

    // 远距离（360 > 280）膛内已装 AP 且有 HE 库存：先退弹再重装 HE。
    let mut far = duel(4, Skill::Veteran, Style::Line, 0, 360.0);
    far.guns.load(gun.id, Ammo::Ap).unwrap();
    step_guns(&mut far, reload_ms());
    let far_orders = far
        .captain
        .decide(&far.sight_at(0, &[far.gun_views()[0]], &[]))
        .unwrap();
    assert!(far_orders.guns.contains(&GunOrder::Unload(gun.id)));
    assert!(far_orders.guns.contains(&GunOrder::Load(gun.id, Ammo::He)));
}

#[test]
fn mixed_hit_and_miss_falls_dampen_correction_and_empty_guns_stay_safe() {
    let mut fight = duel(6, Skill::Veteran, Style::Line, 0, 230.0);
    let views = fight.gun_views();
    fight.captain.decide(&fight.sight_at(0, &views, &[]));
    let f = |c, hit| Fall {
        at: WorldPoint::new(c, [0.0; 3]),
        hit,
    };
    let (miss, hit) = (f([190, 0, -25], false), f([230, 0, 0], true));
    // 空炮表 + 落点列表：安全进入 Withdraw，不产生修正量。
    let mut disarmed = fight.captain.clone();
    disarmed.decide(&fight.sight_at(DECIDE_MS, &[], &[miss]));
    assert_eq!(disarmed.memory.phase, Phase::Withdraw);
    assert_eq!(disarmed.memory.correction, [0.0, 0.0]);
    // 1 发脱靶 + 1 发命中时，修正步长为纯脱靶的一半。
    let (mut only_miss, mut both) = (fight.captain.clone(), fight.captain.clone());
    only_miss.decide(&fight.sight_at(DECIDE_MS, &views, &[miss]));
    both.decide(&fight.sight_at(DECIDE_MS, &views, &[miss, hit]));
    for axis in 0..2 {
        let ratio = both.memory.correction[axis] / only_miss.memory.correction[axis];
        assert!((ratio - 0.5).abs() < 1e-12, "axis {axis} ratio={ratio}");
    }
}

#[test]
fn fine_vs_coarse_advance_and_memory_roundtrip_determinism() {
    let run = |substep_ms: u64, clone_midway: bool| {
        let mut fight = duel(9, Skill::Veteran, Style::Line, 0, 230.0);
        let mut log = Vec::new();
        for step in 0..60 {
            if clone_midway && step == 20 {
                let c = &fight.captain;
                fight.captain = Captain {
                    seed: c.seed,
                    profile: c.profile,
                    memory: c.memory.clone(),
                };
            }
            let views = fight.gun_views();
            let sight = fight.sight_at(fight.now_ms, &views, &[]);
            if let Some(orders) = fight.captain.decide(&sight) {
                fight.shots += orders.man_guns(&mut fight.guns, &fight.enemy).len() as u32;
                fight.orders = orders;
            }
            let target_ms = fight.now_ms + DECIDE_MS;
            while fight.now_ms < target_ms {
                let now = (fight.now_ms + substep_ms).min(target_ms);
                fight.now_ms = now;
                let tid = fight.player.id();
                fight.hits += step_guns(&mut fight, now)
                    .into_iter()
                    .filter(|e| matches!(e, Event::Hit { hull, .. } if *hull == tid))
                    .count() as u32;
            }
            log.push((fight.orders.clone(), fight.shots, fight.hits));
        }
        (log, fight.captain.memory)
    };
    let coarse = run(DECIDE_MS, false);
    assert_eq!(coarse, run(50, false));
    assert_eq!(coarse, run(DECIDE_MS, true));
}

#[test]
fn far_coord_withdraw_and_mixed_fall_translation_invariant() {
    let decide = |o: Coord| {
        let mut fight = duel(13, Skill::Veteran, Style::Skirmisher, o, 220.0);
        fight.enemy.at = [o as f64 + 0.25, 0.0, -(o as f64) - 0.125];
        fight.condition.flooding = 0.4;
        let views = fight.gun_views();
        let f = |c, s, hit| Fall {
            at: WorldPoint::new(c, s),
            hit,
        };
        let falls = [
            f([o + 195, 0, -o - 18], [0.15, 0.0, 0.22], false),
            f([o + 220, 0, -o], [0.05, 0.0, 0.05], true),
        ];
        let orders = fight
            .captain
            .decide(&fight.sight_at(0, &views, &falls))
            .unwrap();
        assert_eq!(fight.captain.memory.phase, Phase::Withdraw);
        (orders, fight.captain.memory)
    };
    let near = decide(0);
    for far in [HORIZONTAL_LIMIT - 512, -HORIZONTAL_LIMIT + 512] {
        assert_eq!(near, decide(far));
    }
}
