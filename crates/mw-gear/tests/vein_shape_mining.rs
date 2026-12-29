//! 矿脉连锁挖掘与形状掘进单元测试。

use std::collections::BTreeMap;

use mw_coord::Coord;
use mw_gear::tool::{Shape, ToolParts, ToolState};
use mw_gear::vein_shape_mining::{
    apply_mine_plan, plan_shape_mine, plan_vein_mine, shape_cells, stair_down_cells, Adjacency,
    BlockKind, Cell, CellInfo, Facing, MineConfig, MineResources, ShapeMode, StopReason,
};

fn sample_tool() -> ToolState {
    ToolState::new(ToolParts {
        shape: Shape::Pickaxe,
        blade: "iron".into(),
        handle: "wood".into(),
        binding: "rope".into(),
    })
}

fn ore(id: &'static str, hardness_level: u8) -> CellInfo<'static> {
    CellInfo {
        id,
        kind: BlockKind::Ore,
        hardness_level,
    }
}

fn log(id: &'static str) -> CellInfo<'static> {
    CellInfo {
        id,
        kind: BlockKind::Log,
        hardness_level: 0,
    }
}

fn special(id: &'static str, kind: BlockKind) -> CellInfo<'static> {
    CellInfo {
        id,
        kind,
        hardness_level: 0,
    }
}

#[test]
fn vein_mine_respects_block_limit_and_same_kind() {
    let mut world: BTreeMap<Cell, CellInfo<'static>> = BTreeMap::new();
    for x in 0..10 as Coord {
        world.insert([x, 0, 0], ore("base:iron_ore", 1));
    }
    world.insert([2, 1, 0], ore("base:copper_ore", 1));
    world.insert([3, 1, 0], special("base:stone", BlockKind::Normal));

    let config = MineConfig {
        max_blocks: 5,
        adjacency: Adjacency::Face6,
        tool_hardness: 2,
        ..MineConfig::default()
    };
    let res = MineResources {
        remaining_durability: 100,
        satiety: 100,
    };

    let plan = plan_vein_mine(
        [0, 0, 0],
        &config,
        res,
        |c| world.get(&c).copied(),
        |_| true,
    );
    assert_eq!(plan.targets.len(), 5);
    assert_eq!(plan.wear_cost, 5);
    assert_eq!(plan.satiety_cost, 5);
    assert_eq!(plan.stop, StopReason::BlockLimit);
    assert!(plan.targets.iter().all(|c| world[c].id == "base:iron_ore"));
}

#[test]
fn vein_mine_stops_for_low_durability_without_breaking_tool() {
    let mut world: BTreeMap<Cell, CellInfo<'static>> = BTreeMap::new();
    for x in 0..6 as Coord {
        world.insert([x, 0, 0], ore("base:iron_ore", 1));
    }

    let config = MineConfig {
        max_blocks: 16,
        wear_per_block: 1,
        satiety_per_block: 1,
        min_durability_reserve: 2,
        tool_hardness: 2,
        ..MineConfig::default()
    };
    let mut tool = sample_tool();
    let max_durability = 20;
    tool.wear = 15; // 剩余 5，保留 2 -> 最多挖 3 格
    let mut satiety = 50;

    let plan = plan_vein_mine(
        [0, 0, 0],
        &config,
        MineResources {
            remaining_durability: tool.remaining(max_durability),
            satiety,
        },
        |c| world.get(&c).copied(),
        |_| true,
    );

    assert_eq!(plan.targets.len(), 3);
    assert_eq!(plan.stop, StopReason::LowDurability);
    apply_mine_plan(&mut tool, max_durability, &mut satiety, &plan);
    assert_eq!(tool.remaining(max_durability), 2);
    assert!(!tool.is_broken(max_durability));
    assert_eq!(satiety, 47);
}

#[test]
fn vein_mine_stops_on_out_of_satiety_and_deducts_exact_cost() {
    let mut world: BTreeMap<Cell, CellInfo<'static>> = BTreeMap::new();
    for y in 0..5 as Coord {
        world.insert([0, y, 0], log("base:oak_log"));
    }
    let config = MineConfig {
        wear_per_block: 2,
        satiety_per_block: 3,
        min_durability_reserve: 1,
        tool_hardness: 1,
        ..MineConfig::default()
    };
    let plan = plan_vein_mine(
        [0, 0, 0],
        &config,
        MineResources {
            remaining_durability: 100,
            satiety: 7,
        },
        |c| world.get(&c).copied(),
        |_| true,
    );
    assert_eq!(plan.targets.len(), 2);
    assert_eq!(plan.wear_cost, 4);
    assert_eq!(plan.satiety_cost, 6);
    assert_eq!(plan.stop, StopReason::OutOfSatiety);
}

#[test]
fn vein_mine_respects_claim_and_hardness_limits() {
    let mut world: BTreeMap<Cell, CellInfo<'static>> = BTreeMap::new();
    for x in 0..4 as Coord {
        world.insert([x, 0, 0], ore("base:iron_ore", 1));
    }
    world.insert([1, 1, 0], ore("base:iron_ore", 3));

    let config = MineConfig {
        tool_hardness: 1,
        ..MineConfig::default()
    };
    let res = MineResources {
        remaining_durability: 50,
        satiety: 50,
    };

    // 起点被领地拒绝时整次规划返回 ClaimDenied
    let denied_origin = plan_vein_mine(
        [0, 0, 0],
        &config,
        res,
        |c| world.get(&c).copied(),
        |_| false,
    );
    assert!(denied_origin.targets.is_empty());
    assert_eq!(denied_origin.skipped_denied, 1);
    assert_eq!(denied_origin.stop, StopReason::ClaimDenied);

    // 邻接格被领地拒绝或硬度不足时跳过，不中断其余合法格
    let partial = plan_vein_mine(
        [0, 0, 0],
        &config,
        res,
        |c| world.get(&c).copied(),
        |c| c != [2, 0, 0],
    );
    assert_eq!(partial.targets, vec![[0, 0, 0], [1, 0, 0]]);
    assert_eq!(partial.skipped_denied, 1);
    assert_eq!(partial.skipped_hard, 1);
    assert_eq!(partial.stop, StopReason::Completed);
}

#[test]
fn shape_and_vein_skip_protected_containers_machines_and_marks() {
    let mut world: BTreeMap<Cell, CellInfo<'static>> = BTreeMap::new();
    let origin: Cell = [1_000_000_000_000, 64, -2_000_000_000_000];
    for c in shape_cells(origin, Facing::PosZ, ShapeMode::Wall3x3) {
        world.insert(
            c,
            CellInfo {
                id: "base:stone",
                kind: BlockKind::Normal,
                hardness_level: 0,
            },
        );
    }
    let chest = [origin[0] + 1, origin[1], origin[2]];
    let machine = [origin[0] - 1, origin[1], origin[2]];
    let marked = [origin[0], origin[1] + 1, origin[2]];
    world.insert(chest, special("base:chest", BlockKind::Container));
    world.insert(machine, special("base:furnace", BlockKind::Machine));
    world.insert(marked, special("base:marker", BlockKind::Marked));

    let config = MineConfig {
        max_blocks: 9,
        protect_special: true,
        tool_hardness: 1,
        ..MineConfig::default()
    };
    let res = MineResources {
        remaining_durability: 100,
        satiety: 100,
    };
    let plan = plan_shape_mine(
        origin,
        Facing::PosZ,
        ShapeMode::Wall3x3,
        &config,
        res,
        |c| world.get(&c).copied(),
        |_| true,
    );
    assert_eq!(plan.targets.len(), 6);
    assert_eq!(plan.skipped_protected, 3);
    assert!(!plan.targets.contains(&chest));
    assert!(!plan.targets.contains(&machine));
    assert!(!plan.targets.contains(&marked));

    let blocked = plan_vein_mine(chest, &config, res, |c| world.get(&c).copied(), |_| true);
    assert!(blocked.targets.is_empty());
    assert_eq!(blocked.skipped_protected, 1);
    assert_eq!(blocked.stop, StopReason::ProtectedBlock);
}

#[test]
fn shape_modes_generate_expected_64bit_coords() {
    let origin: Cell = [5_000_000_000, 10, -5_000_000_000];
    assert_eq!(
        shape_cells(origin, Facing::PosX, ShapeMode::Single),
        vec![origin]
    );
    assert_eq!(
        shape_cells(origin, Facing::PosX, ShapeMode::Wall3x3).len(),
        9
    );
    assert_eq!(
        shape_cells(origin, Facing::NegZ, ShapeMode::Tunnel1x2),
        vec![origin, [origin[0], origin[1] + 1, origin[2]]]
    );
    let stairs = stair_down_cells(origin, Facing::PosX, 3);
    assert_eq!(
        stairs,
        vec![
            [origin[0], origin[1], origin[2]],
            [origin[0], origin[1] + 1, origin[2]],
            [origin[0] + 1, origin[1] - 1, origin[2]],
            [origin[0] + 1, origin[1], origin[2]],
            [origin[0] + 2, origin[1] - 2, origin[2]],
            [origin[0] + 2, origin[1] - 1, origin[2]],
        ]
    );
    // 边界坐标不发生溢出 panic
    let edge = [Coord::MAX, 0, Coord::MIN];
    let edge_wall = shape_cells(edge, Facing::PosZ, ShapeMode::Wall3x3);
    assert!(edge_wall.contains(&edge));
    assert!(edge_wall.len() < 9);
}
