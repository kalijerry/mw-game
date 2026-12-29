//! 每一种能打开窗口的方块都放上车开一趟，停车后还是它；只有单台就超过载具上限的整机可以拒绝。
use super::carry::plain;
use crate::World;
use mw_net_glue::Stepper;
use mw_network::authority::Scene;
use mw_play::RemoteCmd;
use mw_world::{BlockId, BlockPos, BlockRegistry, Body, Coord};
use std::collections::{BTreeMap, BTreeSet};

/// 载具方块数的上限。
const MOST: usize = 131_072;
/// 核心放在哪，相对出生点：手够得着，车身和支架都不碰到人。
pub(super) const CORE: [i32; 3] = [3, 1, -4];
/// 要试的方块放在哪，相对核心。
pub(super) const SPOT: [i32; 3] = [0, 1, -2];
/// 外伸支架伸多远。最长的整机有二十来格，窄车驮着它会翻，那是对的，这里不测。
const ARM: i32 = 11;

/// 里面的东西搬不走，规定要先拆下来才能出发的容器（`mw_fleet::PINNED`）。
const PINNED: [&str; 2] = ["base:drawer_convert", "base:work_depot"];

pub(super) type Layout = BTreeMap<[i32; 3], &'static str>;

/// 五乘五的空甲板，外面一圈支架，四角和四边中间都有轮子。坐标相对核心，两层，没写的是空气。
pub(super) fn wide() -> Layout {
    let mut out = Layout::new();
    for x in -ARM..=ARM {
        for z in -ARM..=ARM {
            let (far, near) = (x.abs().max(z.abs()), x.abs().min(z.abs()));
            if far <= 2 || far == ARM || near == 0 {
                out.insert([x, 0, z], "base:planks");
            }
            if (far == ARM && (near == ARM || near == 0)) || (far, near) == (2, 2) {
                out.insert([x, -1, z], "base:vehicle_wheel");
            }
        }
    }
    out.insert([0; 3], "base:vehicle_core:south");
    out.insert([1, 0, 0], "base:vehicle_engine");
    out
}

/// 把场地恢复成只有这辆车，再把 `name` 放上去，走几拍。返回那一格现在是什么。
///
/// 直接看服务端的方块：客户端要等区块重发，三百多种加起来要好几分钟。
pub(super) fn reset(b: &Stepper, car: &Layout, name: &str) -> String {
    let core = b.at(CORE[0], CORE[1], CORE[2]);
    let (car, name) = (car.clone(), name.to_owned());
    let set = move |scene: &mut Scene<'_>| {
        // 从上往下拆，免得上面的掉下来。
        for h in (-1..24).rev() {
            for x in -20..=20 {
                for z in -20..=20 {
                    let want = car.get(&[x, h, z]).copied().unwrap_or("base:air");
                    let at = cell(core.offset([x, h, z]));
                    if scene.block(at).unwrap().as_deref() != Some(want) {
                        scene.put(at, want).unwrap();
                    }
                }
            }
        }
        let spot = cell(core.offset(SPOT));
        scene.put(spot, &name).unwrap();
        scene.beats(3).unwrap();
        scene.block(spot).unwrap().expect("已载入")
    };
    b.net.stage(set).unwrap()
}

fn cell(p: BlockPos) -> [Coord; 3] {
    [p.x, p.y, p.z]
}

/// 服务端 `at` 上的方块名。
fn block(b: &Stepper, at: BlockPos) -> String {
    let look = move |scene: &mut Scene<'_>| scene.block(cell(at)).unwrap();
    b.net.stage(look).unwrap().expect("已载入")
}

/// 从 `from` 连出去的整机有多少格：只数 `name` 自己和它的机身。
fn connected(b: &Stepper, from: BlockPos, name: &str) -> usize {
    let name = name.to_owned();
    let count = move |scene: &mut Scene<'_>| {
        let mut seen = BTreeSet::from([cell(from)]);
        let mut todo = vec![from];
        while let Some(at) = todo.pop() {
            for (axis, step) in [0, 1, 2].into_iter().flat_map(|a| [(a, -1), (a, 1)]) {
                let mut d = [0; 3];
                d[axis] = step;
                let next = at.offset(d);
                let block = scene.block(cell(next)).unwrap().unwrap_or_default();
                let mine = block == name || block.starts_with("base:body_");
                if mine && seen.insert(cell(next)) {
                    todo.push(next);
                }
            }
        }
        seen.len()
    };
    b.net.stage(count).unwrap()
}

/// 能打开窗口的方块，每种只要摆正的那个样子。
fn kinds(b: &Stepper) -> Vec<(BlockId, String)> {
    let blocks = b.game.registry();
    let ids = (0..blocks.len() as u32).map(BlockId);
    ids.filter_map(|id| {
        let def = blocks.def(id)?;
        let first = def.state.is_none_or(|s| s.first == id);
        let fill = matches!(blocks.body(id), Some(Body::Fill(_)));
        let core = def.name.starts_with("base:vehicle_core");
        (def.usable && first && !fill && !core).then(|| (id, def.name.clone()))
    })
    .collect()
}

/// 亮着、忙着、备好了的样子会自己变，名字是在后面加一段。
fn alike(a: &str, b: &str) -> bool {
    let rest = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|r| r.starts_with('_'));
    a == b || rest(a, b) || rest(b, a)
}

fn vehicle(b: &mut Stepper, op: u8, id: u32, pos: [Coord; 3]) -> Result<(), String> {
    let key = b.net.command(RemoteCmd::Vehicle { op, id, pos }).unwrap();
    b.settle().unwrap();
    b.net.outcomes.remove(&key).expect("有回话").map(|_| ())
}

/// 出发，等客户端看到它。
pub(super) fn launch(b: &mut Stepper) -> Result<(), String> {
    let at = b.at(CORE[0], CORE[1], CORE[2]);
    vehicle(b, 0, 0, cell(at))?;
    b.until("车出现了", |b| b.game.vehicles().len() == 1)
}

/// 停稳了收成地上的方块，返回核心落在哪。
pub(super) fn park(b: &mut Stepper, name: &str) -> BlockPos {
    let key = b.game.vehicles()[0];
    let at = b.at(CORE[0], CORE[1], CORE[2]);
    let mut last = Ok(());
    for _ in 0..300 {
        last = vehicle(b, 3, key.0, [0; 3]);
        if last.is_ok() {
            b.until("车收起来了", |b| b.game.vehicles().is_empty())
                .unwrap();
            let find = move |scene: &mut Scene<'_>| {
                let near = |i: i32| [i % 5 - 2, i / 5 % 3 - 1, i / 15 - 2];
                (0..75).map(|i| at.offset(near(i))).find(|p| {
                    let block = scene.block(cell(*p)).unwrap();
                    block.is_some_and(|n| n.starts_with("base:vehicle_core"))
                })
            };
            return b.net.stage(find).unwrap().expect("核心回到地上");
        }
        b.beats(1).unwrap();
    }
    panic!("{name} 停不下来：{last:?}");
}

/// 一种方块上车走一趟的结果。
enum Trip {
    /// 单独放不住，或立刻换了样子。
    Unfit,
    /// 按规定要先拆下来。
    Pinned,
    /// 单台就超过载具上限。
    TooBig,
    /// 出发时留在原地。
    Stayed,
    /// 跟着走了一趟，停车后还是它。
    Rode,
    /// 不该这样。
    Wrong(String),
}

/// 放上车、出发、停车，走一趟。
fn trip(b: &mut Stepper, car: &Layout, id: BlockId, name: &str, calm: bool) -> Trip {
    let at = b.at(CORE[0], CORE[1], CORE[2]).offset(SPOT);
    if reset(b, car, name) != name {
        return Trip::Unfit;
    }
    if calm {
        b.beats(40).unwrap();
    }
    let before = b.game.loose_items().count();
    if let Err(e) = launch(b) {
        // 拒绝时世界不变。
        if block(b, at) != name || !b.game.vehicles().is_empty() {
            return Trip::Wrong(format!("出发被拒，世界却变了：{e}"));
        }
        let size = connected(b, at, name);
        return match (PINNED.contains(&name), size > MOST) {
            (true, _) => Trip::Pinned,
            (_, true) => Trip::TooBig,
            _ => Trip::Wrong(format!("出发被拒，它只有 {size} 格：{e}")),
        };
    }
    b.beats(3).unwrap();
    let key = b.game.vehicles()[0];
    let [x, y, z] = SPOT.map(Coord::from);
    let aboard = b.game.space_block(key, BlockPos::new(x, y, z)) == Some(id);
    let loose = b.game.loose_items().count();
    let core = park(b, name);
    if loose != before {
        return Trip::Wrong(format!("掉落物从 {before} 件变成 {loose} 件"));
    }
    if !aboard {
        return Trip::Stayed;
    }
    let back = block(b, core.offset(SPOT));
    if alike(&back, name) {
        Trip::Rode
    } else {
        Trip::Wrong(format!("停车后成了 {back}"))
    }
}

/// 三百多种分成几份同时跑，每份一个世界。
const SHARES: usize = 4;

fn share(n: usize) {
    let World {
        bench: mut b, _tmp, ..
    } = plain();
    let car = wide();
    let [mut rode, mut too_big] = [0, 0];
    let mut wrong = Vec::new();
    let mine: Vec<_> = kinds(&b).into_iter().skip(n).step_by(SHARES).collect();
    let pins = mine.iter().filter(|(_, k)| PINNED.contains(&k.as_str()));
    let (pins, mut pinned) = (pins.count(), 0);
    let all = mine.len();
    for (id, name) in mine {
        let mut done = trip(&mut b, &car, id, &name, false);
        if matches!(done, Trip::Wrong(_)) {
            // 上一种清场时洒的东西可能刚落地。等场上静下来再走一趟，还不对才算。
            done = trip(&mut b, &car, id, &name, true);
        }
        match done {
            Trip::Rode => rode += 1,
            Trip::Pinned => pinned += 1,
            Trip::TooBig => too_big += 1,
            Trip::Unfit => println!("放不住：{name}"),
            Trip::Stayed => println!("留在原地：{name}"),
            Trip::Wrong(why) => wrong.push(format!("{name}：{why}")),
        }
    }
    println!("共 {all}，跟着走 {rode}，太大 {too_big}");
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(pinned, pins);
    assert!(too_big <= 3, "{too_big}");
    assert!(rode > 1000 / SHARES, "{rode}");
}

#[test]
fn blocks_with_windows_ride_along_and_come_back_1() {
    share(0);
}

#[test]
fn blocks_with_windows_ride_along_and_come_back_2() {
    share(1);
}

#[test]
fn blocks_with_windows_ride_along_and_come_back_3() {
    share(2);
}

#[test]
fn blocks_with_windows_ride_along_and_come_back_4() {
    share(3);
}
