//! 样板厂区：把 `data/campus/` 里的造型数据搭成可直接载入的存档。
//!
//! 数据由 `tools/gen_campus_*.py` 生成。`view` 行是机位（名称、眼睛坐标、偏航、俯仰、时刻），
//! `= 方块名` 之后每行是一个长方体的两角 `x y z x y z`；y=0 是地面那一层。
//! `+ 名称 x y z` 最后才放：名称是载具图纸就摆一辆整车，否则是一台机器的主格，它自己占好其余格子。
//! 汽车厂区、造船厂区、港口、净水、光伏、面板和飞机厂区还带供料和管道流向，搭好后自己开工，见 [`Flow`]。
//! [`running_hall`] 里的样板厂房例外：它们通了电、正在运转，不是纯造型。
//! 存档经本地服务器生成；目录里另放一份 `campus-views.txt`，截图工具按它取景。

use crate::campus_run::Flow;
use crate::{ctx, running_hall};
use mw_network::authority::Scene;
use mw_play::VoxelGame;
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, AIR};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod served;
pub use served::stage;

/// 区块边长。
const SIZE: Coord = 16;
/// 存档里放机位的文件名。
pub const VIEWS_FILE: &str = "campus-views.txt";
/// 全部样板厂区：标识与造型数据。
const ALL: &[(&str, &str)] = &[
    ("silicon", include_str!("../data/campus/silicon.txt")),
    ("steel", include_str!("../data/campus/steel.txt")),
    ("refinery", include_str!("../data/campus/refinery.txt")),
    ("battery", include_str!("../data/campus/battery.txt")),
    ("car", include_str!("../data/campus/car.txt")),
    ("ship", include_str!("../data/campus/ship.txt")),
    ("port", include_str!("../data/campus/port.txt")),
    ("water", include_str!("../data/campus/water.txt")),
    ("solar", include_str!("../data/campus/solar.txt")),
    ("display", include_str!("../data/campus/display.txt")),
    ("rocket", include_str!("../data/campus/rocket.txt")),
    ("cement", include_str!("../data/campus/cement.txt")),
    ("robot", include_str!("../data/campus/robot.txt")),
    ("air", include_str!("../data/campus/air.txt")),
    ("alum", include_str!("../data/campus/alum.txt")),
    ("copper", include_str!("../data/campus/copper.txt")),
    ("glass", include_str!("../data/campus/glass.txt")),
    ("package", include_str!("../data/campus/package.txt")),
];

/// 一座厂区的造型：按区块归好的方块，和机位原文。
pub(crate) struct Plan<'a> {
    chunks: BTreeMap<[Coord; 3], Vec<(BlockPos, &'a str)>>,
    /// 最后才放的机器和整车。
    late: Vec<(BlockPos, &'a str)>,
    pub(crate) views: Vec<&'a str>,
    flow: Flow<'a>,
}

pub(crate) fn parse(text: &str) -> Result<Plan<'_>, String> {
    let mut plan = Plan {
        chunks: BTreeMap::new(),
        late: Vec::new(),
        views: Vec::new(),
        flow: Flow::default(),
    };
    let ground = FLAT_SURFACE as Coord;
    let mut name = "";
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        if let Some(view) = line.strip_prefix("view ") {
            plan.views.push(view);
            continue;
        }
        if let Some(stand) = line.strip_prefix("+ ") {
            let (what, at) = stand.split_once(' ').unwrap_or((stand, ""));
            let n: Vec<Coord> = at.split(' ').filter_map(|v| v.parse().ok()).collect();
            let [x, y, z] = n[..] else {
                return Err(format!("看不懂的一行：{line}"));
            };
            let at = BlockPos::new(x, y + ground, z);
            if mw_vehicle_plan::plan(what).is_none() {
                plan.flow.machines.push(at);
            }
            plan.late.push((at, what));
            continue;
        }
        if plan.flow.take(line)? {
            continue;
        }
        if let Some(block) = line.strip_prefix("= ") {
            name = block;
            continue;
        }
        let n: Vec<Coord> = line.split(' ').filter_map(|v| v.parse().ok()).collect();
        let [x0, y0, z0, x1, y1, z1] = n[..] else {
            return Err(format!("看不懂的一行：{line}"));
        };
        if name.starts_with("plant_terminal") {
            plan.flow.terminals.push(BlockPos::new(x0, y0 + ground, z0));
        }
        for x in x0..=x1 {
            for y in y0 + ground..=y1 + ground {
                for z in z0..=z1 {
                    let at = [x, y, z].map(|v| v.div_euclid(SIZE));
                    let cells = plan.chunks.entry([at[0], at[2], at[1]]).or_default();
                    cells.push((BlockPos::new(x, y, z), name));
                }
            }
        }
    }
    Ok(plan)
}

/// 用到的每种方块的编号；缺了就一次报全。
fn lookup<'a>(game: &VoxelGame, plan: &Plan<'a>) -> Result<BTreeMap<&'a str, BlockId>, String> {
    let mut ids = BTreeMap::from([("air", AIR)]);
    let mut missing = BTreeSet::new();
    for name in plan.chunks.values().flatten().map(|c| c.1) {
        if ids.contains_key(name) || missing.contains(name) {
            continue;
        }
        match game.registry().lookup(&format!("base:{name}")) {
            Some(id) => drop(ids.insert(name, id)),
            None => drop(missing.insert(name)),
        }
    }
    if missing.is_empty() {
        return Ok(ids);
    }
    Err(format!("没有这些方块：{missing:?}"))
}

pub(crate) fn place(game: &mut VoxelGame, plan: &Plan<'_>) -> Result<usize, String> {
    let ids = lookup(game, plan)?;
    let mut count = 0;
    for ([cx, cz, cy], cells) in &plan.chunks {
        let middle = [*cx, *cy, *cz].map(|c| c * SIZE + SIZE / 2);
        ctx::goto(game, BlockPos::new(middle[0], middle[1], middle[2]))?;
        for (at, name) in cells {
            ctx::put(game, *at, ids[name])?;
            count += 1;
        }
        // 水面铺在草地上时，先前放在这里的牲畜群要清掉。
        game.clear_animals_over_water();
    }
    for &(at, what) in &plan.late {
        count += stand(game, at, what)?;
    }
    Ok(count)
}

/// 摆一台机器或一辆整车，返回放下的方块数。
fn stand(game: &mut VoxelGame, at: BlockPos, what: &str) -> Result<usize, String> {
    ctx::goto(game, at)?;
    let count = match mw_vehicle_plan::plan(what) {
        Some(plan) => ctx::park(game, at, &plan)?,
        None => {
            let id = crate::plants::block(game, what.trim_start_matches("base:"))?;
            ctx::put(game, at, id)?;
            1
        }
    };
    ctx::settle(game, 2);
    Ok(count)
}

/// 在 `dir` 开一局超平坦的旧单机世界，玩家悬空；只剩核电站的旧用例在用。
#[cfg(test)]
pub(crate) fn open(dir: &Path) -> Result<VoxelGame, String> {
    let cfg = mw_stream::StreamConfig {
        radius_h: 3,
        radius_v: 2,
        threads: 2,
        ..Default::default()
    };
    let mut game = VoxelGame::open_with_preset(
        &mw_scene::voxel::models::Models::default(),
        Some(dir.to_path_buf()),
        1,
        cfg,
        mw_play::WorldProfile::stable(),
        mw_play::PackConfig::default(),
        FLAT_PRESET,
    )?;
    ctx::hover(&mut game);
    Ok(game)
}

/// 在开着的旧单机世界里搭好一座样板厂区，带生产的顺便开工。只剩封装厂区的整厂用例在用：
/// 本地服务上它的高代芯片还不出货。
pub fn raise(game: &mut VoxelGame, slug: &str) -> Result<Option<u32>, String> {
    let found = ALL.iter().find(|c| c.0 == slug);
    let (_, text) = found.ok_or_else(|| format!("没有厂区 {slug}"))?;
    let plan = parse(text)?;
    place(game, &plan)?;
    plan.flow.start(game)
}

/// 在 `dir` 建超平坦新世界，做完 `work` 后存档并写机位文件。目录已经在就不动它。
fn generate<R: Send + 'static>(
    dir: &Path,
    views: &str,
    work: impl FnOnce(&mut Scene<'_>) -> anyhow::Result<R> + Send + 'static,
) -> Result<R, String> {
    if dir.exists() {
        return Err(format!("{} 已存在，请换个目录", dir.display()));
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let out = crate::world::create(dir, FLAT_PRESET, work).map_err(|e| format!("{e:#}"))?;
    if !views.is_empty() {
        std::fs::write(dir.join(VIEWS_FILE), views).map_err(|e| e.to_string())?;
    }
    println!("ok 厂区 {}", dir.display());
    Ok(out)
}

/// 在 `out` 下为每座选中的厂区各建一个存档目录；`which` 是标识或 `all`。
/// 核电站占地大、生成慢，不含在 `all` 里。
pub fn build_named(which: &str, out: &Path) -> Result<(), String> {
    if let Some(sample) = running_hall::ALL.iter().find(|s| s.id == which) {
        return generate(&out.join(which), sample.views, |scene| sample.stage(scene));
    }
    if which == "nuclear" {
        return generate(&out.join(which), "", crate::nuclear::stage);
    }
    let picked = ALL.iter().filter(|c| which == "all" || c.0 == which);
    let mut any = false;
    for &(slug, text) in picked {
        any = true;
        let views = parse(text)?.views.join("\n");
        let made = generate(&out.join(slug), &views, move |scene| stage(scene, slug))?;
        if let Some(n) = made {
            println!("ok 厂区开工，产出 {n} 件（港口是箱）");
        }
    }
    if any {
        return Ok(());
    }
    let running = running_hall::ALL.map(|s| s.id);
    let names = [
        &ALL.iter().map(|c| c.0).collect::<Vec<_>>()[..],
        &running,
        &["nuclear"],
    ]
    .concat()
    .join("、");
    Err(format!("没有厂区 {which}，可选：all、{names}"))
}

#[cfg(test)]
mod tests;
