use mw_cheats::creator_blocks::{
    barrier_is_solid, barrier_is_visible, transform_local_coord, transform_offset, BlockFacing,
    CommandBlockKind, CommandBlockState, CommandTriggerResult, CreatorBlockError,
    CreatorBlockPolicy, DebugStickState, JigsawConfig, LightBlockState, StructureBlockConfig,
    StructureError, StructureMirror, StructureMode, StructureRotation, MAX_INTEGRITY_BP,
    MAX_LIGHT_LEVEL,
};
use mw_cheats::GameMode;
use mw_coord::Coord;

#[test]
fn command_block_impulse_rising_edge_and_global_disable() {
    let enabled = CreatorBlockPolicy::default();
    let disabled = CreatorBlockPolicy {
        command_blocks_enabled: false,
    };

    let mut impulse = CommandBlockState::new(
        CommandBlockKind::Impulse,
        false,
        false,
        "  say hi \n\n  #keep\n  score add @p s 1 ",
    );
    assert_eq!(
        impulse.command_lines(),
        vec!["say hi", "#keep", "score add @p s 1"]
    );

    // 低电平不触发。
    assert_eq!(
        impulse.evaluate_trigger(enabled, false, true),
        CommandTriggerResult::NotTriggered
    );
    // 第一次上升沿触发。
    assert_eq!(
        impulse.evaluate_trigger(enabled, true, true),
        CommandTriggerResult::Execute
    );
    impulse.record_outcome(true);
    assert_eq!(impulse.success_count, 1);
    // 持续高电平不重复触发。
    assert_eq!(
        impulse.evaluate_trigger(enabled, true, true),
        CommandTriggerResult::NotTriggered
    );
    // 下降沿后再次上升沿可重新触发。
    assert_eq!(
        impulse.evaluate_trigger(enabled, false, true),
        CommandTriggerResult::NotTriggered
    );
    assert_eq!(
        impulse.evaluate_trigger(enabled, true, true),
        CommandTriggerResult::Execute
    );
    // 全局禁用时永不触发，并同步更新信号状态避免重启瞬间误触发。
    assert_eq!(
        impulse.evaluate_trigger(disabled, false, true),
        CommandTriggerResult::Disabled
    );
    assert_eq!(
        impulse.evaluate_trigger(disabled, true, true),
        CommandTriggerResult::Disabled
    );
    assert_eq!(
        impulse.evaluate_trigger(enabled, true, true),
        CommandTriggerResult::NotTriggered
    );
}

#[test]
fn command_block_repeat_chain_conditional_and_always_active() {
    let enabled = CreatorBlockPolicy::default();

    let mut repeat = CommandBlockState::new(CommandBlockKind::Repeat, false, true, "noop");
    assert_eq!(
        repeat.evaluate_trigger(enabled, false, false),
        CommandTriggerResult::Execute
    );
    assert_eq!(
        repeat.evaluate_trigger(enabled, false, false),
        CommandTriggerResult::Execute
    );

    let mut cond_chain = CommandBlockState::new(CommandBlockKind::Chain, true, false, "noop");
    assert_eq!(
        cond_chain.evaluate_trigger(enabled, true, false),
        CommandTriggerResult::SkippedCondition
    );
    assert_eq!(
        cond_chain.evaluate_trigger(enabled, true, true),
        CommandTriggerResult::Execute
    );
    assert_eq!(
        cond_chain.evaluate_trigger(enabled, false, true),
        CommandTriggerResult::NotTriggered
    );
}

#[test]
fn structure_block_modes_large_coords_rotation_mirror_and_integrity() {
    assert_eq!(StructureMode::Save.next(), StructureMode::Load);
    assert_eq!(StructureMode::Load.next(), StructureMode::Corner);
    assert_eq!(StructureMode::Corner.next(), StructureMode::Data);
    assert_eq!(StructureMode::Data.next(), StructureMode::Save);

    let size: [Coord; 3] = [4, 3, 2];
    let sample: [Coord; 3] = [1, 2, 0];

    // 四次顺时针 90° 回到原位。
    let mut cur = sample;
    let mut cur_size = size;
    for _ in 0..4 {
        cur = transform_local_coord(
            cur,
            cur_size,
            StructureRotation::Cw90,
            StructureMirror::None,
        )
        .expect("in bounds");
        cur_size = StructureRotation::Cw90.transformed_size(cur_size);
    }
    assert_eq!(cur, sample);
    assert_eq!(cur_size, size);

    // 同一镜像作用两次回到原位。
    for mirror in [StructureMirror::LeftRight, StructureMirror::FrontBack] {
        let once = transform_local_coord(sample, size, StructureRotation::None, mirror).unwrap();
        let twice = transform_local_coord(once, size, StructureRotation::None, mirror).unwrap();
        assert_eq!(twice, sample);
    }

    // 大 64 位坐标（远超 i32::MAX）无截断。
    let mut cfg = StructureBlockConfig {
        name: "watchtower".to_owned(),
        mode: StructureMode::Load,
        offset: [1_000_000_000_000, 10, -2_000_000_000_000],
        size,
        rotation: StructureRotation::Cw90,
        mirror: StructureMirror::LeftRight,
        ..Default::default()
    };
    let origin: [Coord; 3] = [5_000_000_000_000, 64, 5_000_000_000_000];
    let world = cfg.resolve_world_coord(origin, sample).unwrap();
    // LeftRight: (1, 0) -> (2, 0); Cw90 with size (4, 3, 2): (2, 0) -> (1, 2)
    assert_eq!(world, [6_000_000_000_001, 76, 3_000_000_000_002]);

    // 偏移旋转与溢出保护。
    assert_eq!(
        transform_offset([3, 5, -2], StructureRotation::Cw90, StructureMirror::None),
        Some([2, 5, 3])
    );
    assert_eq!(
        transform_offset(
            [Coord::MIN, 0, 0],
            StructureRotation::None,
            StructureMirror::LeftRight
        ),
        None
    );

    // 越界与溢出错误。
    assert!(matches!(
        transform_local_coord(
            [4, 0, 0],
            size,
            StructureRotation::None,
            StructureMirror::None
        ),
        Err(StructureError::LocalOutOfBounds { .. })
    ));
    assert!(matches!(
        cfg.resolve_world_coord([Coord::MAX, 0, 0], sample),
        Err(StructureError::CoordOverflow)
    ));

    // 完整性万分比钳制与确定性筛选。
    cfg.set_integrity_bp(15_000);
    assert_eq!(cfg.integrity_bp, MAX_INTEGRITY_BP);
    assert!(cfg.should_keep_block(9_999));

    cfg.set_integrity_bp(0);
    assert!(!cfg.should_keep_block(0));

    cfg.set_integrity_bp(2_500);
    assert!(cfg.should_keep_block(2_499));
    assert!(!cfg.should_keep_block(2_500));
}

#[test]
fn jigsaw_barrier_light_and_debug_stick_rules() {
    let valid_jigsaw = JigsawConfig {
        target_pool: "town/houses".to_owned(),
        name: "door_in".to_owned(),
        target_name: "door_out".to_owned(),
        final_state: "stone".to_owned(),
        facing: BlockFacing::North,
    };
    assert!(valid_jigsaw.validate().is_ok());
    assert_eq!(valid_jigsaw.facing.opposite(), BlockFacing::South);
    assert_eq!(valid_jigsaw.facing.rotate_cw(), BlockFacing::East);

    let invalid_jigsaw = JigsawConfig {
        target_pool: "has space".to_owned(),
        ..valid_jigsaw
    };
    assert_eq!(
        invalid_jigsaw.validate(),
        Err(CreatorBlockError::InvalidJigsawField("target_pool"))
    );

    // 屏障：始终实心，仅创造模式手持可见。
    assert!(barrier_is_solid());
    assert!(barrier_is_visible(GameMode::Creative, true));
    assert!(!barrier_is_visible(GameMode::Creative, false));
    assert!(!barrier_is_visible(GameMode::Survival, true));

    // 可调光源：钳制 0..=15，右键循环递增，无碰撞。
    let mut light = LightBlockState::new(99);
    assert_eq!(light.level(), MAX_LIGHT_LEVEL);
    assert!(!light.is_solid());
    assert!(light.is_visible(GameMode::Creative, true));
    assert!(!light.is_visible(GameMode::Adventure, true));
    assert_eq!(light.cycle_right_click(), 0);
    assert_eq!(light.cycle_right_click(), 1);

    // 调试棒：非创造模式拒绝；创造模式正/反向轮换属性与值。
    let mut stick = DebugStickState::default();
    let props = ["facing", "half", "waterlogged"];
    assert_eq!(
        stick.select_next_property(GameMode::Survival, "stairs", &props, false),
        Err(CreatorBlockError::DebugStickForbidden(GameMode::Survival))
    );
    assert_eq!(
        stick.select_next_property(GameMode::Creative, "stairs", &props, false),
        Ok("facing")
    );
    assert_eq!(
        stick.select_next_property(GameMode::Creative, "stairs", &props, false),
        Ok("half")
    );
    assert_eq!(
        stick.select_next_property(GameMode::Creative, "stairs", &props, true),
        Ok("facing")
    );
    assert_eq!(stick.selected_property("stairs"), Some("facing"));

    let dirs = ["north", "east", "south", "west"];
    assert_eq!(
        stick.cycle_value(GameMode::Creative, "facing", "north", &dirs, false),
        Ok("east")
    );
    assert_eq!(
        stick.cycle_value(GameMode::Creative, "facing", "north", &dirs, true),
        Ok("west")
    );
    assert_eq!(
        stick.cycle_value(GameMode::Spectator, "facing", "north", &dirs, false),
        Err(CreatorBlockError::DebugStickForbidden(GameMode::Spectator))
    );
}
