//! 十万格钢甲船的无窗口键鼠放拆，经进程内权威服务核对回执与船身修订。

use glam::Vec3;
use mw_net_glue::Stepper;
use mw_network::authority::{create_world_with, NewWorldSpec};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, ChunkPos, Coord, AIR};
use std::path::Path;

const CORE: [Coord; 3] = [0, 25, -4];
const ARMOR: &str = "base:steel_hull_riveted:x";
const DECK: &str = "base:planks";
const ENGINE: &str = "base:vehicle_engine";
const PROPELLER: &str = "base:vehicle_propeller";
const WIDTH: Coord = 60;
const LENGTH: Coord = 84;
const DEPTH: Coord = 20;

fn open_flat(dir: &Path) -> Stepper {
    let spec = NewWorldSpec {
        preset: "flat".into(),
        ..NewWorldSpec::new(2026)
    };
    create_world_with(dir, &spec).unwrap();
    let view = StreamConfig {
        radius_h: 4,
        radius_v: 1,
        threads: 2,
        ..Default::default()
    };
    let mut b = Stepper::open(dir, view).unwrap();
    b.beats(20).unwrap();
    b
}

fn hull() -> impl Iterator<Item = ([Coord; 3], &'static str)> {
    (-WIDTH / 2..WIDTH / 2).flat_map(|x| {
        (-LENGTH / 2..LENGTH / 2).flat_map(move |z| {
            (-DEPTH..0).map(move |y| {
                let armor = y == -DEPTH
                    || x == -WIDTH / 2
                    || x == WIDTH / 2 - 1
                    || z == -LENGTH / 2
                    || z == LENGTH / 2 - 1;
                let block = match [x, y, z] {
                    [0, -2, z] if z == LENGTH / 2 - 1 => PROPELLER,
                    [0, -2, z] if z == LENGTH / 2 - 2 => ENGINE,
                    _ if armor => ARMOR,
                    _ => DECK,
                };
                ([x, y, z], block)
            })
        })
    })
}

fn stage_ship(b: &mut Stepper) {
    let origin = b.at(0, 0, 0);
    let core = BlockPos::new(origin.x + CORE[0], origin.y + CORE[1], origin.z + CORE[2]);
    let hull_lo = BlockPos::new(core.x - WIDTH / 2, core.y - DEPTH, core.z - LENGTH / 2);
    let hull_hi = BlockPos::new(core.x + WIDTH / 2 - 1, core.y - 1, core.z + LENGTH / 2 - 1);
    let lo = hull_lo.offset([-2, -2, -2]).chunk();
    let hi = hull_hi.offset([2, 4, 2]).chunk();
    let (filled_lo, filled_hi) = (hull_lo.chunk(), hull_hi.chunk());
    b.net
        .stage(move |scene| {
            for ([x, y, z], block) in hull() {
                scene
                    .put([core.x + x, core.y + y, core.z + z], block)
                    .unwrap();
            }
            scene
                .put([core.x, core.y, core.z], "base:vehicle_core")
                .unwrap();

            // 船体外边的区块也要供归集和物理读取。布景只放一格空气来备齐它们。
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    for z in lo.z..=hi.z {
                        if (filled_lo.x..=filled_hi.x).contains(&x)
                            && (filled_lo.y..=filled_hi.y).contains(&y)
                            && (filled_lo.z..=filled_hi.z).contains(&z)
                        {
                            continue;
                        }
                        let p = ChunkPos::new(x, y, z).origin().offset([0, 8, 0]);
                        scene.put([p.x, p.y, p.z], "base:air").unwrap();
                    }
                }
            }
        })
        .unwrap();
    eprintln!("船坞已布置，驾驶座在 {core:?}");

    let [x, y, z] = [
        core.x as f64 + 0.5,
        core.y as f64 + 0.05,
        core.z as f64 + 3.5,
    ];
    b.command(format!("/tp {x} {y} {z}"), |b| {
        (b.game.player().body.pos.y - y).abs() < 0.25
    })
    .unwrap();

    let core_id = b.block_id("base:vehicle_core");
    let plank = b.block_id(DECK);
    let underfoot = core.offset([0, -1, 3]);
    b.until("驾驶座和脚下甲板到齐", |b| {
        b.game.block(core) == Some(core_id) && b.game.block(underfoot) == Some(plank)
    })
    .unwrap_or_else(|e| {
        panic!(
            "{e}：驾驶座 {:?}，脚下 {:?}，玩家 {:?}",
            b.game.block(core),
            b.game.block(underfoot),
            b.game.player().body.pos
        )
    });
    b.aim(CORE.map(|v| v as f32 + 0.5));
    assert_eq!(
        b.target.map(|hit| hit.cell.to_array()),
        Some([core.x, core.y, core.z])
    );
    b.click().unwrap();
    eprintln!("右键出发回执：{:?}", b.net.outcomes);
    b.until("整船分页收齐并坐上驾驶位", |b| {
        b.game.driving().is_some()
    })
    .unwrap_or_else(|e| panic!("{e}：{:?}，{:?}", b.notices, b.net.told));
    assert_eq!(b.game.vehicles().len(), 1, "附近只有刚造出的船");
    b.until("驾驶座和身前甲板已从原位置搬走", |b| {
        [core, core.offset([0, -1, -3])]
            .into_iter()
            .all(|p| b.game.block(p) == Some(AIR))
    })
    .unwrap();
}

fn aim_at_deck(b: &mut Stepper, point: [f32; 3], cell: [Coord; 3]) {
    let key = b.game.vehicles()[0];
    let origin = b.at(0, 0, 0);
    let origin = Vec3::new(origin.x as f32, origin.y as f32, origin.z as f32);
    let at = b.game.deck_point(key.0, point).unwrap().as_vec3() - origin;
    b.aim(at.to_array());
    let hit = b.game.space_aim().expect("准星命中船上方块");
    assert_eq!((hit.space, hit.cell), (key.0, cell));
}

fn revision(b: &Stepper) -> Option<u64> {
    let key = *b.game.vehicles().first()?;
    b.game
        .vehicle_ask()?
        .known
        .into_iter()
        .find_map(|(id, revision)| (id == key.0).then_some(revision))
}

fn assert_edit_reply(b: &mut Stepper, from: u64) {
    b.settle().unwrap();
    assert!(!b.net.outcomes.is_empty(), "必须有方块操作回执");
    assert!(
        b.net.outcomes.values().all(Result::is_ok),
        "方块操作被拒：{:?}，提示：{:?}",
        b.net.outcomes,
        b.notices
    );
    b.until("权威船身修订已到达", |b| {
        revision(b).is_some_and(|rev| rev > from)
    })
    .unwrap();
    b.net.outcomes.clear();
}

#[test]
fn large_ironclad_accepts_mouse_build_and_mining() {
    let temp = tempfile::tempdir().unwrap();
    let mut b = open_flat(&temp.path().join("world"));
    stage_ship(&mut b);
    let key = b.game.vehicles()[0];
    let core = b.block_id("base:vehicle_core");
    assert_eq!(b.game.space_block(key, BlockPos::new(0, 0, 0)), Some(core));
    let plank = b.block_id(DECK);
    let ids = [ARMOR, DECK, ENGINE, PROPELLER].map(|name| (name, b.block_id(name)));
    let received = hull()
        .filter(|&([x, y, z], name)| {
            let expected = ids.iter().find(|(key, _)| *key == name).unwrap().1;
            b.game.space_block(key, BlockPos::new(x, y, z)) == Some(expected)
        })
        .count();
    assert_eq!(received, 100_800, "船体方块全部收到，另有一格驾驶核心");
    eprintln!("已收到 100801 格钢甲船");

    b.hold("plank", 2).unwrap();
    b.beats(3).unwrap();
    b.net.outcomes.clear();
    let at = BlockPos::new(0, 0, -3);
    let from = revision(&b).unwrap();
    aim_at_deck(&mut b, [0.5, -0.02, -2.5], [0, -1, -3]);
    b.click().unwrap();
    assert_edit_reply(&mut b, from);
    assert_eq!(b.game.space_block(key, at), Some(plank));
    b.until("右键放下一格扣掉一份木板", |b| {
        b.count("plank") == 1
    })
    .unwrap();

    let from = revision(&b).unwrap();
    aim_at_deck(&mut b, [0.5, 0.5, -2.5], [at.x, at.y, at.z]);
    let dug = (0..120).any(|_| {
        b.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        b.game.space_block(key, at) == Some(AIR)
    });
    assert!(dug, "鼠标左键应能挖掉刚放的方块：{:?}", b.notices);
    assert_edit_reply(&mut b, from);
    assert_eq!(b.game.space_block(key, at), Some(AIR));
    eprintln!("热键选格、鼠标瞄准、右键放置和按住左键拆除均收到权威回执");
}
