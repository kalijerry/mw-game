//! 从 `tests` 拆出：`save_and_open_round_trip_and_legacy_import`、`unreadable_current_state_starts_empty_with_a_note`、`ground_hill` 等。

use super::*;

#[test]
fn save_and_open_round_trip_and_legacy_import() {
    let mut host = open_empty(1);
    host.strike(0, 5, &at(3_000, 4_000), Some(WOODEN_SWORD));
    let bytes = host.save();
    assert!(is_current_layout(&bytes));
    let (back, note) = CombatHost::open(1, 0, Some(&bytes), &Book(vec![])).unwrap();
    assert!(note.is_none());
    assert_eq!(back.view(), host.view());
    assert_eq!(back.save(), bytes);

    // 旧布局：编号 11 在台账里是敌怪，12 不在台账，13 是别的种类。
    let mut w = mw_runtime::Writer::new();
    w.u32(1).u64(7).u64(35_000).u32(3);
    for id in [11u64, 12, 13] {
        w.u64(id).u32(4).u32(10).u32(0).u64(900).u8(0);
    }
    let book = Book(vec![
        (
            11,
            ActorInfo {
                is_mob: true,
                pos_mm: [1_500, 6_000, -2_500],
            },
        ),
        (
            13,
            ActorInfo {
                is_mob: false,
                pos_mm: [0; 3],
            },
        ),
    ]);
    let (old, _) = CombatHost::open(1, 0, Some(&w.finish()), &book).unwrap();
    assert_eq!(old.view().enemies.len(), 1);
    let mob = &old.view().enemies[&11];
    assert_eq!(
        (mob.pos, mob.fighter.hp, mob.last_attack_ms),
        ([1, 6, -3], 4, 900)
    );
    assert_eq!(
        (old.view().spawn_counter, old.view().last_spawn_ms),
        (7, 35_000)
    );
    assert!(old.view().regen_on_hit);
}

#[test]
fn unreadable_current_state_starts_empty_with_a_note() {
    let mut w = mw_runtime::Writer::new();
    w.u32(3).bytes(&[0xff, 0xff]);
    let (host, note) = CombatHost::open(1, 0, Some(&w.finish()), &Book(vec![])).unwrap();
    assert!(note.is_some());
    assert!(host.view().enemies.is_empty());
    assert!(CombatHost::open(1, 0, Some(&[9, 0, 0, 0]), &Book(vec![])).is_err());
}

impl Ground for Hill {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell::whole(p[1] < 20 && !(8..=10).contains(&p[1]), false))
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

#[test]
fn spawn_never_picks_a_cavity_under_the_surface() {
    let host = open_empty(9);
    // 玩家在山脚，往下找落点会先碰到洞腔；头顶封着岩石，不能刷。
    assert!(host.plan_spawn(5_000, 0, [0.5, 5.0, 0.5], &Hill).is_none());
    // 同样的暗处换成露天地表则能刷。
    assert!(host
        .plan_spawn(5_000, 0, [0.5, 5.0, 0.5], &Flat { light: 0 })
        .is_some());
}

#[test]
fn night_darkens_the_open_sky_for_spawning() {
    assert_eq!(sky_penalty(0, false), 0);
    assert_eq!(sky_penalty(0, true), NIGHT_SKY_PENALTY);
    assert_eq!(sky_penalty(15, true), 15, "更暗的天气不被夜间值冲淡");
    // 满天光扣完夜间值后，应落在刷怪亮度上限以内。
    assert!(mw_combat::can_spawn_hostile(15 - sky_penalty(0, true)));
    assert!(!mw_combat::can_spawn_hostile(15 - sky_penalty(0, false)));
}
