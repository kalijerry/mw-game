//! 通用反应炉版面不变量校验：无重叠、管网互不相邻、端点唯一、反向箭头与泵件齐全。

use super::*;
use crate::fluid::chain::{Side, Stage};
use std::collections::{BTreeMap, BTreeSet};

const STEPS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

fn stage(machine: &str, feed: u8, vent: Option<u8>) -> Stage {
    Stage {
        machine: machine.to_owned(),
        product: String::new(),
        items: Vec::new(),
        inputs: Vec::new(),
        ml_in: 0,
        out: 1,
        feed,
        gases: Vec::new(),
        vent,
    }
}

fn single_footprint(_: &str) -> Vec<[i32; 3]> {
    vec![[0, 0, 0]]
}

fn cable(m: &str) -> &'static str {
    crate::power::cable_for_tier(crate::power::station_tier(m))
}

fn is_endpoint(key: &str) -> bool {
    !matches!(
        key,
        "fluid_pipe" | "creative_source" | "catalyst_bed" | "reaction_coil_t2" | "flare_t3"
    ) && !key.starts_with("shell_")
        && !key.starts_with("cable")
        && !key.starts_with("port_energy_")
}

fn verify(plan: &Plan, routed: &Routed) {
    let mut occ: BTreeMap<[i32; 3], String> = BTreeMap::new();
    for (k, p) in &routed.pieces {
        assert!(
            occ.insert(*p, k.clone()).is_none(),
            "格子 {p:?} 重复放置：{k} 与 {:?}",
            occ.get(p)
        );
    }
    for &b in &routed.bulk {
        assert!(!occ.contains_key(&b), "bulk 格 {b:?} 与放置件重叠");
    }
    let expected_homes: Vec<&str> = plan
        .side_stages()
        .chain(&plan.main)
        .map(|s| s.machine.as_str())
        .collect();
    assert_eq!(routed.homes.len(), expected_homes.len());
    for (h, m) in routed.homes.iter().zip(&expected_homes) {
        assert_eq!(occ.get(h).map(String::as_str), Some(*m), "主格顺序不一致");
    }
    let endpoints: BTreeSet<[i32; 3]> = occ
        .iter()
        .filter(|(_, k)| is_endpoint(k))
        .map(|(p, _)| *p)
        .collect();
    let arrows: BTreeMap<[i32; 3], u8> = routed.arrows.iter().copied().collect();
    let mut all_pipes: BTreeMap<[i32; 3], usize> = BTreeMap::new();
    for (rid, run) in routed.runs.iter().enumerate() {
        assert!(!run.cells.is_empty(), "管路 {rid} 为空");
        let set: BTreeSet<[i32; 3]> = run.cells.iter().copied().collect();
        assert_eq!(set.len(), run.cells.len(), "管路 {rid} 有重复格");
        for &c in &run.cells {
            assert_eq!(occ.get(&c).map(String::as_str), Some("fluid_pipe"));
            assert!(all_pipes.insert(c, rid).is_none());
        }
        assert!(
            endpoints.contains(&run.source),
            "源 {:?} 不是端点",
            run.source
        );
        assert!(
            endpoints.contains(&run.target),
            "目标 {:?} 不是端点",
            run.target
        );
        assert_ne!(run.source, run.target);
        // 管路连续且无自交分叉。
        for w in run.cells.windows(2) {
            assert!(arrow_for(w[0], w[1]).is_some(), "管路不连续：{w:?}");
        }
        for &c in &run.cells {
            let deg = STEPS
                .iter()
                .filter(|d| set.contains(&[c[0] + d[0], c[1] + d[1], c[2] + d[2]]))
                .count();
            assert!(deg <= 2, "管路 {rid} 格 {c:?} 分叉 deg={deg}");
        }
        let touch = |c: [i32; 3]| {
            STEPS
                .iter()
                .map(|d| [c[0] + d[0], c[1] + d[1], c[2] + d[2]])
                .filter(|n| endpoints.contains(n))
                .collect::<Vec<_>>()
        };
        let (first, last) = (run.cells[0], *run.cells.last().unwrap());
        if first == last {
            let mut t = touch(first);
            t.sort();
            let mut exp = vec![run.source, run.target];
            exp.sort();
            assert_eq!(t, exp, "单节管端点不唯一");
        } else {
            assert_eq!(touch(first), vec![run.source], "首格端点不匹配");
            assert_eq!(touch(last), vec![run.target], "末格端点不匹配");
        }
        let need_arrow = (run.source[0], run.source[1], run.source[2])
            > (run.target[0], run.target[1], run.target[2]);
        if need_arrow {
            let face = *arrows.get(&first).unwrap_or_else(|| {
                panic!(
                    "反向管路 {rid} 缺箭头：{:?} -> {:?}",
                    run.source, run.target
                )
            });
            let step = STEPS[usize::from(face)];
            let toward = [first[0] + step[0], first[1] + step[1], first[2] + step[2]];
            let exp = run.cells.get(1).copied().unwrap_or(run.target);
            assert_eq!(toward, exp, "箭头方向错误");
        }
    }
    // 火炬立管单独校验且不与任何主管邻接。
    for &(vp, outlet) in &routed.vents {
        assert_eq!(occ.get(&vp).map(String::as_str), Some("fluid_pipe"));
        assert!(all_pipes.insert(vp, routed.runs.len() + 1).is_none());
        let under = [vp[0], vp[1] - 1, vp[2]];
        assert!(
            endpoints.contains(&under),
            "火炬立管下方不是端点：{under:?}"
        );
        if is_reactor(occ.get(&under).map(String::as_str).unwrap_or("")) {
            assert_eq!(outlet, 1);
        }
    }
    // 任意两条不同管路之间不得 6 邻接。
    for (&c, &rid) in &all_pipes {
        for d in STEPS {
            let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
            if let Some(&other) = all_pipes.get(&n) {
                assert_eq!(rid, other, "不同管路 {rid} 与 {other} 在 {c:?}/{n:?} 相邻");
            }
        }
    }
    // 核对每台非反应炉的贴泵顺序：贴泵前该格必须未放管（已延后）。
    let pos_of: BTreeMap<[i32; 3], usize> = routed
        .pieces
        .iter()
        .enumerate()
        .map(|(i, (_, p))| (*p, i))
        .collect();
    for cov in &routed.covers {
        assert!(pos_of.contains_key(&cov.machine));
        assert!(pos_of.contains_key(&cov.cell));
        assert!(pos_of[&cov.machine] < pos_of[&cov.cell]);
        assert!(arrow_for(cov.machine, cov.cell) == Some(cov.face));
    }
    // 非反应炉机器北侧头顶必须留空，否则玩家走不到机器北面开窗。
    for (&h, &m) in routed.homes.iter().zip(&expected_homes) {
        if !is_reactor(m) {
            assert!(
                !occ.contains_key(&[h[0], h[1] + 1, h[2] - 1]),
                "{m} {h:?} 北侧头顶被挡：{:?}",
                occ.get(&[h[0], h[1] + 1, h[2] - 1])
            );
        }
    }
}

#[test]
fn single_reactor_line_and_series_reactors_pass_invariants() {
    let one = Plan {
        main: vec![
            stage("water_pump_t1", 1, None),
            stage("chem_controller_t2", 1, None),
        ],
        sides: Vec::new(),
    };
    verify(&one, &layout_plan(&one, &single_footprint, &cable));

    let series = Plan {
        main: vec![
            stage("water_pump_t1", 1, None),
            stage("chem_controller_t2", 1, None),
            stage("chem_controller_t2", 1, Some(2)),
            stage("caster_t2", 1, None),
        ],
        sides: Vec::new(),
    };
    verify(&series, &layout_plan(&series, &single_footprint, &cable));
}

#[test]
fn rubber_line_shape_with_parallel_branches_and_vents_passes() {
    let plan = Plan {
        main: vec![
            stage("water_pump_t1", 1, None),
            stage("chem_controller_t2", 1, None), // gasify_coke
            stage("chem_controller_t2", 1, None), // synthesize_methanol
            stage("chem_controller_t2", 1, None), // methanol_to_ethylene
            stage("chem_controller_t2", 1, None), // polymerize_low_density
            stage("caster_t2", 1, None),
        ],
        sides: vec![
            Side {
                stages: vec![
                    stage("water_pump_t1", 1, None),
                    stage("electrolyzer_t1", 1, Some(1)),
                ],
                ml: 500,
                join: 1,
                outlet: 2,
                nested: None,
            },
            Side {
                stages: vec![
                    stage("water_pump_t1", 1, None),
                    stage("electrolyzer_t1", 1, Some(2)),
                ],
                ml: 1000,
                join: 2,
                outlet: 1,
                nested: None,
            },
        ],
    };
    let routed = layout_plan(&plan, &single_footprint, &cable);
    verify(&plan, &routed);
    assert!(routed.pieces.iter().filter(|p| p.0 == "fluid_pipe").count() < 180);
}

#[test]
fn nested_branch_and_reactor_branch_into_reactor_pass() {
    let plan = Plan {
        main: vec![
            stage("water_pump_t1", 1, None),
            stage("chem_controller_t2", 1, None),
            stage("chem_controller_t5", 1, None),
        ],
        sides: vec![Side {
            stages: vec![
                stage("water_pump_t1", 1, None),
                stage("chem_controller_t2", 2, None),
            ],
            ml: 500,
            join: 1,
            outlet: 2,
            nested: Some(Box::new(Side {
                stages: vec![
                    stage("water_pump_t1", 1, None),
                    stage("electrolyzer_t1", 1, Some(1)),
                ],
                ml: 250,
                join: 1,
                outlet: 2,
                nested: None,
            })),
        }],
    };
    let routed = layout_plan(&plan, &single_footprint, &cable);
    verify(&plan, &routed);
}
