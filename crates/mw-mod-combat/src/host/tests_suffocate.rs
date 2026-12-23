//! 敌怪窒息规则、步长确定性、边界方块排除、贴墙追击防穿墙与敌怪攻击击退测试。

use super::tests::{at, open_empty, Flat};
use super::*;
use mw_runtime::{coord, ActorPose, Coord};
use std::collections::BTreeSet;

/// 指定方块集合会致窒息的地面（模拟实心不透明 vs 玻璃/树叶/半砖/水/未加载）。
struct SuffocateMap {
    /// `(cell, solid, liquid, top_mm, suffocates)`。
    blocks: Vec<([Coord; 3], bool, bool, i32, bool)>,
    unloaded: Vec<[Coord; 3]>,
}

impl SuffocateMap {
    fn flat_with_head_block(solid: bool, liquid: bool, top_mm: i32, suffocates: bool) -> Self {
        Self {
            blocks: vec![([0, 6, 0], solid, liquid, top_mm, suffocates)],
            unloaded: Vec::new(),
        }
    }
}

impl Ground for SuffocateMap {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        if self.unloaded.contains(&p) {
            return None;
        }
        if let Some(&(_, solid, liquid, top_mm, _)) = self.blocks.iter().find(|b| b.0 == p) {
            return Some(Cell {
                solid,
                liquid,
                top_mm,
            });
        }
        Some(Cell::whole(p[1] < 5, false))
    }

    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }

    fn suffocates(&self, p: [Coord; 3]) -> bool {
        if self.unloaded.contains(&p) {
            return false;
        }
        self.blocks.iter().find(|b| b.0 == p).is_some_and(|b| b.4)
    }
}

/// 1 格厚的薄墙在 x = 4, y = 5..=8，地面在 y < 5。
struct ThinWallX4;

impl Ground for ThinWallX4 {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        let solid = p[1] < 5 || (p[0] == 4 && (5..=8).contains(&p[1]));
        Some(Cell::whole(solid, false))
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

#[test]
fn suffocation_damages_every_500ms_and_kills_with_drops() {
    let g = SuffocateMap::flat_with_head_block(true, false, 1_000, true);
    let mut host = open_empty(1);
    let pose = at(500, 500);
    // 刚进入方块立刻扣 1 点血（预置一个 500 ms 间隔，与玩家体征一致）。
    let first = host.step_suffocation(50, 50, &[(1, pose)], &g);
    assert_eq!(first, vec![SuffocationOutcome::Hurt { id: 1 }]);
    assert_eq!(host.view().enemies[&1].fighter.hp, BASE_MOB_HP - 1);

    // 450 ms 时仍未满第二个 500 ms 间隔，不扣血；500 ms 时扣第二点。
    assert!(host.step_suffocation(450, 400, &[(1, pose)], &g).is_empty());
    let second = host.step_suffocation(500, 50, &[(1, pose)], &g);
    assert_eq!(second, vec![SuffocationOutcome::Hurt { id: 1 }]);
    assert_eq!(host.view().enemies[&1].fighter.hp, BASE_MOB_HP - 2);

    // 剩余 8 点血在 8 * 500 = 4000 ms（t = 4500 ms）时刚好窒息致死并掉骨头。
    let mut killed = None;
    for step in 11..=90u64 {
        let out = host.step_suffocation(step * 50, 50, &[(1, pose)], &g);
        if let Some(SuffocationOutcome::Killed { .. }) = out.first() {
            killed = Some((step * 50, out[0]));
            break;
        }
    }
    let (at_ms, outcome) = killed.expect("10 血敌怪应在 4500 ms 窒息死亡");
    assert_eq!(at_ms, 4_500);
    assert_eq!(
        outcome,
        SuffocationOutcome::Killed {
            id: 1,
            pose,
            loot: 1,
            powder: 0,
            affixes: 0,
        }
    );
    assert!(!host.view().enemies.contains_key(&1));
}

#[test]
fn suffocation_is_deterministic_across_step_sizes() {
    let g = SuffocateMap::flat_with_head_block(true, false, 1_000, true);
    let pose = at(500, 500);
    let run = |dt: u64, total: u64| {
        let mut host = open_empty(7);
        let mut now = 0;
        let mut died = false;
        while now < total {
            let step = dt.min(total - now);
            now += step;
            for ev in host.step_suffocation(now, step, &[(1, pose)], &g) {
                if matches!(ev, SuffocationOutcome::Killed { .. }) {
                    died = true;
                }
            }
            if died {
                break;
            }
        }
        let hp = host.view().enemies.get(&1).map_or(0, |e| e.fighter.hp);
        (hp, died)
    };
    // 在公共时刻 2000 ms（1 + 4 = 5 次扣血 -> 剩 5 血）三种步长完全一致。
    for dt in [50, 250, 500, 1_000] {
        assert_eq!(run(dt, 2_000), (5, false), "dt={dt} @ 2000ms");
    }
    // 在 5000 ms 时全部死亡。
    for dt in [50, 250, 500, 1_000] {
        assert_eq!(run(dt, 5_000), (0, true), "dt={dt} @ 5000ms");
    }
}

#[test]
fn transparent_slab_water_unloaded_and_flush_wall_never_suffocate() {
    let pose = at(500, 500);
    // 玻璃/树叶（solid=true 但 suffocates=false）、单层半砖（top_mm=500, suffocates=false）、水、空气。
    for g in [
        SuffocateMap::flat_with_head_block(true, false, 1_000, false),
        SuffocateMap::flat_with_head_block(true, false, 500, false),
        SuffocateMap::flat_with_head_block(false, true, 1_000, false),
        SuffocateMap::flat_with_head_block(false, false, 0, false),
    ] {
        let mut host = open_empty(1);
        assert!(host
            .step_suffocation(1_000, 1_000, &[(1, pose)], &g)
            .is_empty());
        assert!(host.view().enemies.is_empty());
    }
    // 未加载区块不触发窒息。
    let unloaded = SuffocateMap {
        blocks: Vec::new(),
        unloaded: vec![[0, 6, 0]],
    };
    let mut host = open_empty(1);
    assert!(host
        .step_suffocation(1_000, 1_000, &[(1, pose)], &unloaded)
        .is_empty());
    // 紧贴墙面站立（x = 3650，墙在 x = 4）不窒息。
    let mut host = open_empty(1);
    let flush = at(3_650, 500);
    assert!(host
        .step_suffocation(1_000, 1_000, &[(1, flush)], &ThinWallX4)
        .is_empty());
}

#[test]
fn suffocation_bypasses_melee_invuln_and_resets_on_exit_and_forks_cleanly() {
    let g = SuffocateMap::flat_with_head_block(true, false, 1_000, true);
    let mut host = open_empty(1);
    let pose = at(500, 500);
    // 刚挨了近战挥击进入 400 ms 无敌帧，仍应正常窒息扣血。
    let (s, _) = host.melee_strike(100, 1, &pose, Some(WOODEN_SWORD), [0, 5_000, 500], false);
    assert_eq!(s, Strike::Hit);
    let hp_after_melee = host.view().enemies[&1].fighter.hp;
    let out = host.step_suffocation(150, 50, &[(1, pose)], &g);
    assert_eq!(out, vec![SuffocationOutcome::Hurt { id: 1 }]);
    assert_eq!(host.view().enemies[&1].fighter.hp, hp_after_melee - 1);

    // fork 完整复制窒息计时，副本与原宿主独立推进得到相同结果。
    let mut forked = host.fork();
    assert_eq!(
        host.step_suffocation(600, 450, &[(1, pose)], &g),
        forked.step_suffocation(600, 450, &[(1, pose)], &g)
    );

    // 离开实心方块后计时复位，再回来立刻扣血。
    let clear = Flat { light: 0 };
    assert!(host
        .step_suffocation(650, 50, &[(1, pose)], &clear)
        .is_empty());
    let back = host.step_suffocation(700, 50, &[(1, pose)], &g);
    assert_eq!(back, vec![SuffocationOutcome::Hurt { id: 1 }]);

    // sync_gone 清理已离场生物的窒息计时。
    host.sync_gone(750, &BTreeSet::new());
    assert!(host.view().enemies.is_empty());
}

#[test]
fn chase_against_thin_wall_and_knockback_never_clips_mob() {
    let mut host = open_empty(1);
    // 玩家在墙另一侧 x = 7000，敌怪从 x = 3400 朝墙 x = 4 追击。
    let target = [Target {
        key: 1,
        pos_mm: [7_000, 500],
        eye_y_mm: 6_620,
    }];
    let mut pose = at(3_400, 500);
    for step in 1..=20u64 {
        let out = host.step_ai(step * 50, 50, &[(1, pose)], &target, &ThinWallX4);
        if let Some(&(_, next)) = out.poses.last() {
            pose = next;
        }
        assert!(
            pose.pos_mm[0] + coord(MOB_SPEC.half_width_mm) <= 4_000,
            "追击步 {step} 将身体探入薄墙: pos={:?}",
            pose.pos_mm
        );
    }
    // 玩家从 x = 2000 疾跑铁剑击退敌怪朝向薄墙 +X：同样绝不穿墙。
    let (strike, pushed) =
        host.melee_strike(1_050, 1, &pose, Some(IRON_SWORD), [2_000, 5_000, 500], true);
    assert_eq!(strike, Strike::Hit);
    pose = pushed.expect("应获得击退速度");
    for step in 22..=45u64 {
        let out = host.step_knockback(step * 50, &[(1, pose)], &ThinWallX4);
        if let Some((_, next)) = out.into_iter().next() {
            pose = next;
        }
        assert!(
            pose.pos_mm[0] + coord(MOB_SPEC.half_width_mm) <= 4_000,
            "击退步 {step} 穿进薄墙: pos={:?}",
            pose.pos_mm
        );
    }
}

#[test]
fn archer_hit_also_produces_attacker_pos_and_directional_knockback() {
    let mut host = open_empty(1);
    let g = Flat { light: 0 };
    host.send(0, &format!("adopt 7 {MOB_ARCHER_KIND} 2 5 0 10 10 0 -"));
    let archer = ActorPose {
        pos_mm: [2_000, 5_000, 0],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    let target = [Target {
        key: 2,
        pos_mm: [8_000, 0],
        eye_y_mm: 6_620,
    }];
    let out = host.step_ai(3_000, 50, &[(7, archer)], &target, &g);
    assert_eq!(out.hits.len(), 1);
    assert_eq!(out.hits[0].attacker_pos_mm, [2_000, 5_000, 0]);
    assert_eq!(out.hits[0].knockback_mm_s, [5_000, 2_770, 0]);
}
