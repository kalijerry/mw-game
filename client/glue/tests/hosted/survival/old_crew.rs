//! 指挥台的工程单位：工程车开过去干活（自旧单机用例迁来）。
use crate::{creative, view};
use mw_command::{Area, POST_BLOCK};
use mw_crew::{Job, Order, DEPOT_BLOCK};
use mw_net_glue::Stepper;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, Coord, AIR};

/// 竖直视距要够到工程队找地面的最高处；目录在台架之后丢弃。
fn open() -> (Stepper, tempfile::TempDir) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    mw_network::authority::create_world(&dir, 101).unwrap();
    let cfg = StreamConfig {
        radius_v: 3,
        ..view()
    };
    let mut b = Stepper::open(&dir, cfg).unwrap();
    b.level().unwrap();
    b.beats(40).unwrap();
    creative(&mut b);
    (b, tmp)
}

#[test]
fn a_ground_truck_drives_over_and_digs() {
    let (mut bench, _tmp) = open();
    let b = &mut bench;
    // 搭一块平台：下面一层实土，上面清空。附近有高树，要等上方到齐才清得干净；
    // 没清掉的树冠会被当成地面，工程车开不上去。
    let (xs, zs, up) = (-4..14, -4..5, 6..=46);
    b.until("台面上方到齐", |b| {
        xs.clone().all(|dx| {
            zs.clone().all(|dz| {
                up.clone()
                    .all(|dy| b.game.block(b.at(dx, dy, dz)).is_some())
            })
        })
    })
    .unwrap();
    for dx in xs.clone() {
        for dz in zs.clone() {
            b.set([dx, 5, dz], "base:dirt").unwrap();
            for dy in up.clone() {
                if b.game.block(b.at(dx, dy, dz)) != Some(AIR) {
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
        (0..3).all(|k| (at[k] - stand[k]).abs() < 0.6)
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
        // 单位位置由客户端按墙钟同步，节拍要照实际快慢走。
        std::thread::sleep(std::time::Duration::from_millis(50));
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
    // 这几格在区块最上一层，同区块里没有空格可做同步记号，直接等方块到。
    let dug: Vec<BlockPos> = (9..12)
        .flat_map(|x| (-1..2).map(move |z| (x, z)))
        .map(|(x, z)| b.at(x, 6, z))
        .collect();
    b.until("挖掉的方块到齐", |b| {
        dug.iter().all(|&p| b.game.block(p) == Some(AIR))
    })
    .unwrap();
    for pos in dug {
        assert_eq!(b.game.block(pos), Some(AIR), "{pos:?}");
    }
}

/// 传送过去，不推进世界：只等客户端到位。
fn jump(b: &mut Stepper, [x, y, z]: [Coord; 3]) {
    b.net.server_command(format!("/tp {x} {y} {z}"));
    b.until("传送到位", |b| {
        let at = b.game.player().body.pos;
        (at.x - x as f64).abs() < 1.0 && (at.z - z as f64).abs() < 1.0
    })
    .unwrap();
}

/// 站在指挥台前下令，回话到了才返回。
fn order(b: &mut Stepper, post: BlockPos, order: Order, reply: &str) {
    b.net.told.clear();
    assert!(b.game.request_crew([post.x, post.y, post.z], order));
    b.frame(Default::default());
    b.until(reply, |b| b.net.told.iter().any(|t| t.contains(reply)))
        .unwrap();
}

fn finished(b: &mut Stepper) -> bool {
    b.net.told.iter().any(|t| t.contains("工程单位已完工"))
}

#[test]
fn a_far_site_stays_loaded_until_it_is_finished() {
    let (mut bench, _tmp) = open();
    let b = &mut bench;
    let home = b.at(0, 0, 0);
    let home = [home.x, home.y, home.z];
    let far = b.at(240, 30, 0);
    let far = [far.x, far.y, far.z];
    b.go(far).unwrap();
    // 工程仓悬空，工程车没处停，只有飞行机慢慢飞过去。
    b.set([0, 0, 1], POST_BLOCK).unwrap();
    b.set([0, 0, 6], DEPOT_BLOCK).unwrap();
    b.set([5, 0, 6], "base:dirt").unwrap();
    let (post, target) = (b.at(0, 0, 1), b.at(5, 0, 6));
    b.beats(10).unwrap();
    let area = Area::drag([target.x, target.z], [target.x, target.z]);

    // 关着开关走开：工地卸掉，活停在那里。
    order(b, post, Order::ToggleKeep, "走开后继续施工：关");
    let work = Order::Work(vec![(area, Job::Dig(1))]);
    order(b, post, work, "已派出工程单位，共 1 格");
    jump(b, home);
    b.beats(100).unwrap();
    assert_eq!(b.game.block(target), None, "远处区块应当已经卸载");
    assert!(!finished(b), "{:?}", b.net.told);

    // 回到台前打开开关，活没做完就再走开。
    jump(b, far);
    b.beats_until("工地载入", 2_000, |b| {
        b.game.block(post).is_some() && b.game.block(target).is_some()
    })
    .unwrap();
    assert!(!finished(b), "回来之前就做完了");
    order(b, post, Order::ToggleKeep, "走开后继续施工：开");
    jump(b, home);
    assert!(!finished(b), "走开之前就做完了");
    b.beats_until("人走开后工地继续施工", 3_000, finished)
        .unwrap();
    assert_eq!(b.game.block(target), None, "人一直没回去");

    jump(b, far);
    b.beats_until("工地载入", 2_000, |b| b.game.block(target).is_some())
        .unwrap();
    assert_eq!(b.game.block(target), Some(AIR));
}
