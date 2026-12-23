//! 指挥台的工程单位（单机宿主）：工程车开过去干活、走开后远处工地照常施工。

use mw_command::Area;
use mw_crew::{Job, DEPOT_BLOCK};
use mw_items::PlayerInv;
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry, Coord, AIR};

fn world() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    for _ in 0..200 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g
}

#[test]
fn a_ground_truck_drives_over_and_digs() {
    let mut g = world();
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x, feet.y + 6.0, feet.z].map(|v| v.floor() as Coord);
    let registry = |g: &VoxelGame, name: &str| g.registry().lookup(name).unwrap();
    let (depot, dirt) = (registry(&g, DEPOT_BLOCK), registry(&g, "base:dirt"));
    // 搭一块平台：下面一层实土，上面清空。
    for dx in -4..14 {
        for dz in -4..5 {
            for dy in 0..48 {
                let id = if dy == 0 { dirt } else { AIR };
                g.set_block(BlockPos::new(x + coord(dx), y - 1 + dy, z + coord(dz)), id);
            }
        }
    }
    g.set_block(BlockPos::new(x, y, z), depot).unwrap();
    let area = Area::drag([x + 9, z - 1], [x + 11, z + 1]);
    for cx in 9..12 {
        for cz in -1..2 {
            g.set_block(BlockPos::new(x + coord(cx), y, z + coord(cz)), dirt);
        }
    }
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    assert_eq!(g.crew_order([x, y, z], &[(area, Job::Dig(1))], None), 9);
    g.crew_tick(100, &mut s);
    let start = g.crew_trucks().map(|t| t.0).collect::<Vec<_>>();
    assert!(!start.is_empty(), "工程车停在地面上");
    let mut moved = false;
    for _ in 0..200 {
        g.crew_tick(100, &mut s);
        moved |= g
            .crew_trucks()
            .zip(&start)
            .any(|(t, a)| t.0.distance(*a) > 3.0);
    }
    assert!(moved, "工程车开过去干活");
    assert_eq!(g.crew_remaining(), 0);
    for cx in 9..12 {
        assert_eq!(g.block(BlockPos::new(x + coord(cx), y, z)), Some(AIR));
    }
}

#[test]
fn a_far_site_stays_loaded_until_it_is_finished() {
    let mut g = world();
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x + 240., feet.y + 6.0, feet.z].map(|v| v.floor() as Coord);
    let registry = |g: &VoxelGame, name: &str| g.registry().lookup(name).unwrap();
    let (depot, dirt) = (registry(&g, DEPOT_BLOCK), registry(&g, "base:dirt"));
    let target = BlockPos::new(x + 5, y, z);
    let frames = |g: &mut VoxelGame, s: &mut Survival<'_>, n: usize| {
        for _ in 0..n {
            g.frame(&FrameInput::default(), 0.016);
            g.crew_tick(50, s);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    g.watch_at(Some(glam::DVec3::new(x as f64, y as f64, z as f64)));
    for _ in 0..2000 {
        frames(&mut g, &mut s, 1);
        // 工程仓和工地跨着两个区块，都载入了才能放。
        if g.block(BlockPos::new(x, y, z)).is_some() && g.block(target).is_some() {
            break;
        }
    }
    g.set_block(BlockPos::new(x, y, z), depot).unwrap();
    g.set_block(target, dirt).unwrap();
    let area = Area::drag([x + 5, z], [x + 5, z]);
    let top = |g: &VoxelGame| g.surface_below(x + 5, z, y + 10, 20);
    assert_eq!(top(&g), Some(y));

    // 关着开关走开：工地卸掉，活停在那里。
    g.set_keeps_sites(false);
    assert_eq!(g.crew_order([x, y, z], &[(area, Job::Dig(1))], None), 1);
    g.watch_at(None);
    frames(&mut g, &mut s, 100);
    assert_eq!(g.block(target), None, "远处区块应当已经卸载");
    assert_eq!(g.crew_remaining(), 1);

    g.set_keeps_sites(true);
    for _ in 0..3000 {
        frames(&mut g, &mut s, 1);
        if g.crew_remaining() == 0 {
            break;
        }
    }
    assert_eq!(g.crew_remaining(), 0, "人走开后工地没有继续施工");
    // 做完后不再占着内存。
    frames(&mut g, &mut s, 100);
    assert_eq!(g.held_site_chunks(), 0);
}
