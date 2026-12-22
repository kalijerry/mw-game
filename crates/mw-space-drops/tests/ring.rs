//! 掉落物在一座转动的大环上：落到环面、跟着转，直接读方块和事先抄下的结果一样。
use mw_drops::{Drops, Field, RADIUS};
use mw_motion::{Pose, Quat};
use mw_ring::RingShape;
use mw_space::{Grid, Placed};
use mw_space_drops::{Deck, Gathered, Ground};
use mw_space_store::{Space, Wrap};
use mw_world::{BlockDef, BlockId, BlockPos, Chunk, Registry, World, AIR};

const DT: f32 = 1.0 / 20.0;
const KEY: u32 = 0;

struct Site {
    registry: Registry,
    rock: BlockId,
    ring: Space,
    world: World,
}

fn site() -> Site {
    let mut registry = Registry::new();
    let rock = registry.register(BlockDef::solid("t:rock", 1)).unwrap();
    let mut ring = Space::looped(Wrap::new(480, 80).unwrap());
    for u in 0..480 {
        for s in 0..80 {
            ring.set(BlockPos::new(u, -1, s), rock);
        }
    }
    Site {
        registry,
        rock,
        ring,
        world: World::new(),
    }
}

/// 环心在离地很高的地方，已经转过 `angle`。
fn placed(angle: f64) -> Placed {
    Placed {
        grid: Grid::Ring(RingShape::standard()),
        pose: Pose {
            at: [10.5, 300.0, -7.0],
            turn: Quat::about([0.0, 0.0, 1.0], angle),
            ..Pose::REST
        },
    }
}

fn narrow(p: [f64; 3]) -> [f32; 3] {
    p.map(|v| v as f32)
}

/// 推进 `steps` 步，环每步转一点。`copied` 为真时先抄下再推进。
fn run(site: &Site, drops: &mut Drops, angle: &mut f64, steps: u32, copied: bool) {
    for _ in 0..steps {
        *angle += std::f64::consts::TAU / 240.0 * f64::from(DT);
        let decks = [Deck {
            key: KEY,
            space: &site.ring,
            placed: placed(*angle),
        }];
        let ground = Ground {
            world: &site.world,
            registry: &site.registry,
            decks: &decks,
        };
        if copied {
            let near = drops.iter().map(|d| (d.space, d.pos, d.vel));
            let field = Gathered::around(&ground, near, DT);
            drops.tick(DT, &field, &|_| 64);
        } else {
            drops.tick(DT, &ground, &|_| 64);
        }
    }
}

#[test]
fn thrown_items_land_on_the_ring_all_the_way_round_and_ride_along() {
    let site = site();
    for copied in [false, true] {
        // 内侧和外侧的路中间，各取底部、侧面、顶部。
        for s in [10.5, 50.5] {
            for u in [0.0, 60.0, 120.0, 180.0, 240.0, 300.0, 360.0, 420.0] {
                let mut angle = 0.3;
                let deck = placed(angle);
                let eye = [u + 0.5, 1.42, s];
                let ahead = deck.turn_at(eye).apply([5.0, 1.5, 0.0]);
                let mut drops = Drops::new();
                drops.spawn(narrow(deck.point_out(eye)), narrow(ahead), 1, 1, 0.0);
                run(&site, &mut drops, &mut angle, 60, copied);
                let d = *drops.iter().next().unwrap();
                let case = format!("{copied} {s} {u} {d:?}");
                assert_eq!(d.space, Some(KEY), "{case}");
                assert!((d.pos[1] - RADIUS).abs() < 0.6, "没落到环面：{case}");
                let went = (d.pos[0] - eye[0] as f32).rem_euclid(480.0);
                assert!((1.0..6.0).contains(&went), "没朝丢的方向去：{case}");
                assert!((d.pos[2] - s as f32).abs() < 0.2, "{case}");
                // 停下以后格子坐标不再变，环带着它走。
                let before = placed(angle).point_out(d.pos.map(f64::from));
                run(&site, &mut drops, &mut angle, 200, copied);
                let rest = *drops.iter().next().unwrap();
                assert_eq!(rest.pos, d.pos, "{case}");
                let after = placed(angle).point_out(rest.pos.map(f64::from));
                let moved: f64 = (0..3).map(|i| (after[i] - before[i]).powi(2)).sum();
                assert!(moved.sqrt() > 10.0, "环没带着它走：{case}");
            }
        }
    }
}

#[test]
fn items_inside_the_floor_come_up_and_far_or_propped_ones_stay_in_the_world() {
    let mut site = site();
    let deck = placed(0.0);
    let boards = |site: &Site, inner: [f64; 3]| {
        let decks = [Deck {
            key: KEY,
            space: &site.ring,
            placed: deck,
        }];
        let ground = Ground {
            world: &site.world,
            registry: &site.registry,
            decks: &decks,
        };
        ground.board(narrow(deck.point_out(inner)), [0.0; 3])
    };
    let sunk = boards(&site, [30.5, -0.5, 10.5]).unwrap();
    assert!(sunk.pos[1] >= RADIUS && sunk.pos[1] < 0.6, "{sunk:?}");
    assert!(boards(&site, [30.5, 11.5, 10.5]).is_some());
    assert!(boards(&site, [30.5, 12.5, 10.5]).is_none());
    // 同一处下面有主世界的地面，就落在那里。
    let spot = deck.point_out([30.5, 5.0, 10.5]).map(|v| v.floor() as i32);
    let below = BlockPos::new(spot[0], spot[1] - 2, spot[2]);
    site.world.insert_chunk(below.chunk(), Chunk::filled(AIR));
    assert!(boards(&site, [30.5, 5.0, 10.5]).is_some());
    site.world.set_block(below, site.rock);
    assert!(boards(&site, [30.5, 5.0, 10.5]).is_none());
}

#[test]
fn an_item_on_a_ring_nobody_knows_waits_where_it_is_and_is_saved_with_its_ring() {
    let site = site();
    let deck = placed(0.0);
    let mut drops = Drops::new();
    let start = narrow(deck.point_out([100.5, 2.0, 10.5]));
    drops.spawn_with(start, [0.0; 3], 1, 7, 3, 0.0);
    drops.spawn([0.5, 90.0, 0.5], [0.0; 3], 1, 1, 0.0);
    let mut angle = 0.0;
    run(&site, &mut drops, &mut angle, 5, false);
    let mut back = Drops::new();
    back.restore(&drops.to_bytes()).unwrap();
    assert!(back.iter().eq(drops.iter()));
    assert_eq!(back.iter().next().unwrap().space, Some(KEY));
    let ground = Ground {
        world: &site.world,
        registry: &site.registry,
        decks: &[],
    };
    let was = back.iter().next().unwrap().pos;
    back.tick(DT, &ground, &|_| 64);
    assert_eq!(back.iter().next().unwrap().pos, was);
    let bytes = drops.to_bytes();
    assert!(Drops::new().restore(&bytes[..bytes.len() - 1]).is_err());
}
