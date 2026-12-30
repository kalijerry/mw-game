//! 连锁挖掘与形状掘进跨模块集成测试。
//!
//! 串联配置编解码、开关切换、形状生成、规划器与 `ToolState` 结算，
//! 覆盖 64 位负坐标/大坐标确定性、数量上限、3×3 通道、防误挖保护与非法载荷拒收。

use std::collections::{BTreeMap, BTreeSet};

use mw_coord::Coord;
use mw_gear::tool::{Shape, ToolParts, ToolState};
use mw_gear::vein_shape_mining::{
    self as vm, Adjacency, BlockKind, Cell, CellInfo, ConfigError, Facing, MineResources,
    ShapeMode, StopReason, VeinMiningSettings,
};

fn pickaxe() -> ToolState {
    ToolState::new(ToolParts {
        shape: Shape::Pickaxe,
        blade: "iron".into(),
        handle: "wood".into(),
        binding: "rope".into(),
    })
}

fn ci(id: &'static str, kind: BlockKind, hardness_level: u8) -> CellInfo<'static> {
    CellInfo {
        id,
        kind,
        hardness_level,
    }
}

fn res(dur: u32, sat: u32) -> MineResources {
    MineResources {
        remaining_durability: dur,
        satiety: sat,
    }
}

fn roundtrip(cfg: &VeinMiningSettings) -> VeinMiningSettings {
    VeinMiningSettings::decode(&cfg.encode().expect("encode")).expect("decode")
}

fn assert_patch(base: &[u8], off: usize, bytes: &[u8], err: ConfigError) {
    let mut buf = base.to_vec();
    buf[off..off + bytes.len()].copy_from_slice(bytes);
    assert_eq!(VeinMiningSettings::decode(&buf), Err(err));
}

fn with_allowlist(base: &[u8], entries: &[&[u8]]) -> Vec<u8> {
    let mut raw = base[..15].to_vec();
    raw.push(entries.len() as u8);
    for e in entries {
        raw.push(e.len() as u8);
        raw.extend_from_slice(e);
    }
    raw
}

#[test]
fn vein_limit_adjacency_tool_settlement_and_determinism() {
    let o: Cell = [-3_000_000_000_000, -128, -9_000_000_000];
    let mut world = BTreeMap::new();
    for s in 0..8 as Coord {
        world.insert(
            [o[0] + s, o[1], o[2]],
            ci("base:iron_ore", BlockKind::Ore, 1),
        );
    }
    let diag = [o[0] + 1, o[1] + 1, o[2] - 1];
    world.insert(diag, ci("base:iron_ore", BlockKind::Ore, 1));
    world.insert(
        [o[0], o[1] + 1, o[2]],
        ci("base:copper_ore", BlockKind::Ore, 1),
    );
    let get = |c: Cell| world.get(&c).copied();

    let face = roundtrip(&VeinMiningSettings {
        adjacency: Adjacency::Face6,
        max_blocks: 5,
        min_durability_reserve: 3,
        ..VeinMiningSettings::default()
    });
    let fp = vm::plan_vein_mine(o, &face.to_mine_config(2, 1, 1), res(40, 40), get, |_| true);
    assert_eq!((fp.targets.len(), fp.stop), (5, StopReason::BlockLimit));
    assert!(!fp.targets.contains(&diag));

    let all = roundtrip(&VeinMiningSettings {
        adjacency: Adjacency::All26,
        max_blocks: 6,
        min_durability_reserve: 3,
        ..VeinMiningSettings::default()
    });
    let cfg = all.to_mine_config(2, 1, 2);
    let (mut tool, mut sat) = (pickaxe(), 25);
    let r = res(tool.remaining(30), sat);
    let p1 = vm::plan_vein_mine(o, &cfg, r, get, |_| true);
    let p2 = vm::plan_vein_mine(o, &cfg, r, get, |_| true);
    assert_eq!(p1, p2);
    assert_eq!(
        (p1.targets.len(), p1.wear_cost, p1.satiety_cost),
        (6, 6, 12)
    );
    assert!(p1.targets.contains(&diag) && p1.stop == StopReason::BlockLimit);

    vm::apply_mine_plan(&mut tool, 30, &mut sat, &p1);
    assert_eq!((tool.remaining(30), sat), (24, 13));
    assert!(!tool.is_broken(30));
    assert_eq!(ToolState::from_bytes(&tool.to_bytes()), Some(tool));
}

#[test]
fn shape_wall3x3_and_stairs_on_large_negative_coords() {
    let o: Cell = [-5_000_000_000_000, 48, 4_000_000_000_000];
    let wall = vm::shape_cells(o, Facing::PosZ, ShapeMode::Wall3x3);
    assert_eq!(wall.len(), 9);
    assert_eq!(wall.iter().copied().collect::<BTreeSet<_>>().len(), 9);
    assert_eq!(wall, vm::shape_cells(o, Facing::PosZ, ShapeMode::Wall3x3));
    assert!(wall.iter().all(|c| c[2] == o[2]));

    let stone = ci("base:stone", BlockKind::Normal, 0);
    let world: BTreeMap<_, _> = wall.iter().map(|&c| (c, stone)).collect();
    let get = |c: Cell| world.get(&c).copied();
    let dec = roundtrip(&VeinMiningSettings {
        shape_mode: ShapeMode::Wall3x3,
        max_blocks: 9,
        min_durability_reserve: 2,
        stair_steps: 4,
        ..VeinMiningSettings::default()
    });
    let cfg = dec.to_mine_config(1, 1, 1);
    let wall_fn = |r| vm::plan_shape_mine(o, Facing::PosZ, dec.shape_mode, &cfg, r, get, |_| true);
    let full = wall_fn(res(20, 20));
    assert_eq!((full.targets.len(), full.stop), (9, StopReason::Completed));

    let (mut tool, mut sat) = (pickaxe(), 10);
    tool.wear = 5;
    let low = wall_fn(res(tool.remaining(10), sat));
    assert_eq!(
        (low.targets.len(), low.stop),
        (3, StopReason::LowDurability)
    );
    vm::apply_mine_plan(&mut tool, 10, &mut sat, &low);
    assert_eq!((tool.remaining(10), tool.is_broken(10)), (2, false));

    let stairs = vm::stair_down_cells(o, Facing::NegX, usize::from(dec.stair_steps));
    let tail = ([o[0] - 3, o[1] - 3, o[2]], [o[0] - 3, o[1] - 2, o[2]]);
    assert_eq!((stairs.len(), stairs[6], stairs[7]), (8, tail.0, tail.1));

    let edge = [Coord::MIN, 0, Coord::MAX];
    let edge_wall = vm::shape_cells(edge, Facing::PosX, ShapeMode::Wall3x3);
    assert!(edge_wall.contains(&edge) && edge_wall.len() < 9);
}

#[test]
fn protection_rules_skip_special_denied_and_hard_cells() {
    let o: Cell = [2_000_000_000_000, 16, -2_000_000_000_000];
    let stone = ci("base:stone", BlockKind::Normal, 1);
    let mut world: BTreeMap<_, _> = vm::shape_cells(o, Facing::PosX, ShapeMode::Wall3x3)
        .into_iter()
        .map(|c| (c, stone))
        .collect();
    let (chest, mach) = ([o[0], o[1], o[2] + 1], [o[0], o[1], o[2] - 1]);
    let (mark, deny) = ([o[0], o[1] + 1, o[2]], [o[0], o[1] - 1, o[2]]);
    let hard = [o[0], o[1] + 1, o[2] + 1];
    world.insert(chest, ci("base:chest", BlockKind::Container, 0));
    world.insert(mach, ci("base:furnace", BlockKind::Machine, 0));
    world.insert(mark, ci("base:marker", BlockKind::Marked, 0));
    world.insert(hard, ci("base:dense_ore", BlockKind::Ore, 4));
    let (get, allow, r) = (|c| world.get(&c).copied(), |c| c != deny, res(50, 50));

    let prot = VeinMiningSettings::default().to_mine_config(1, 1, 1);
    let wall = vm::plan_shape_mine(o, Facing::PosX, ShapeMode::Wall3x3, &prot, r, get, allow);
    let skips = (
        wall.skipped_protected,
        wall.skipped_denied,
        wall.skipped_hard,
    );
    assert_eq!((wall.targets.len(), skips), (4, (3, 1, 1)));
    let blocked = [chest, mach, mark, deny, hard];
    assert!(blocked.iter().all(|c| !wall.targets.contains(c)));

    for &sp in &[chest, mach, mark] {
        let p = vm::plan_vein_mine(sp, &prot, r, get, |_| true);
        let ok = p.targets.is_empty() && p.skipped_protected == 1;
        assert!(ok && p.stop == StopReason::ProtectedBlock);
    }

    let open = VeinMiningSettings {
        protect_special: false,
        ..Default::default()
    }
    .to_mine_config(1, 1, 1);
    let op = vm::plan_shape_mine(o, Facing::PosX, ShapeMode::Wall3x3, &open, r, get, allow);
    assert_eq!((op.skipped_protected, op.targets.len()), (0, 7));

    let stops = [
        (o, StopReason::NotVeinEligible),
        (hard, StopReason::HardnessTooLow),
        (deny, StopReason::ClaimDenied),
    ];
    for (cell, expected) in stops {
        assert_eq!(
            vm::plan_vein_mine(cell, &prot, r, get, allow).stop,
            expected
        );
    }
}

#[test]
fn toggle_cycle_and_config_codec_roundtrip_and_rejections() {
    let mut cfg = VeinMiningSettings::default();
    assert!(!cfg.toggle_vein() && cfg.toggle_vein());
    for mode in [
        ShapeMode::Wall3x3,
        ShapeMode::Tunnel1x2,
        ShapeMode::StairDown,
        ShapeMode::Single,
    ] {
        assert_eq!(cfg.cycle_shape_mode(), mode);
    }

    cfg.max_blocks = vm::MAX_BLOCKS_CAP;
    cfg.min_durability_reserve = vm::MAX_RESERVE_CAP;
    cfg.stair_steps = vm::MAX_STAIR_STEPS_CAP;
    cfg.protected_allowlist = vec![
        "base:crate".into(),
        "base:anvil".into(),
        "base:crate".into(),
    ];
    cfg.normalize_allowlist();
    assert!(cfg.is_allowlisted("base:anvil") && !cfg.is_allowlisted("base:chest"));

    let valid = cfg.encode().expect("encode");
    let hdr = (&valid[..4], valid[4]);
    assert_eq!(hdr, (&vm::CONFIG_MAGIC[..], vm::CONFIG_VERSION));
    assert_eq!(VeinMiningSettings::decode(&valid), Ok(cfg));
    let min_cfg = VeinMiningSettings {
        max_blocks: 1,
        min_durability_reserve: 0,
        stair_steps: 1,
        ..Default::default()
    };
    assert_eq!(roundtrip(&min_cfg), min_cfg);

    let dec_err = |b: &[u8], e: ConfigError| assert_eq!(VeinMiningSettings::decode(b), Err(e));
    for slice in [&[][..], &valid[..15], &valid[..valid.len() - 1]] {
        dec_err(slice, ConfigError::Truncated);
    }
    let (bv, br, bc) = (
        vm::CONFIG_VERSION + 1,
        vm::MAX_RESERVE_CAP + 1,
        vm::MAX_PROTECTED_ALLOWLIST + 1,
    );
    assert_patch(&valid, 0, b"Z", ConfigError::BadMagic);
    assert_patch(&valid, 4, &[bv], ConfigError::UnsupportedVersion(bv));
    assert_patch(&valid, 5, &[0x07], ConfigError::UnknownFlags(0x04));
    assert_patch(&valid, 6, &[4], ConfigError::InvalidShapeMode(4));
    assert_patch(&valid, 7, &[2], ConfigError::InvalidAdjacency(2));
    assert_patch(
        &valid,
        8,
        &0u16.to_le_bytes(),
        ConfigError::InvalidMaxBlocks(0),
    );
    assert_patch(
        &valid,
        10,
        &br.to_le_bytes(),
        ConfigError::InvalidReserve(br),
    );
    assert_patch(&valid, 14, &[0], ConfigError::InvalidStairSteps(0));
    assert_patch(
        &valid,
        15,
        &[bc as u8],
        ConfigError::TooManyAllowlistEntries(bc),
    );

    let mut trailing = valid.clone();
    trailing.push(0);
    dec_err(&trailing, ConfigError::TrailingBytes(1));
    let non_utf8 = with_allowlist(&valid, &[&[0xFF, 0xFE]]);
    dec_err(&non_utf8, ConfigError::InvalidBlockId("<non-utf8>".into()));
    let unsorted = with_allowlist(&valid, &[b"base:z", b"base:a"]);
    dec_err(&unsorted, ConfigError::AllowlistNotCanonical);
    let long_id = "a".repeat(vm::MAX_BLOCK_ID_LEN + 1);
    let bad_len = VeinMiningSettings {
        protected_allowlist: vec![long_id.clone()],
        ..Default::default()
    };
    assert_eq!(bad_len.encode(), Err(ConfigError::InvalidBlockId(long_id)));
}
