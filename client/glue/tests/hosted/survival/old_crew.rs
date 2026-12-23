//! 指挥台的工程单位：工程车开过去干活（自旧单机用例迁来）。
use crate::{creative, world};
use mw_command::{Area, POST_BLOCK};
use mw_crew::{Job, Order, DEPOT_BLOCK};
use mw_world::{BlockPos, AIR};

#[test]
fn a_ground_truck_drives_over_and_digs() {
    let mut w = world(101);
    let b = &mut w.bench;
    creative(b);
    // 搭一块平台：下面一层实土，上面清空。
    for dx in -4..14 {
        for dz in -4..5 {
            b.set([dx, 5, dz], "base:dirt").unwrap();
            for dy in 6..53 {
                if b.game.block(b.at(dx, dy, dz)).is_some_and(|id| id != AIR) {
                    b.set([dx, dy, dz], "base:air").unwrap();
                }
            }
        }
    }
    // 指挥台和工程仓摆上台面，人站到台前。
    b.set([0, 6, -2], POST_BLOCK).unwrap();
    b.set([0, 6, 0], DEPOT_BLOCK).unwrap();
    for x in 9..12 {
        for z in -1..2 {
            b.set([x, 6, z], "base:dirt").unwrap();
        }
    }
    let (depot, post) = (b.at(0, 6, 0), b.at(0, 6, -2));
    let stand = [depot.x as f64 - 1.5, depot.y as f64, depot.z as f64 - 1.5];
    let line = format!("/tp {} {} {}", stand[0], stand[1], stand[2]);
    b.command(line, |b| {
        let at = b.game.player().body.pos.to_array();
        (0..3).all(|k| (f64::from(at[k]) - stand[k]).abs() < 0.6)
    })
    .unwrap();
    b.beats(10).unwrap();

    let (from, to) = (b.at(9, 6, -1), b.at(11, 6, 1));
    let area = Area::drag([from.x, from.z], [to.x, to.z]);
    b.net.told.clear();
    let order = Order::Work(vec![(area, Job::Dig(1))]);
    assert!(b.game.request_crew([post.x, post.y, post.z], order));
    b.frame(Default::default());
    b.until("派工回话", |b| {
        b.net
            .told
            .iter()
            .any(|t| t.contains("已派出工程单位，共 9 格"))
    })
    .unwrap();

    b.beats_until("工程车停在地面上", 100, |b| {
        b.game.crew_trucks().next().is_some()
    })
    .unwrap();
    let start = b.game.crew_trucks().map(|t| t.0).collect::<Vec<_>>();
    let mut moved = false;
    for _ in 0..400 {
        b.beats(1).unwrap();
        moved |= b
            .game
            .crew_trucks()
            .zip(&start)
            .any(|(t, a)| t.0.distance(*a) > 3.0);
    }
    assert!(moved, "工程车开过去干活");
    b.until("完工回话", |b| {
        b.net.told.iter().any(|t| t.contains("工程单位已完工"))
    })
    .unwrap();
    for x in 9..12 {
        for z in -1..2 {
            let pos: BlockPos = b.at(x, 6, z);
            b.sync(pos).unwrap();
            assert_eq!(b.game.block(pos), Some(AIR), "{pos:?}");
        }
    }
}
