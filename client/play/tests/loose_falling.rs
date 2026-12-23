//! 单机宿主接线测试：悬空沙块与沙柱经 `Fleet::loose` 加速下落并放回地面，超限时走逐格兜底。
mod kit;
use kit::{cfg, run};
use mw_play::VoxelGame;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, Coord, AIR};

fn step(game: &mut VoxelGame, dt: f32) {
    game.frame(&FrameInput::default(), dt);
}

#[test]
fn sand_falls_ten_blocks_with_acceleration_and_lands() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 240);
    let sand = g.registry().lookup("base:sand").expect("沙已登记");
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as Coord + 2, f.z.floor() as Coord);
    let top = f.y.floor() as Coord + 10;
    let ground = (0..top)
        .rev()
        .map(|y| BlockPos::new(x, y, z))
        .find(|&p| g.block(p).is_some_and(|b| b != AIR))
        .expect("脚下有地面");
    let start = BlockPos::new(x, top, z);
    let rest = BlockPos::new(x, ground.y + 1, z);
    g.set_block(start, sand);

    let mut key = None;
    let mut ys = Vec::new();
    for _ in 0..300 {
        step(&mut g, 1.0 / 60.0);
        if key.is_none() {
            key = g.vehicles().into_iter().next();
            if key.is_some() {
                assert_eq!(g.block(start), Some(AIR), "离地后原格变空气");
            }
        }
        if let Some(k) = key {
            if let Some(pose) = g.vehicle_pose(k) {
                if pose.at[1] > rest.y as f64 + 0.5 && pose.at[1] < top as f64 - 0.01 {
                    ys.push(pose.at[1]);
                }
            } else {
                break;
            }
        }
    }

    assert!(key.is_some(), "沙块应进入附着空间做真实下落");
    assert!(
        ys.len() >= 6,
        "下落途中应采到足够姿态样本，实得 {}",
        ys.len()
    );
    for pair in ys.windows(2) {
        assert!(
            pair[1] <= pair[0],
            "下落高度不应上升：{} -> {}",
            pair[0],
            pair[1]
        );
    }
    let mid = ys.len() / 2;
    let first_half = ys[0] - ys[mid];
    let second_half = ys[mid] - ys[ys.len() - 1];
    assert!(
        second_half > first_half * 1.2,
        "下落应有加速趋势：前半 {first_half:.3}，后半 {second_half:.3}"
    );
    assert_eq!(g.block(start), Some(AIR), "原格保持空气");
    assert_eq!(g.block(rest), Some(sand), "停稳后放回地面格");
    assert!(!g.vehicles().contains(&key.unwrap()), "放回后移除临时空间");
}

#[test]
fn digging_under_sand_column_drops_entire_column_together() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 240);
    let sand = g.registry().lookup("base:sand").unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as Coord + 2, f.z.floor() as Coord);
    let base_y = f.y.floor() as Coord + 5;
    let ground = (0..base_y)
        .rev()
        .map(|y| BlockPos::new(x, y, z))
        .find(|&p| g.block(p).is_some_and(|b| b != AIR))
        .expect("脚下有地面");
    let support = BlockPos::new(x, base_y, z);
    g.set_block(support, stone);
    for dy in 1..=5 {
        g.set_block(BlockPos::new(x, base_y + dy, z), sand);
    }
    run(&mut g, 30);
    assert!(g.vehicles().is_empty(), "有支撑时不离地");
    g.set_block(support, AIR);

    let mut seen_count = 0;
    for _ in 0..30 {
        step(&mut g, 1.0 / 60.0);
        seen_count = seen_count.max(g.vehicles().len());
        if seen_count > 0 {
            for dy in 1..=5 {
                assert_eq!(
                    g.block(BlockPos::new(x, base_y + dy, z)),
                    Some(AIR),
                    "整根沙柱应同时离开世界"
                );
            }
            break;
        }
    }
    assert_eq!(seen_count, 1, "整根沙柱应合并为一个附着空间");
    for _ in 0..360 {
        step(&mut g, 1.0 / 60.0);
        if g.vehicles().is_empty() {
            break;
        }
    }
    assert!(g.vehicles().is_empty(), "整柱应已放回地面");
    for dy in 1..=5 {
        assert_eq!(
            g.block(BlockPos::new(x, ground.y + dy, z)),
            Some(sand),
            "沙柱应完整落回第 {dy} 层"
        );
    }
}

#[test]
fn overflow_falls_back_to_grid_without_getting_stuck() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 240);
    let sand = g.registry().lookup("base:sand").unwrap();
    let f = g.player().body.pos;
    let (ox, oz) = (f.x.floor() as Coord - 8, f.z.floor() as Coord - 8);
    let top = f.y.floor() as Coord + 12;
    // 隔一格放置 144 块独立沙（大于 LOOSE_MOST = 128），前 128 块进刚体，余下走逐格兜底。
    let stone = g.registry().lookup("base:stone").unwrap();
    let mut spots = Vec::new();
    for ix in 0..12 {
        for iz in 0..12 {
            let (x, z) = (ox + ix * 2, oz + iz * 2);
            let floor = BlockPos::new(x, top - 6, z);
            let start = BlockPos::new(x, top, z);
            g.set_block(floor, stone);
            for y in (top - 5)..=top {
                g.set_block(BlockPos::new(x, y, z), AIR);
            }
            g.set_block(start, sand);
            spots.push((start, BlockPos::new(x, top - 5, z)));
        }
    }
    assert!(spots.len() > 128, "实际放置 {} 块沙", spots.len());
    let mut total_vehicles_seen = std::collections::BTreeSet::new();
    let mut landed = 0usize;
    for _ in 0..500 {
        step(&mut g, 1.0 / 60.0);
        total_vehicles_seen.extend(g.vehicles());
        if g.vehicles().is_empty() && spots.iter().all(|(s, _)| g.block(*s) == Some(AIR)) {
            break;
        }
    }
    assert!(
        total_vehicles_seen.len() > mw_fleet::LOOSE_MOST,
        "超限后批应经 defer_loose 重试走刚体而非全部永久逐格下落，实际刚体数 {}",
        total_vehicles_seen.len()
    );
    let mut missed = Vec::new();
    for (start, rest) in &spots {
        assert_eq!(g.block(*start), Some(AIR), "起点 {start:?} 应已落下");
        if g.block(*rest) == Some(sand) {
            landed += 1;
        } else {
            let below = g.block(rest.offset([0, -1, 0]));
            let above = g.block(rest.offset([0, 1, 0]));
            missed.push((*start, *rest, g.block(*rest), below, above));
        }
    }
    assert_eq!(
        landed,
        spots.len(),
        "超限部分经延后重试后应全部落定; 未命中: {missed:?}; 剩余车辆: {}",
        g.vehicles().len()
    );
}

#[test]
fn sand_landing_on_single_torch_breaks_without_drifting() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 240);
    let sand = g.registry().lookup("base:sand").unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    let torch = g.registry().lookup("base:torch_floor").unwrap();
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as Coord + 3, f.z.floor() as Coord);
    let floor_y = f.y.floor() as Coord + 4;
    // 清出空平台并在中心放一根火把，上方 5 格放沙。
    for dx in -1..=1 {
        for dz in -1..=1 {
            g.set_block(BlockPos::new(x + dx, floor_y, z + dz), stone);
            for dy in 1..=7 {
                g.set_block(BlockPos::new(x + dx, floor_y + dy, z + dz), AIR);
            }
        }
    }
    let torch_pos = BlockPos::new(x, floor_y + 1, z);
    let start = BlockPos::new(x, floor_y + 6, z);
    g.set_block(torch_pos, torch);
    g.set_block(start, sand);

    for _ in 0..240 {
        step(&mut g, 1.0 / 60.0);
        if g.vehicles().is_empty() && g.block(start) == Some(AIR) {
            break;
        }
    }
    assert!(g.vehicles().is_empty(), "落到火把上的沙应已拆解清理");
    assert_eq!(g.block(start), Some(AIR));
    assert_eq!(g.block(torch_pos), Some(torch), "火把不得被沙盖掉");
    for dx in -1..=1 {
        for dz in -1..=1 {
            for dy in 1..=3 {
                assert_ne!(
                    g.block(BlockPos::new(x + dx, floor_y + dy, z + dz)),
                    Some(sand),
                    "沙块不得漂移落到火把上方或邻格"
                );
            }
        }
    }
}

#[test]
fn blast_near_floating_sand_keeps_survivors_in_rigid_fall() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 240);
    let sand = g.registry().lookup("base:sand").unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    let charge = g.registry().lookup("base:tnt").unwrap();
    let f = g.player().body.pos;
    let (x, z) = (f.x.floor() as Coord + 4, f.z.floor() as Coord);
    let floor_y = f.y.floor() as Coord + 2;
    for dx in -2..=2 {
        for dz in -2..=2 {
            g.set_block(BlockPos::new(x + dx, floor_y, z + dz), stone);
            for dy in 1..=14 {
                g.set_block(BlockPos::new(x + dx, floor_y + dy, z + dz), AIR);
            }
        }
    }
    // 在炸药上方搭高沙柱并用大帧步（120 ms）跨过爆炸与物理步，验证存活沙块仍走刚体下落。
    let bomb = BlockPos::new(x, floor_y + 4, z);
    g.set_block(bomb, charge);
    for dy in 5..=13 {
        g.set_block(BlockPos::new(x, floor_y + dy, z), sand);
    }
    assert_eq!(g.ignite_charges(&[[bomb.x, bomb.y, bomb.z]], 60), 1);
    let mut saw_rigid = false;
    for _ in 0..80 {
        step(&mut g, 0.12);
        if !g.vehicles().is_empty() {
            saw_rigid = true;
        }
        if saw_rigid && g.vehicles().is_empty() && !g.blast_active() {
            break;
        }
    }
    assert!(saw_rigid, "爆炸破坏部分沙柱后，存活沙块仍应经刚体物理下落");
}
