//! 遗迹封门与跨维传送门在 `mw-play` 层的接线集成测试：
//! 覆盖维度登记与异常请求拒收、远端右键转发、跨维隔离、步长无关确定性及 64 位 `Coord` 远坐标。

mod kit;

use glam::DVec3;
use kit::blank_remote;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{
    default_items, main_dimension_slug, parse_dimension_name, Arrival, DimensionRegistry,
    DimensionTransfer, Landing, MainlineSnapshotInput, MainlineVictorySummary, Mode, RemoteCmd,
    Survival, VoxelGame,
};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, Coord, LocalPos, AIR};
use mw_worldgen::dimension::{DimensionDef, DimensionId};
use std::f32::consts::FRAC_PI_2;

const FAR_X: Coord = coord(1_000_000_003);
const FAR_Y: Coord = coord(64);
const FAR_Z: Coord = coord(-1_000_000_005);

fn cinder_dim() -> DimensionId {
    parse_dimension_name("cinder").unwrap()
}

fn far_origin() -> BlockPos {
    BlockPos::new(FAR_X, FAR_Y, FAR_Z)
}

fn far_target() -> BlockPos {
    BlockPos::new(FAR_X + 2, FAR_Y + 1, FAR_Z)
}

fn far_feet() -> [f64; 3] {
    [FAR_X as f64 + 0.5, FAR_Y as f64, FAR_Z as f64 + 0.5]
}

fn setup_far_scene(game: &mut VoxelGame, block_name: &str) -> BlockPos {
    let (origin, target) = (far_origin(), far_target());
    let chunk_pos = origin.chunk();
    assert_eq!(chunk_pos, target.chunk());
    let stone = game.registry().lookup("base:stone").unwrap();
    let block = game.registry().lookup(block_name).unwrap();
    let mut chunk = Chunk::filled(AIR);
    for x in 0..16 {
        for z in 0..16 {
            chunk.set(LocalPos::new(x, 0, z), stone);
        }
    }
    let below = BlockPos::new(origin.x, origin.y - 1, origin.z);
    if below.chunk() == chunk_pos {
        chunk.set(below.local(), stone);
    }
    chunk.set(target.local(), block);
    game.apply_remote_spawn(far_feet());
    game.apply_remote_chunk(chunk_pos, chunk);
    if below.chunk() != chunk_pos {
        game.apply_remote_chunk(below.chunk(), Chunk::filled(stone));
    }
    game.player_mut().look.yaw = FRAC_PI_2;
    game.player_mut().look.pitch = -0.1;
    target
}

fn pos_arr(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

fn click_with(game: &mut VoxelGame, items: &ItemRegistry, key: Option<&str>) -> Vec<RemoteCmd> {
    let mut inv = PlayerInv::new();
    inv.sync(items);
    if let Some(k) = key {
        inv.inv
            .set(0, Some(ItemStack::new(items.id(k).unwrap(), 1)));
    }
    inv.select(0);
    let mut s = Survival {
        inv: &mut inv,
        items,
        mode: Mode::Survival,
    };
    let input = FrameInput {
        use_pressed: true,
        use_held: true,
        ..Default::default()
    };
    game.frame_with(&input, 0.05, &mut s);
    game.remote_use_cmds()
}

#[test]
fn dimension_registry_and_travel_reject_invalid_and_unloaded_targets() {
    assert_eq!(parse_dimension_name(" Cinder ").unwrap(), cinder_dim());
    assert_eq!(
        parse_dimension_name("expedition:deep").unwrap().as_str(),
        "expedition:deep"
    );
    for bad in ["", "   ", "bad/name", "a:b:c"] {
        assert!(parse_dimension_name(bad).is_err());
    }

    let mut reg = DimensionRegistry::default();
    let main_def = DimensionDef {
        id: DimensionId::main(),
        pin: Default::default(),
        spawn: None,
    };
    assert!(reg.register(main_def).is_err());
    let cinder = cinder_dim();
    let cinder_def = DimensionDef {
        id: cinder.clone(),
        pin: Default::default(),
        spawn: Some([FAR_X, FAR_Y, FAR_Z]),
    };
    reg.register(cinder_def.clone()).unwrap();
    assert!(reg.register(cinder_def).is_err());
    assert_eq!(
        reg.get(&cinder).and_then(|d| d.spawn),
        Some([FAR_X, FAR_Y, FAR_Z])
    );
    assert_eq!(reg.ids().count(), 1);

    let mut game = blank_remote(&Models::default());
    assert_eq!(game.switch_dimension(&DimensionId::main()), Ok(()));
    assert!(game.switch_dimension(&cinder).is_err());
    assert_eq!(game.active_dimension(), &DimensionId::main());
    let req = DimensionTransfer {
        target: cinder.clone(),
        landing: Landing::Spawn,
    };
    assert!(game.travel(req).is_err());
    assert_eq!(game.active_dimension(), &DimensionId::main());
    assert_eq!(game.last_position(&cinder), None);

    let dest = DVec3::from_array(far_feet());
    let req = DimensionTransfer {
        target: DimensionId::main(),
        landing: Landing::At(dest),
    };
    assert_eq!(
        game.travel(req).unwrap(),
        Arrival {
            dimension: DimensionId::main(),
            created: false,
            stayed: true,
            remembered: false,
        }
    );
    assert_eq!(game.player().body.pos, dest);
}

#[test]
fn ruin_doors_and_portals_forward_remote_cmds_at_far_coords() {
    let (items, _) = default_items().unwrap();
    let feet_cell = pos_arr(far_origin());
    for door in [
        "base:ruin_door_t1",
        "base:ruin_door_t2",
        "base:ruin_door_t3",
    ] {
        let mut game = blank_remote(&Models::default());
        let target = setup_far_scene(&mut game, door);
        let cmds = click_with(&mut game, &items, None);
        assert_eq!(
            cmds,
            vec![RemoteCmd::ToolUse {
                pos: pos_arr(target),
            }]
        );
    }
    for portal in [
        "base:cinder_portal",
        "base:sanctum_portal",
        "base:return_portal",
    ] {
        let mut game = blank_remote(&Models::default());
        let target = setup_far_scene(&mut game, portal);
        let cmds = click_with(&mut game, &items, None);
        assert!(
            matches!(cmds.as_slice(), [RemoteCmd::UseBlock { pos, .. }] if *pos == pos_arr(target))
        );
    }
    // 裂隙石与门座缺关键道具时拒发 UseBlock，持有对应道具时才转发。
    for (block, wrong, right) in [
        ("base:rift_stone", None, "rift_igniter"),
        ("base:sanctum_pedestal", Some("rift_igniter"), "sanctum_key"),
    ] {
        let mut game = blank_remote(&Models::default());
        let target = setup_far_scene(&mut game, block);
        assert!(!click_with(&mut game, &items, wrong)
            .iter()
            .any(|c| matches!(c, RemoteCmd::UseBlock { .. })));
        let cmds = click_with(&mut game, &items, Some(right));
        assert!(
            matches!(cmds.as_slice(), [RemoteCmd::UseBlock { pos, .. }] if *pos == pos_arr(target))
        );
    }
    let mut game = blank_remote(&Models::default());
    setup_far_scene(&mut game, "base:air");
    assert_eq!(
        click_with(&mut game, &items, Some("sanctum_locator")),
        vec![RemoteCmd::UseBlock {
            pos: feet_cell,
            face: 2
        }]
    );
    assert_eq!(
        click_with(&mut game, &items, Some("ruin_compass")),
        vec![RemoteCmd::ToolUse { pos: feet_cell }]
    );
}

#[test]
fn remote_dimension_switch_isolates_far_coords_and_resets_readiness() {
    let mut game = blank_remote(&Models::default());
    let cinder = cinder_dim();
    let target = setup_far_scene(&mut game, "base:cinder_portal");
    let cinder_portal = game.registry().lookup("base:cinder_portal").unwrap();
    let return_portal = game.registry().lookup("base:return_portal").unwrap();
    assert!(game.remote_ready());
    assert_eq!(game.block(target), Some(cinder_portal));

    game.enter_remote_dimension(&cinder);
    assert_eq!(game.active_dimension(), &cinder);
    assert_eq!(game.active_dimension_slug(), "base-cinder");
    assert!(!game.remote_ready());
    assert_eq!(game.block(target), None);

    let target_b = setup_far_scene(&mut game, "base:return_portal");
    assert_eq!(target_b, target);
    assert!(game.remote_ready());
    assert_eq!(game.block(target_b), Some(return_portal));

    game.enter_remote_dimension(&DimensionId::main());
    assert_eq!(game.active_dimension_slug(), main_dimension_slug());
    assert!(!game.remote_ready());
    assert_eq!(game.block(target), None);
}

#[test]
fn portal_dim_motion_is_step_size_independent_at_far_coords() {
    let cinder = cinder_dim();
    let (mut fine, mut coarse) = (
        blank_remote(&Models::default()),
        blank_remote(&Models::default()),
    );
    for g in [&mut fine, &mut coarse] {
        g.enter_remote_dimension(&cinder);
        setup_far_scene(g, "base:air");
        g.frame(&FrameInput::default(), 0.0);
    }
    let mut walk = FrameInput::default();
    walk.movement.forward = 1.0;
    for _ in 0..20 {
        fine.frame(&walk, 0.05);
    }
    for _ in 0..10 {
        coarse.frame(&walk, 0.1);
    }
    assert_eq!(fine.active_dimension(), coarse.active_dimension());
    let delta = (fine.player().body.pos - coarse.player().body.pos).length();
    assert!(delta <= 1e-4, "不同步长推进后位置漂移过大：{delta}");
    assert!(fine.remote_use_cmds().is_empty() && coarse.remote_use_cmds().is_empty());
}

#[test]
fn mainline_hud_portal_progression_and_victory_rejection() {
    let mut game = blank_remote(&Models::default());
    assert!(!game.mainline_hud().active());
    let _ = game.is_pure_base_mainline();
    let snap =
        |act: u8, boss_active: bool, crystals_alive: u8, victory: bool| MainlineSnapshotInput {
            act,
            sanctum_hint: String::new(),
            pedestals_lit: if act >= 3 { 4 } else { 0 },
            boss_active,
            boss_hp: if boss_active { 80 } else { 0 },
            boss_max_hp: if boss_active { 200 } else { 0 },
            crystals_alive,
            victory,
        };
    assert!(!game.apply_remote_mainline(snap(2, false, 0, false), None));
    assert!(game.mainline_hud().active());
    assert!(!game.apply_remote_mainline(snap(4, true, 1, false), None));
    assert!(game.mainline_hud().boss_shielded());
    let summary = MainlineVictorySummary {
        clear_ms: 120_000,
        death_count: 0,
        clear_count: 1,
    };
    game.seed_mainline_victory_shown(true);
    assert!(!game.apply_remote_mainline(snap(4, false, 0, true), Some(summary)));
    assert_eq!(game.take_mainline_victory_popup(), None);
    assert_eq!(game.mainline_hud().summary, Some(summary));
}
