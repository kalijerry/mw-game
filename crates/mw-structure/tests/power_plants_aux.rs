//! 核电站三座辅助模块（冷却塔、循环水泵房、开关站）的几何与回路连通性检查。

use mw_structure::power_plants::{
    aux_hall_bounds, aux_hall_cells, hall_cells, AUX_HALLS, COOLING_TOWER_HALL_ID,
    GRAND_TURBINE_ID, POOL_ID, PUMP_HOUSE_HALL_ID, SWITCHYARD_HALL_ID,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn cells_of(id: &str) -> BTreeMap<[i32; 3], &'static str> {
    aux_hall_cells(id)
        .unwrap()
        .into_iter()
        .filter_map(|(at, block)| Some((at, block?)))
        .collect()
}

/// 用四邻域（上下左右前后）统计同种方块连通块个数。
fn components(cells: &BTreeMap<[i32; 3], &'static str>, want: &str) -> usize {
    let nodes: BTreeSet<[i32; 3]> = cells
        .iter()
        .filter(|&(_, &b)| b == want)
        .map(|(&p, _)| p)
        .collect();
    let mut seen = BTreeSet::new();
    let mut groups = 0;
    for &start in &nodes {
        if !seen.insert(start) {
            continue;
        }
        groups += 1;
        let mut q = VecDeque::from([start]);
        while let Some([x, y, z]) = q.pop_front() {
            for next in [
                [x + 1, y, z],
                [x - 1, y, z],
                [x, y + 1, z],
                [x, y - 1, z],
                [x, y, z + 1],
                [x, y, z - 1],
            ] {
                if nodes.contains(&next) && seen.insert(next) {
                    q.push_back(next);
                }
            }
        }
    }
    groups
}

#[test]
fn aux_modules_stay_within_bounds_and_leave_terminal_clear() {
    for &id in AUX_HALLS {
        let (terminal, last) = aux_hall_bounds(id).unwrap();
        let cells = cells_of(id);
        assert!(!cells.is_empty(), "{id}");
        assert!(!cells.contains_key(&terminal), "{id} 盖住了终端位");
        assert!(
            cells
                .keys()
                .all(|c| (0..3).all(|i| (0..=last[i]).contains(&c[i]))),
            "{id} 超出尺寸"
        );
        assert!(hall_cells(id).is_some(), "{id} 应能经 hall_cells 读取");
    }
    assert!(hall_cells(POOL_ID).is_some());
    assert!(hall_cells(GRAND_TURBINE_ID).is_some());
}

#[test]
fn cooling_tower_plume_ring_is_one_connected_mouth() {
    let cells = cells_of(COOLING_TOWER_HALL_ID);
    let plume = cells
        .values()
        .filter(|&&b| b == "base:cooling_tower")
        .count();
    assert!(plume >= 30, "冷却塔汽口格栅太小：{plume}");
    assert_eq!(components(&cells, "base:cooling_tower"), 1);
    assert!(cells.values().any(|&b| b == "base:port_fluid_in_t3"));
    assert!(cells.values().any(|&b| b == "base:port_fluid_out_t3"));
}

#[test]
fn pump_house_pipes_and_ports_form_continuous_headers() {
    let cells = cells_of(PUMP_HOUSE_HALL_ID);
    assert_eq!(
        cells
            .values()
            .filter(|&&b| b == "base:port_fluid_in_t3")
            .count(),
        3
    );
    assert_eq!(
        cells
            .values()
            .filter(|&&b| b == "base:port_fluid_out_t3")
            .count(),
        2
    );
    assert!(cells.values().any(|&b| b == "base:port_energy_t3"));
    assert_eq!(components(&cells, "base:fluid_pipe_t3"), 2);
}

#[test]
fn switchyard_busbars_tie_all_four_energy_ports_together() {
    let cells = cells_of(SWITCHYARD_HALL_ID);
    let ports: Vec<[i32; 3]> = cells
        .iter()
        .filter(|&(_, &b)| b == "base:port_energy_t6")
        .map(|(&p, _)| p)
        .collect();
    assert_eq!(ports.len(), 4);
    assert_eq!(components(&cells, "base:cable_t5"), 1);
    for [x, y, z] in ports {
        assert_eq!(cells.get(&[x, y, z + 1]), Some(&"base:cable_t5"));
    }
    assert!(cells.values().any(|&b| b == "base:insulator"));
}
