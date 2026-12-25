//! 离原点很远时，刷怪落点、安静区、地面设施和存读档要和原点处一样（Issue #2474）。

use mw_mod_combat::host::{Cell, CombatHost, Ground, Target};
use mw_mod_combat::{CombatModule, CombatSnapshot, COMBAT_ID};
use mw_runtime::{ActorPose, Coord, MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

/// 一片全黑的平地。
struct Flat;

impl Ground for Flat {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        Some(Cell::whole(p[1] < 64, false))
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

/// 水平偏移；测试 0、±100 万、±20 亿和 ±999 亿。
fn far() -> Vec<Coord> {
    vec![
        0,
        1_000_000,
        -1_000_000,
        2_000_000_000,
        -2_000_000_000,
        99_900_000_000,
        -99_900_000_000,
    ]
}

/// 落点相对玩家的偏移与种类。
fn spawn_near(off: Coord) -> ([Coord; 3], &'static str) {
    let mut host = CombatHost::new(7);
    let at = off as f64;
    let feet = [at + 0.5, 64.0, -at + 0.5];
    let plan = host
        .plan_spawn(100_000, 0, feet, &Flat)
        .expect("平地黑夜应能刷");
    host.set_quiet_zones(vec![([off, 64, -off], 24)]);
    assert!(host.plan_spawn(100_000, 0, feet, &Flat).is_none());
    let rel = [plan.feet[0] - off, plan.feet[1], plan.feet[2] + off];
    (rel, plan.kind)
}

#[test]
fn spawn_plan_and_quiet_zone_are_the_same_far_away() {
    let near = spawn_near(0);
    for off in far() {
        assert_eq!(spawn_near(off), near, "偏移 {off}");
    }
}

fn world() -> World {
    let mut set = ModuleSet::new();
    set.add(CombatModule);
    set.build(WorldConfig {
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}

#[test]
fn ground_sites_keep_their_cells_through_reload() {
    for off in far() {
        let mut w = world();
        let cmds = [
            format!("barricade {off} 2 {}", -off),
            format!("siren {off} 3 {}", -off),
        ];
        for (op, line) in (1..).zip(cmds) {
            w.submit(RawCmd {
                target: COMBAT_ID.into(),
                player: 1,
                op,
                expected_revision: w.revision(COMBAT_ID).unwrap(),
                payload: line.into_bytes(),
            })
            .unwrap();
        }
        let mut store = MemoryStore::default();
        w.save(&mut store).unwrap();
        let mut next = world();
        next.load(&mut store).unwrap();
        assert_eq!(w.digest(), next.digest(), "偏移 {off}");
        let sites = &next.snapshot::<CombatSnapshot>().unwrap().1.later.sites;
        assert!(sites.barricades.contains_key(&[off, 2, -off]));
        assert!(sites.sirens.contains_key(&[off, 3, -off]));
    }
}

/// 相对于 `off` 的 `(off + 3, 64..66, -off)` 处立一堵薄墙，测试绕障/贴墙追击。
struct Walled(Coord);

impl Ground for Walled {
    fn cell(&self, p: [Coord; 3]) -> Option<Cell> {
        let wall = p[0] == self.0 + 3 && p[1] >= 64 && p[1] <= 65 && p[2] == -self.0;
        Some(Cell::whole(p[1] < 64 || wall, false))
    }
    fn light(&self, _: [Coord; 3]) -> u8 {
        0
    }
}

fn chase_rel(off: Coord) -> ([Coord; 3], i32, bool) {
    let mm = off * 1_000;
    let mut host = CombatHost::new(7);
    host.player_struck(0, 3);
    let mut pose = ActorPose {
        pos_mm: [mm + 6_000, 64_000, -mm],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
    };
    host.adopt(0, 1, "base:mob_wanderer", &pose);
    let me = [Target {
        key: 3,
        pos_mm: [mm, -mm],
        eye_y_mm: 65_620,
    }];
    let g = Walled(off);
    let mut hit = false;
    for step in 1..=20 {
        let out = host.step_ai(step * 100, 100, &[(1, pose)], &me, &g);
        assert_eq!(out.frozen, vec![1], "偏移 {off} 第 {step} 步丢失目标");
        if let Some((_, next)) = out.poses.last() {
            pose = *next;
        }
        if !out.hits.is_empty() {
            hit = true;
        }
    }
    (
        [pose.pos_mm[0] - mm, pose.pos_mm[1], pose.pos_mm[2] + mm],
        pose.yaw_mdeg,
        hit,
    )
}

#[test]
fn mob_chase_pathfinding_matches_the_origin() {
    let near = chase_rel(0);
    assert!(near.0[0] < 6_000, "原点处敌怪应当朝目标移动：{near:?}");
    for off in far() {
        assert_eq!(chase_rel(off), near, "偏移 {off}");
    }
}
