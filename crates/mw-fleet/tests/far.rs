//! 离世界原点很远时，载具和近处开起来一样。
mod common;
mod slow_line;

use common::Yard;
use mw_fleet::{Fleet, Heading, Tune};
use mw_motion::Pose;
use mw_world::{BlockAccess, BlockId, BlockPos, Chunk, ChunkPos, Coord, AIR, WORLD_LIMIT};
use slow_line::{apart, go, still, Line};

/// 几处远的地方：刚出单精度的准头、快到 32 位尽头，64 位时再加世界边上。
fn places() -> Vec<Coord> {
    let mut all = vec![40_960, 300_032, 16_777_216, 2_147_000_320, -2_147_000_320];
    let edge = WORLD_LIMIT / 1024 * 1024 - 1024 * 64;
    if let Some(edge) = mw_world::from_i64(edge) {
        all.extend([edge, -edge]);
    }
    all
}

/// 开一段、拐弯、停下，返回相对场地的姿态。
fn drive(at: Coord) -> Pose {
    let mut y = Yard::at([at, -at]);
    let core = y.car(y.home);
    let key = y.launch(core, Heading::East).expect("能出发");
    y.run(1.0);
    y.fleet.control(key, go(1.0, 0.0));
    y.run(2.0);
    y.fleet.control(key, go(0.6, -0.8));
    y.run(1.0);
    y.fleet.control(key, still());
    y.run(3.0);
    let pose = y.fleet.pose(key).unwrap();
    let to = [pose.at[0] - at as f64, pose.at[1], pose.at[2] + at as f64];
    Pose { at: to, ..pose }
}

#[test]
fn a_car_drives_the_same_far_away() {
    let near = drive(0);
    assert!(apart(near.at, [5.0, 5.0, 5.0]) > 15.0, "{near:?}");
    for at in places() {
        let far = drive(at);
        let off = apart(near.at, far.at);
        println!("{at}：差 {off:.4} 格");
        assert!(off < 0.3, "{at}：差 {off} 格");
    }
}

#[test]
fn it_parks_on_the_grid_and_comes_back_from_a_save() {
    for at in places() {
        let mut y = Yard::at([at, -at]);
        let before = y.count();
        let core = y.car(y.home);
        let blocks = y.count();
        let key = y.launch(core, Heading::North).unwrap();
        y.run(1.0);
        assert_eq!(y.count(), before);
        let was = y.fleet.pose(key).unwrap();
        y.fleet.write_notes_at(&mut y.spaces, y.ms, "base:main");
        let mut back = Fleet::new(Tune::default());
        assert!(back
            .restore_in(&y.spaces, &y.catalog, "base:main")
            .is_empty());
        assert_eq!(back.pose(key).unwrap(), was, "存档不丢位置");
        y.fleet = back;
        y.run(1.0);
        let now = y.fleet.pose(key).unwrap();
        assert!(apart(was.at, now.at) < 0.1, "{at}：重开后挪了");
        let landed = y.park(key).unwrap();
        assert_eq!((landed.x, landed.z), (y.home.x, y.home.z));
        assert_eq!(y.count(), blocks);
    }
}

#[test]
fn what_breaks_off_falls_where_it_broke() {
    for at in [0].into_iter().chain(places()) {
        let mut y = Yard::at([at, -at]);
        // 没有轮子垫着的一块玻璃，核心压在上面。
        let core = y.home.offset([0, 38, 0]);
        y.set(core, y.id("base:vehicle_core"));
        for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            y.set(core.offset([dx, -1, dz]), y.id("base:glass"));
        }
        y.launch(core, Heading::North).unwrap();
        y.fleet.tune_mut().break_ground = true;
        let out = y.run(5.0);
        assert!(!out.lost.is_empty(), "{at}：三十八格高摔下来没坏");
        let home = [y.home.x, y.home.y, y.home.z].map(|v| v as f64);
        for l in &out.lost {
            assert!(apart(l.at, home) < 30.0, "{at}：掉在 {:?}", l.at);
        }
        for p in &out.ground {
            assert!((p.x - y.home.x).abs() < 30 && (p.z - y.home.z).abs() < 30);
        }
    }
}

#[test]
fn digging_the_ground_away_wakes_a_parked_car() {
    let mut y = Yard::at([2_147_000_320, 0]);
    let core = y.car(y.home);
    let key = y.launch(core, Heading::North).unwrap();
    y.run(6.0);
    let was = y.fleet.pose(key).unwrap().at;
    for (dx, dz) in (-5..=5).flat_map(|x| (-5..=5).map(move |z| (x, z))) {
        y.set(y.home.offset([dx, -2, dz]), AIR);
        y.set(y.home.offset([dx, -3, dz]), AIR);
    }
    y.run(2.0);
    let fell = was[1] - y.fleet.pose(key).unwrap().at[1];
    assert!(fell > 1.5, "只落了 {fell} 格");
}

#[test]
fn a_slow_line_is_as_smooth_far_away() {
    for at in [2_147_000_320, -300_032] {
        let mut l = Line::with(Yard::at([at, at]), 125, 60);
        l.run(2.0, go(0.0, 0.0));
        l.most = 0.0;
        l.run(2.0, go(1.0, 0.0));
        l.run(1.0, go(1.0, 0.8));
        l.run(1.0, go(-1.0, 0.0));
        assert!(l.most < 0.12, "{at}：一帧跳了 {} 格", l.most);
        l.run(4.0, still());
        let off = apart(l.mine(), l.truth());
        assert!(off < 0.1, "{at}：停下后差 {off} 格");
    }
}

/// 一望无际的平地。
struct Plain {
    earth: Chunk,
    sky: Chunk,
}

impl BlockAccess for Plain {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        Some(self.chunk_ref(p.chunk())?.get(p.local()))
    }
    fn chunk_ref(&self, p: ChunkPos) -> Option<&Chunk> {
        Some(if p.y < 0 { &self.earth } else { &self.sky })
    }
}

/// 从近处一直开到该换区域的地方，换的那一下不顿、不跳。
#[test]
fn crossing_into_another_region_is_seamless() {
    let mut y = Yard::at([32_000, 0]);
    let home = y.home;
    let core = y.car(home);
    let key = y.launch(core, Heading::East).unwrap();
    // 场地太小，换成平地接着开。
    let plain = Plain {
        earth: Chunk::filled(y.id("base:grass")),
        sky: Chunk::filled(AIR),
    };
    y.fleet.control(key, go(1.0, 0.0));
    let step = |y: &mut Yard| {
        y.ms += 50;
        y.fleet.step(&plain, &mut y.spaces, &y.catalog, y.ms);
        y.fleet.pose(key).unwrap()
    };
    for _ in 0..200 {
        step(&mut y);
    }
    let mut was = y.fleet.pose(key).unwrap();
    let mut slow = f64::MAX;
    // 新开的区域原点在 31744，走满 32768 格才换；一路上每步都查。
    for _ in 0..60_000 {
        let now = step(&mut y);
        let guess = std::array::from_fn(|i| was.at[i] + was.velocity[i] * 0.05);
        assert!(apart(guess, now.at) < 0.1, "{was:?} 到 {now:?}");
        slow = slow.min(now.velocity[0]);
        was = now;
        if now.at[0] > 31_744.0 + 32_768.0 + 200.0 {
            break;
        }
    }
    println!("到 {:?}，最慢每秒 {slow:.2} 格", was.at);
    assert!(
        was.at[0] > 31_744.0 + 32_768.0 + 100.0,
        "没开到：{:?}",
        was.at
    );
    assert!(slow > was.velocity[0] * 0.95, "换区域时慢了：{slow}");
}

/// 在将近一千亿格处跨区域行驶：无卡顿、无跳变，换区域后能照常停回方块。
#[test]
fn crossing_regions_at_the_far_edge_is_seamless() {
    let start_x: Coord = WORLD_LIMIT / 1024 * 1024 - 1024 * 100;
    let mut y = Yard::at([start_x, -start_x]);
    let home = y.home;
    let core = y.car(home);
    let key = y.launch(core, Heading::East).unwrap();
    let plain = Plain {
        earth: Chunk::filled(y.id("base:grass")),
        sky: Chunk::filled(AIR),
    };
    y.fleet.control(key, go(1.0, 0.0));
    let step = |y: &mut Yard| {
        y.ms += 50;
        y.fleet.step(&plain, &mut y.spaces, &y.catalog, y.ms);
        y.fleet.pose(key).unwrap()
    };
    for _ in 0..200 {
        step(&mut y);
    }
    let origin_x = (home.x as f64 / 1024.0).trunc() * 1024.0;
    let mut was = y.fleet.pose(key).unwrap();
    let mut slow = f64::MAX;
    for _ in 0..60_000 {
        let now = step(&mut y);
        let guess = std::array::from_fn(|i| was.at[i] + was.velocity[i] * 0.05);
        assert!(apart(guess, now.at) < 0.1, "{was:?} 到 {now:?}");
        slow = slow.min(now.velocity[0]);
        was = now;
        if now.at[0] > origin_x + 32_768.0 + 200.0 {
            break;
        }
    }
    assert!(
        was.at[0] > origin_x + 32_768.0 + 100.0,
        "没跨过区域边界：{:?}",
        was.at
    );
    assert!(slow > was.velocity[0] * 0.95, "换区域时慢了：{slow}");

    // 换区域后拉手刹停稳，并能在新区域正常停回方块。
    y.fleet.control(key, still());
    for _ in 0..200 {
        step(&mut y);
    }
    let stopped = y.fleet.pose(key).unwrap().at;
    let [cx, cz] = [
        (stopped[0].floor() as Coord).div_euclid(16),
        (stopped[2].floor() as Coord).div_euclid(16),
    ];
    for dx in -2..=2 {
        for dz in -2..=2 {
            for dy in -1..=2 {
                let p = ChunkPos::new(cx + dx, dy, cz + dz);
                let chunk = if dy < 0 { &plain.earth } else { &plain.sky };
                y.world.insert_chunk(p, chunk.clone());
            }
        }
    }
    let landed = y.park(key).expect("跨区域后应能停回方块");
    assert!(
        (landed.x - stopped[0].floor() as Coord).abs() <= 4
            && (landed.z - stopped[2].floor() as Coord).abs() <= 4,
        "停回位置不对：{landed:?} vs {stopped:?}"
    );
}
