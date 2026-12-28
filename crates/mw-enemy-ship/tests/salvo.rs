//! 两门同舷炮先后装好时，按游戏时间等待、齐射或先行开火。

mod common;

use common::*;
use mw_enemy_ship::*;
use mw_gunnery::{Ammo, Caliber, TurretId, STEP_HZ};

const FIRST: TurretId = TurretId(0);
const SECOND: TurretId = TurretId(2);

/// 固定两船姿态，让第二门炮延后装填。记录首轮实际出膛的时刻和炮号。
fn first_salvo(skill: Skill, delay_ms: u64, second_ammo: Ammo) -> (u64, Vec<TurretId>) {
    let mut fight = Battle::new(
        captain(7, skill, Style::Line),
        Ship::new(1, [0.0; 3], -90.0),
        Ship::new(2, [220.0, 0.0, 0.0], -90.0),
    );
    let reload = u64::from(Caliber::Heavy.spec().reload_steps) * 1000 / u64::from(STEP_HZ);
    while fight.now_ms <= reload + 6_000 {
        let now_ms = fight.now_ms;
        fight
            .guns
            .advance_to(now_ms, &Sea, &[&fight.enemy, &fight.player]);
        let guns = fight.gun_views();
        let sight = fight.sight_at(now_ms, &guns, &[]);
        let mut orders = fight.captain.decide(&sight).unwrap();
        if now_ms <= delay_ms {
            // 模拟第二门炮的供弹延迟，或初装了不适合当前距离的弹种。
            orders
                .guns
                .retain(|o| !matches!(o, GunOrder::Load(SECOND, _)));
            if now_ms == delay_ms {
                fight.guns.load(SECOND, second_ammo).unwrap();
            }
        }
        let fired = orders.man_guns(&mut fight.guns, &fight.enemy);
        if !fired.is_empty() {
            assert_eq!(fight.captain.memory.salvo_since, None);
            return (
                now_ms - reload,
                fired.into_iter().map(|(id, _)| id).collect(),
            );
        }
        if now_ms >= reload {
            assert_eq!(fight.captain.memory.salvo_since, Some(reload));
        }
        fight.now_ms += DECIDE_MS;
    }
    panic!("第一门炮已经装好六秒，还没有开火");
}

#[test]
fn ready_guns_fire_together_as_soon_as_the_last_one_loads() {
    assert_eq!(
        first_salvo(Skill::Veteran, 2_000, Ammo::Ap),
        (2_000, vec![FIRST, SECOND])
    );
    // 另一舷的炮没有射界，不能拖延这一舷。
    assert_eq!(
        first_salvo(Skill::Veteran, 0, Ammo::Ap),
        (0, vec![FIRST, SECOND])
    );
}

#[test]
fn each_skill_has_a_deadline_for_a_late_gun() {
    for (skill, wait) in [
        (Skill::Recruit, 0),
        (Skill::Regular, 3_000),
        (Skill::Veteran, 5_000),
    ] {
        assert_eq!(first_salvo(skill, 6_000, Ammo::Ap), (wait, vec![FIRST]));
    }
}

#[test]
fn changing_ammunition_also_counts_as_waiting() {
    assert_eq!(
        first_salvo(Skill::Veteran, 0, Ammo::He),
        (5_000, vec![FIRST])
    );
}
