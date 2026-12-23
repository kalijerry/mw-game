use super::*;
use crate::game::VoxelGame;
use crate::pack::PackConfig;
use mw_mod_structure::{gyro_forge_blueprint, star_forge_blueprint};
use mw_player::Player;
use mw_scene::voxel::models::Models;
use mw_space_walk::Rider;
use mw_world::spectacle::{Spectacle, SpectacleKind};
use mw_world::{Chunk, ChunkPos, ChunkSource, Coord};
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const FORGE: BlockPos = BlockPos::new(100, 4, -40);

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

/// 联机客户端装配，不在本机跑规则。
fn remote() -> VoxelGame {
    let small = mw_stream::StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let (models, packs) = (Models::default(), PackConfig::default());
    VoxelGame::open_remote(&models, Arc::new(Empty), glam::Vec3::ZERO, small, packs).unwrap()
}

fn registry() -> Arc<Registry> {
    static SHARED: OnceLock<Arc<Registry>> = OnceLock::new();
    SHARED.get_or_init(|| remote().registry.clone()).clone()
}

/// 用游戏里实际的姿态转，四个朝向都不能碰到静止的方块。
#[test]
fn turning_parts_never_touch_the_standing_ones() {
    let registry = registry();
    let forge = star_forge_blueprint(&*registry).unwrap();
    let gyro = gyro_forge_blueprint(&*registry).unwrap();
    for (turning, blueprint) in TURNINGS.iter().zip([forge, gyro]) {
        assert_eq!(turning.blueprint, blueprint.id);
        let cells = turning.rotors.iter().map(|r| turning.cells(r, &*registry));
        let parts: Vec<_> = cells.collect::<Option<_>>().unwrap();
        let longest = turning.rotors.iter().map(|r| r.lap_seconds.abs());
        let longest = longest.fold(0.0, f64::max) * 1000.0;
        for facing in Facing::ALL {
            let still: HashSet<[Coord; 3]> = blueprint
                .cells
                .iter()
                .map(|c| FORGE.offset(facing.rotate(c.at)))
                .map(|p| [p.x, p.y, p.z])
                .collect();
            for step in 0..12 {
                let now = longest as u64 * step / 12 + 137 * step;
                let poses = poses(turning, FORGE, facing, now);
                assert_eq!(poses.len(), parts.len());
                for (pose, cells) in poses.iter().zip(&parts) {
                    assert!(cells.len() > 1000);
                    for (cell, _) in cells {
                        for k in 0..8 {
                            let corner = [k & 1, k >> 1 & 1, k >> 2];
                            let inner = [0, 1, 2]
                                .map(|i| f64::from(cell[i]) + 0.01 + 0.98 * f64::from(corner[i]));
                            let at = pose.point_out(inner).map(|v| v.floor() as Coord);
                            assert!(!still.contains(&at), "{} {at:?}", turning.blueprint);
                        }
                    }
                }
            }
        }
    }
}

/// 里面的环挂在外面的环上：外环带着中环的轴走，中环的轴带着内环的轴走。
#[test]
fn inner_rings_ride_on_the_outer_ones() {
    let turning = TURNINGS[GYRO_FORGE];
    for now in [0, 7_300, 41_000] {
        let p = poses(turning, FORGE, Facing::East, now);
        for (child, rotor) in turning.rotors.iter().enumerate().skip(1) {
            let parent = rotor.parent.unwrap();
            let (own, carried) = (p[child].way_out(rotor.axis), p[parent].way_out(rotor.axis));
            assert!((0..3).all(|i| (own[i] - carried[i]).abs() < 1e-9));
        }
    }
}

/// 联机时天仪的环和炉心都照服务端发来的景象画：停着只转，开着才亮，撤了就没有。
#[test]
fn a_remote_gyro_turns_and_glows_as_the_server_says() {
    let mut game = remote();
    let turning = |game: &mut VoxelGame| {
        game.turn_rotors(5_000);
        let seen = game.dim.spaces.rotors.giants.values();
        seen.map(|(g, turners)| (*g, turners.len()))
            .collect::<Vec<_>>()
    };
    let seen = |permille| Spectacle {
        at: FORGE,
        permille,
        radius: 0,
        kind: SpectacleKind::Gyro { turn: 1 },
    };
    let giant = Giant {
        kind: GYRO_FORGE,
        at: FORGE,
        facing: Facing::ALL[1],
    };
    game.set_remote_spectacles(FORGE.chunk(), vec![seen(0)]);
    assert_eq!(turning(&mut game), [(giant, 3)]);
    assert!(game.spectacles().0.is_empty());

    game.set_remote_spectacles(FORGE.chunk(), vec![seen(1000)]);
    assert_eq!(turning(&mut game), [(giant, 3)]);
    assert!(!game.spectacles().0.is_empty());

    game.set_remote_spectacles(FORGE.chunk(), Vec::new());
    assert_eq!(turning(&mut game), []);
}

fn forge(at: BlockPos, facing: Facing) -> Giant {
    Giant {
        kind: STAR_FORGE,
        at,
        facing,
    }
}

struct Nothing;

impl mw_player::VoxelView for Nothing {
    fn medium(&self, _: mw_player::CellVec) -> mw_player::Medium {
        mw_player::Medium::Air
    }
}

#[test]
fn a_person_in_the_way_is_pushed_out_and_never_carried() {
    let registry = registry();
    let mut rotors = Rotors::default();
    let mut rider = Rider::default();
    let formed = [forge(FORGE, Facing::North)];
    rotors.follow(&formed, 0, &registry, None);
    let near: Vec<_> = rotors.nearby().collect();
    assert_eq!(near.len(), TURNINGS[STAR_FORGE].rotors.len());
    let (cell, _) = near[0].space.cells()[0];
    let inner = [cell.x, cell.y, cell.z].map(|v| v as f64 + 0.5);
    let at = near[0].placed.pose.point_out(inner);
    let mut player = Player::new(glam::Vec3::from(at.map(|v| v as f32)), Default::default());
    let start = player.body.pos;
    for frame in 1..120 {
        rotors.follow(&formed, frame * 16, &registry, None);
        let near: Vec<_> = rotors.nearby().collect();
        rider.update(&mut player, &near, &Nothing, &*registry, 0.016);
        assert_eq!(rider.current(), None);
    }
    assert!(player.body.pos.distance(start) > 0.3);
}

#[test]
fn rings_show_when_the_forge_forms_and_go_when_it_breaks() {
    let registry = registry();
    let slots: SlotMap = Arc::new(|t| t as u16);
    let mut rotors = Rotors::default();
    let paint = |rotors: &mut Rotors| {
        let mut out = SpaceDraws::default();
        let outlook = Outlook {
            eye: glam::DVec3::new(FORGE.x as f64, FORGE.y as f64, FORGE.z as f64),
            sight: 1e6,
        };
        rotors.paint(outlook, &mut out);
        out
    };
    rotors.follow(&[], 0, &registry, Some(&slots));
    assert!(rotors.is_empty() && rotors.parts.iter().all(Vec::is_empty));

    // 两座熔炉共用网格，各自都要收到一份。
    let formed = [
        forge(FORGE, Facing::East),
        forge(FORGE.offset([400, 0, 0]), Facing::North),
    ];
    let mut got = BTreeMap::new();
    let start = Instant::now();
    while got.len() < 4 {
        assert!(start.elapsed() < Duration::from_secs(120), "网格一直没建好");
        rotors.follow(&formed, 1000, &registry, Some(&slots));
        for f in paint(&mut rotors).frames {
            if !f.meshes.is_empty() {
                assert!(got.insert(f.id.0, f.meshes.len()).is_none(), "重复上传");
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    // 换维度再回来要重发。
    assert_eq!(rotors.withdraw().len(), 4);
    let back = paint(&mut rotors);
    assert!(back.frames.iter().all(|f| f.cut && !f.meshes.is_empty()));

    rotors.follow(&formed[1..], 2000, &registry, Some(&slots));
    let left = paint(&mut rotors);
    assert_eq!((left.gone.len(), left.frames.len()), (2, 2));
    rotors.follow(&[], 3000, &registry, Some(&slots));
    assert_eq!(paint(&mut rotors).gone.len(), 2);
    assert!(rotors.is_empty());
}
