//! `MW_DEMO=line`：看得见的生产用的样板产线，蒸汽时代。
//!
//! 朝南看货从右往左走：矿箱、机械臂、传送带、机械臂、粉碎机、……、粉箱；隔一格是
//! 锭箱、……、成形（压板）机、……、板箱。熔炉那一步没有摆进来。
//! 背后一排变速箱带动机械臂、传送带和机器；再后面是蒸汽机、锅炉、取水机和铁水轮。
//! `MW_STARVE=1` 不装原料，`MW_NO_COAL=1` 不添煤，看停工时的样子。

use super::running::{beats, offset, pos, put, Cell};
use mw_net_glue::Scene;

/// 一台机器和它前后的搬运：原料箱里装什么、机器做什么。
struct Segment {
    /// 原料箱离主排西头几格。
    at: i32,
    machine: &'static str,
    input: &'static str,
    output: &'static str,
}

const SEGMENTS: [Segment; 2] = [
    Segment {
        at: 0,
        machine: "crusher",
        input: "iron_ore",
        output: "iron_dust",
    },
    Segment {
        at: 12,
        machine: "press",
        input: "iron_ingot",
        output: "iron_plate",
    },
];
/// 原料箱到成品箱：臂、两格带、臂、机器、臂、两格带、臂。
const PARTS: [&str; 9] = [
    "robot_arm:west",
    "conveyor:west",
    "conveyor:west",
    "robot_arm:west",
    "",
    "robot_arm:west",
    "conveyor:west",
    "conveyor:west",
    "robot_arm:west",
];
const MACHINE: i32 = 5;
const SINK: i32 = 10;
/// 主排最西头离玩家往东几格，和往南几格。
const START: [i32; 2] = [-11, 6];
/// 锅炉从冷到热约 100 秒，之后一分钟出一批汽：走过两批，管路才看得出节奏。
const WARM_BEATS: usize = 4600;

pub(super) fn build(scene: &mut Scene<'_>, feet: Cell) {
    for x in -18..=20 {
        for z in -12..=16 {
            for y in -2..=7 {
                let block = if y < 0 { "concrete" } else { "air" };
                put(scene, offset(feet, [x, y, z]), block);
            }
        }
    }
    let at = |dx: i32, dz: i32| offset(feet, [START[0] + dx, 0, START[1] + dz]);
    for seg in &SEGMENTS {
        put(scene, at(seg.at, 0), "chest");
        put(scene, at(seg.at + SINK, 0), "chest");
        for (i, part) in PARTS.iter().enumerate() {
            let name = if part.is_empty() { seg.machine } else { part };
            put(scene, at(seg.at + 1 + i as i32, 0), name);
        }
    }
    for dx in 0..=21 {
        put(scene, at(dx, 1), "gearbox");
    }
    // 传动排往南：两套取水机、管、锅炉、管、蒸汽机，两台机器各要一套的力。
    let boilers = [at(3, 2), at(19, 2)];
    for x in [1, 17] {
        put(scene, at(x + 4, 2), "steam_engine_t1");
        put(scene, at(x + 3, 2), "fluid_pipe");
        put(scene, at(x + 2, 2), "boiler_small_t0");
        put(scene, at(x + 1, 2), "fluid_pipe");
        let pump = at(x, 2);
        // 水只放在地面以下的坑里，免得漫开盖住机器。
        for d in [[0, -1, 1], [-1, -1, 0], [0, -1, 0]] {
            put(scene, offset(pump, d), "water");
        }
        put(scene, pump, "water_pump_t0");
    }
    // 蒸汽机现在带不动传送带和机械臂（只带机器），这两样由传动排上的铁水轮带。
    let wheel = at(11, 2);
    for d in [[0, -1, 0], [0, -1, 1]] {
        put(scene, offset(wheel, d), "water");
    }
    put(scene, wheel, "waterwheel_t1");

    stoke(scene, &boilers);
    beats(scene, WARM_BEATS);
    choose(scene, |seg| at(seg.at + MACHINE, 0));
    if std::env::var_os("MW_STARVE").is_none() {
        for seg in &SEGMENTS {
            if let Err(e) = scene.fill(at(seg.at, 0), 0, seg.input, 64) {
                eprintln!("原料箱没装上：{e:#}");
            }
        }
    }
    // 预热把第一炉煤烧得差不多了，拍之前再添一次。
    stoke(scene, &boilers);
    beats(scene, 200);
    for seg in &SEGMENTS {
        report(scene, at(seg.at + MACHINE, 0), at(seg.at + SINK, 0), seg);
    }
}

/// 给锅炉添煤；`MW_NO_COAL=1` 时不添。
fn stoke(scene: &mut Scene<'_>, boilers: &[Cell]) {
    if std::env::var_os("MW_NO_COAL").is_some() {
        return;
    }
    for &boiler in boilers {
        if let Err(e) = scene.feed(boiler, "coal", 64) {
            eprintln!("锅炉没添上煤：{e:#}");
        }
    }
}

/// 每台机器指定要做的那条配方。
fn choose(scene: &mut Scene<'_>, machine: impl Fn(&Segment) -> Cell) {
    let Ok(factory) = scene.factory() else {
        return;
    };
    let ind = &mut factory.industry;
    for seg in &SEGMENTS {
        let at = pos(machine(seg));
        let want = ind.items().id(seg.output).map(|i| i.0);
        let recipes = ind.shop.recipes_at(at);
        let found = recipes
            .iter()
            .find(|r| r.outputs.first().map(|o| o.0) == want);
        let Some(recipe) = found else {
            eprintln!("{} 没有做 {} 的配方", seg.machine, seg.output);
            continue;
        };
        if let Err(why) = ind.shop.set_recipe_choice(at, Some(recipe.id)) {
            eprintln!("{} 没选上配方：{why}", seg.machine);
        }
    }
}

/// 拍之前报一下线上的实情，布景坏了一眼看得出。
fn report(scene: &mut Scene<'_>, machine: Cell, sink: Cell, seg: &Segment) {
    let done = scene.count(sink, seg.output);
    let Ok(factory) = scene.factory() else {
        return;
    };
    let at = pos(machine);
    let state = factory.industry.shop.diagnose(at);
    let motion = factory.motion(at);
    eprintln!(
        "{}: 成品 {done:?}，{motion:?} {state:?}，带上 {} 包，管里 {} 格（在流 {}）",
        seg.machine,
        factory.industry.pipe_cargo_marks().len(),
        factory.fluid_marks().len(),
        factory.fluid_marks().iter().filter(|m| m.flowing).count()
    );
}
