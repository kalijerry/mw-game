//! 用实际的移动、视角和拆建输入探测可玩性。逐帧交付探针推进期间的资源。
use super::{VoxelGame, DT};
use crate::FrameOutput;
use glam::Vec2;
use mw_player::{FrameInput, MiningEvent, MoveInput};
use mw_world::{BlockPos, BlockRegistry, AIR};

type Observe<'a> = dyn FnMut(&mut VoxelGame, &mut FrameOutput) -> Result<(), String> + 'a;

fn step(
    game: &mut VoxelGame,
    input: &FrameInput,
    observe: &mut Observe<'_>,
) -> Result<FrameOutput, String> {
    let mut out = game.frame(input, DT);
    observe(game, &mut out)?;
    Ok(out)
}

/// 在已就绪地形上验证移动、破坏与放置均能响应。返回 `(moved_dist, broken_pos, placed_pos)`。
pub fn verify_controls(game: &mut VoxelGame) -> Result<(f32, BlockPos, BlockPos), String> {
    verify_controls_with(game, &mut |_, _| Ok(()))
}

/// 把控制探针产生的每一帧交给宿主，防止后台网格在探针内被丢弃。
pub fn verify_controls_with(
    game: &mut VoxelGame,
    observe: &mut Observe<'_>,
) -> Result<(f32, BlockPos, BlockPos), String> {
    let start = game.player().body.pos;
    let move_input = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    let mut moved = 0.0f32;
    for _ in 0..12 {
        step(game, &move_input, observe)?;
        let cur = game.player().body.pos;
        let dx = cur.x - start.x;
        let dz = cur.z - start.z;
        moved = (dx * dx + dz * dz).sqrt() as f32;
        if moved >= 0.05 {
            break;
        }
    }
    if moved < 0.05 {
        // 可能正对 1 格台阶，换几个朝向尝试前进。
        let sens = game.player().cfg.sensitivity;
        for _ in 0..4 {
            let turn = FrameInput {
                mouse_delta: Vec2::new(std::f32::consts::FRAC_PI_2 / sens, 0.0),
                ..FrameInput::default()
            };
            step(game, &turn, observe)?;
            let s = game.player().body.pos;
            for _ in 0..12 {
                step(game, &move_input, observe)?;
                let cur = game.player().body.pos;
                let dx = cur.x - s.x;
                let dz = cur.z - s.z;
                moved = (dx * dx + dz * dz).sqrt() as f32;
                if moved >= 0.05 {
                    break;
                }
            }
            if moved >= 0.05 {
                break;
            }
        }
    }
    if moved < 0.05 {
        return Err(format!("移动探针失败：位移仅 {moved:.4} 格"));
    }

    let broken = breaking(game, observe)?;
    let placed = placing(game, observe)?;
    Ok((moved, broken, placed))
}

/// 寻找准星前方可破坏的已加载实心方块并破坏之。
pub fn break_nearby_block(game: &mut VoxelGame) -> Result<BlockPos, String> {
    breaking(game, &mut |_, _| Ok(()))
}

fn breaking(game: &mut VoxelGame, observe: &mut Observe<'_>) -> Result<BlockPos, String> {
    let sens = game.player().cfg.sensitivity;
    let pitches = [-0.65f32, -0.9, -0.45, -1.1, -0.2];
    for yaw_step in 0..8 {
        for &pitch in &pitches {
            aim_to(
                game,
                yaw_step as f32 * std::f32::consts::FRAC_PI_4,
                pitch,
                sens,
                observe,
            )?;
            let probe = step(game, &FrameInput::default(), observe)?;
            let Some(hit) = probe.target else {
                continue;
            };
            let cell = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            if !game.is_chunk_loaded(cell.chunk()) {
                continue;
            }
            let Some(id) = game.block(cell) else {
                continue;
            };
            let breakable = game
                .registry()
                .def(id)
                .is_some_and(|d| d.solid && d.break_ms != mw_world::block::UNBREAKABLE);
            if !breakable {
                continue;
            }
            let out = step(
                game,
                &FrameInput {
                    attack_held: true,
                    creative_break: true,
                    ..FrameInput::default()
                },
                observe,
            )?;
            if (matches!(out.mining, MiningEvent::Break(_)) || game.block(cell) == Some(AIR))
                && game.block(cell) == Some(AIR)
            {
                return Ok(cell);
            }
        }
    }
    Err("破坏探针失败：附近未找到可破坏的已加载实心方块".to_string())
}

/// 在当前准星附近放置一个方块，返回放置坐标。
pub fn place_nearby_block(game: &mut VoxelGame) -> Result<BlockPos, String> {
    placing(game, &mut |_, _| Ok(()))
}

fn placing(game: &mut VoxelGame, observe: &mut Observe<'_>) -> Result<BlockPos, String> {
    let sens = game.player().cfg.sensitivity;
    let pitches = [-0.65f32, -0.9, -0.45, -1.1, -0.2];
    for yaw_step in 0..8 {
        for &pitch in &pitches {
            aim_to(
                game,
                yaw_step as f32 * std::f32::consts::FRAC_PI_4,
                pitch,
                sens,
                observe,
            )?;
            let out = step(
                game,
                &FrameInput {
                    slot_key: Some(0),
                    use_pressed: true,
                    ..FrameInput::default()
                },
                observe,
            )?;
            if let Some(pos) = out.placed {
                if game.block(pos).is_some_and(|b| b != AIR) {
                    return Ok(pos);
                }
            }
        }
    }
    Err("放置探针失败：未能成功放置方块".to_string())
}

fn aim_to(
    game: &mut VoxelGame,
    target_yaw: f32,
    target_pitch: f32,
    sens: f32,
    observe: &mut Observe<'_>,
) -> Result<(), String> {
    let cur = game.player().look;
    let dyaw = target_yaw - cur.yaw;
    let dpitch = cur.pitch - target_pitch;
    let inv = if sens.abs() > 1e-9 { 1.0 / sens } else { 0.0 };
    step(
        game,
        &FrameInput {
            mouse_delta: Vec2::new(dyaw * inv, dpitch * inv),
            ..FrameInput::default()
        },
        observe,
    )?;
    Ok(())
}
