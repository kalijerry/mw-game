//! 新世界里生成的地下遗迹：宝箱撬开装一次货，档案柜报矿床并记进本人路标。
use crate::{creative, view};
use mw_net_glue::Stepper;
use mw_play::RemoteCmd;
use mw_ruins::{ruin_anchors_in, RuinConfig, ARCHIVE_BLOCK, CHEST_BLOCK};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord, AIR};
use mw_worldgen::terrain::LayeredTerrain;

const SEED: i64 = 2026;

/// 建新世界，飞到第一处遗迹上方，返回该遗迹里名为 `name` 的方块，按高度、x、z 升序。
fn at_ruin(tmp: &tempfile::TempDir, name: &str) -> (Stepper, Vec<BlockPos>) {
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, SEED).unwrap();
    let cfg = StreamConfig {
        radius_v: 4,
        ..view()
    };
    let mut b = Stepper::open(&dir, cfg).unwrap();
    let height = LayeredTerrain::default();
    let a = ruin_anchors_in(&RuinConfig::default(), SEED, &height, [-700; 2], [700; 2])[0];
    creative(&mut b);
    b.game.allow_flight(true);
    b.game.set_flying(true);
    let top = a.surface + 2;
    let line = format!("/tp {} {top} {}", a.x as f64 + 0.5, a.z as f64 + 0.5);
    b.command(line, |b| {
        (b.game.player().body.pos.y - top as f64).abs() < 1.0
    })
    .unwrap();
    let mut cells = Vec::new();
    for y in a.surface - 24..a.surface {
        for x in a.x - 9..=a.x + 9 {
            for z in a.z - 9..=a.z + 9 {
                cells.push(BlockPos::new(x as Coord, y as Coord, z as Coord));
            }
        }
    }
    b.until("遗迹区块到齐", |b| {
        cells.iter().all(|&p| b.game.block(p).is_some())
    })
    .unwrap();
    let id = b.block_id(name);
    cells.retain(|&p| b.game.block(p) == Some(id));
    (b, cells)
}

/// 飞到紧挨 `at` 的空处，保证服务端看得见、够得着。
fn stand_by(b: &mut Stepper, at: BlockPos) {
    let side = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]]
        .into_iter()
        .map(|d| at.offset(d))
        .find(|&p| b.game.block(p) == Some(AIR) && b.game.block(p.offset([0, 1, 0])) == Some(AIR))
        .expect("旁边应有站人的空处");
    let (x, y, z) = (side.x as f64 + 0.5, side.y, side.z as f64 + 0.5);
    b.command(format!("/tp {x} {y} {z}"), |b| {
        let p = b.game.player().body.pos;
        (p.x - x).abs() < 0.1 && (p.z - z).abs() < 0.1
    })
    .unwrap();
    b.beats(5).unwrap();
}

fn use_on(b: &mut Stepper, at: BlockPos) {
    let pos = [at.x, at.y, at.z];
    b.net.command(RemoteCmd::ToolUse { pos }).unwrap();
    b.settle().unwrap();
    b.beats(2).unwrap();
}

#[test]
fn a_new_world_has_archive_cabinets_that_mark_the_map() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut b, found) = at_ruin(&tmp, ARCHIVE_BLOCK);
    assert_eq!(found.len(), 3, "第 1、3、4 层各一个");
    stand_by(&mut b, found[2]);
    let heard = b.net.told.len();
    use_on(&mut b, found[2]);
    b.until("档案内容", |b| b.net.told.len() >= heard + 4)
        .unwrap();
    let notes = &b.net.told[heard..];
    assert_eq!(notes.len(), 4, "一行标题加三处矿床：{notes:?}");
    let seen = b.net.replies.len();
    b.command("/waypoint list".into(), |b| b.net.replies.len() > seen)
        .unwrap();
    let (ok, list) = &b.net.replies[seen];
    assert!(ok, "{list}");
    assert_eq!(list.matches("矿床 ").count(), 3, "{list}");
}

#[test]
fn a_new_world_generates_ruins_and_their_chests_open_with_loot_once() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut b, found) = at_ruin(&tmp, CHEST_BLOCK);
    let at = *found.last().expect("遗迹里有宝箱");
    stand_by(&mut b, at);
    use_on(&mut b, at);
    b.until("换成普通箱子", |b| {
        b.game.block(at) == Some(b.block_id("base:chest"))
    })
    .unwrap();
    let total = |b: &mut Stepper| {
        b.sync(at).unwrap();
        let data = b.chest(at).unwrap().expect("那里应是箱子");
        b.game.install_remote_chest(at, &data).unwrap();
        let chest = b.game.chest_at(at).expect("那里应是箱子");
        let n = chest.read().unwrap().total();
        n
    };
    let first = total(&mut b);
    assert!(first > 0);
    // 只开一次：再右键不重装。
    use_on(&mut b, at);
    assert_eq!(total(&mut b), first);
}
