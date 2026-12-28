//! 在服务端世界里按排版摆出工厂，再给料、点火。规则走生产路径。
use super::layout::{cell, Cell, Module, Plan};
use mw_coord::Coord;
use mw_network::authority::{FactoryState, Scene};
use mw_world::BlockPos;

/// 每台机器和每条物流线备的批数，够跑完测量窗口。
const BATCHES: u32 = 40;

/// 一种机器；`line` 表示它有单一原料的配方，能接物流线。
struct Kind {
    station: String,
    line: bool,
}

/// 一条只用物品的配方原料：物品编号、键名和每批数量。
type Inputs = Vec<(u32, String, u32)>;

/// `pos` 处机器能跑、且不要流体的配方。
fn recipes(factory: &mut FactoryState, pos: [Coord; 3]) -> Vec<Inputs> {
    let industry = &factory.industry;
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    let items = industry.items();
    let named = |r: mw_machine::Recipe| -> Inputs {
        let one = |(id, n): (u32, u32)| (id, items.get(mw_items::ItemId(id)).key.clone(), n);
        r.inputs.into_iter().map(one).collect()
    };
    (industry.shop.recipes_at(at).into_iter())
        .filter(|r| r.fluids.inputs.is_empty() && !r.fluids.source && !r.inputs.is_empty())
        .map(named)
        .collect()
}

/// 配方表里一档电源带得动的站点名，新机器进表自动进场景。
fn stations() -> Result<Vec<String>, String> {
    let (_, book) = mw_content::default_items().map_err(|e| format!("{e:?}"))?;
    let low = |s: &str| {
        s.split('_')
            .find_map(|p| p.strip_prefix('t').and_then(|n| n.parse::<u8>().ok()))
            .is_none_or(|tier| tier <= 1)
    };
    let all: std::collections::BTreeSet<String> = (book.all().iter())
        .filter(|r| !r.is_grid() && low(&r.station))
        .map(|r| r.station.clone())
        .collect();
    Ok(all.into_iter().collect())
}

/// 只留放下后确实能开工的种类：在原点下方一排试放，问完再拆掉。
fn usable(s: &mut Scene<'_>, o: Cell) -> anyhow::Result<Vec<Kind>> {
    let all = stations().map_err(anyhow::Error::msg)?;
    let probe = |i: usize| cell(o, [i as i32 * 2, -6, 0]);
    let placed: Vec<bool> = (all.iter().enumerate())
        .map(|(i, name)| s.put(probe(i), name).is_ok())
        .collect();
    let factory = s.factory()?;
    let mut kinds = Vec::new();
    for (i, station) in all.into_iter().enumerate() {
        let found = recipes(factory, probe(i));
        if placed[i] && !found.is_empty() {
            let line = found.iter().any(|r| r.len() == 1);
            kinds.push(Kind { station, line });
        }
    }
    for (i, _) in placed.iter().enumerate().filter(|(_, ok)| **ok) {
        s.put(probe(i), "air")?;
    }
    s.land()?;
    Ok(kinds)
}

/// 摆出整座工厂。`origin` 是西北下角。
pub fn build(s: &mut Scene<'_>, plan: &Plan, origin: Cell) -> anyhow::Result<()> {
    // 整块空气的区块没人摆方块；不载入的话水和结构检查会当成缺口。
    let top = plan.floors * super::layout::STOREY;
    s.load(
        cell(origin, [-2, -7, -1]),
        cell(origin, [plan.row_len + 16, top, plan.depth + 1]),
    )?;
    let kinds = usable(s, origin)?;
    let lines: Vec<usize> = (0..kinds.len()).filter(|&k| kinds[k].line).collect();
    anyhow::ensure!(!lines.is_empty(), "没有可用的机器配方");
    blocks(s, plan, origin, &kinds, &lines)?;
    s.land()?;
    stock(s, plan, origin, &kinds)
}

/// 第 `i` 个模块用哪种机器。
fn pick<'a>(m: Module, i: usize, kinds: &'a [Kind], lines: &[usize]) -> &'a Kind {
    match m {
        Module::Line => &kinds[lines[(i / 4) % lines.len()]],
        _ => &kinds[i % kinds.len()],
    }
}

fn blocks(
    s: &mut Scene<'_>,
    plan: &Plan,
    o: Cell,
    kinds: &[Kind],
    lines: &[usize],
) -> anyhow::Result<()> {
    let buses: std::collections::BTreeSet<(i32, i32)> =
        plan.modules.iter().map(|(_, c)| (c[1], c[2])).collect();
    for &(y, z) in &buses {
        for x in -1..plan.row_len {
            s.put(cell(o, [x, y, z + 1]), "cable")?;
        }
    }
    // 主干：每层沿 z 一条，层间一根竖缆。
    for floor in 0..plan.floors {
        for z in 1..=plan.depth {
            s.put(cell(o, [-1, floor * super::layout::STOREY, z]), "cable")?;
        }
    }
    for y in 0..=(plan.floors - 1) * super::layout::STOREY {
        s.put(cell(o, [-1, y, 1]), "cable")?;
    }
    for (i, &(m, [x, y, z])) in plan.modules.iter().enumerate() {
        let mut put =
            |dx: i32, dy: i32, dz: i32, name: &str| s.put(cell(o, [x + dx, y + dy, z + dz]), name);
        match m {
            Module::Single => {
                put(0, 0, 0, "generator")?;
                put(2, 0, 0, &pick(m, i, kinds, lines).station)?;
            }
            Module::Line => {
                let parts = ["chest", "pipe_t0", "pipe_fork", "pipe_t0"];
                for (dx, name) in (0..).zip(parts) {
                    put(dx, 0, 0, name)?;
                }
                put(4, 0, 0, &pick(m, i, kinds, lines).station)?;
                put(5, 0, 0, "pipe_t0")?;
                put(6, 0, 0, "chest")?;
                put(8, 0, 0, "generator")?;
                put(2, 0, -1, "pipe_t0")?;
                put(2, 0, -2, "chest")?;
            }
            Module::Battery => put(0, 0, 0, "battery")?,
            Module::Belt => {
                let parts = [
                    "chest",
                    "robot_arm:west",
                    "conveyor:west",
                    "conveyor:west",
                    "conveyor:west",
                    "robot_arm:west",
                    "chest",
                ];
                for (dx, name) in (0..).zip(parts) {
                    put(dx, 0, -1, name)?;
                }
                put(3, 0, -2, "wind_hub")?;
            }
            Module::Fluid => {
                for (dx, dz) in [(0, -1), (1, -2), (1, 0)] {
                    put(dx, 0, dz, "glass")?;
                }
                put(1, -1, -1, "glass")?;
                put(1, 0, -1, "water")?;
                put(2, 0, -1, "water_pump_t0")?;
                put(3, 0, -1, "fluid_pipe_t0")?;
                put(4, 0, -1, "fluid_pipe_t0")?;
                put(5, 0, -1, "tank")?;
            }
            Module::Vault => {
                put(0, 0, -1, "vault_rack")?;
                put(1, 0, -1, "vault_line_light")?;
                put(2, 0, -1, "vault_line_light")?;
                put(3, 0, -1, "vault_term")?;
                put(1, 1, -1, "vault_port_in")?;
                put(2, 1, -1, "vault_port_out")?;
                put(1, 2, -1, "chest")?;
                put(2, 2, -1, "chest")?;
            }
        }
    }
    Ok(())
}

/// 给料分三步：先一次问清每台机器的配方，再放箱子和盘，最后把流向、燃料和机器料各做一批，
/// 免得每个模块都让工厂线整个对一遍（十万台会慢到不能用）。
fn stock(s: &mut Scene<'_>, plan: &Plan, o: Cell, kinds: &[Kind]) -> anyhow::Result<()> {
    let (mut arrows, mut generators, mut machines) = (Vec::new(), Vec::new(), Vec::new());
    for (i, &(m, [x, y, z])) in plan.modules.iter().enumerate() {
        let at = |dx: i32, dy: i32, dz: i32| cell(o, [x + dx, y + dy, z + dz]);
        match m {
            Module::Single => {
                generators.push(at(0, 0, 0));
                machines.push((at(2, 0, 0), None, i));
            }
            Module::Line => {
                generators.push(at(8, 0, 0));
                arrows.push((at(5, 0, 0), at(6, 0, 0)));
                machines.push((at(4, 0, 0), Some(at(0, 0, 0)), i));
            }
            Module::Battery => {}
            Module::Belt => {
                s.stock(at(0, 0, -1), "cobble", 1_000)?;
            }
            Module::Fluid => {
                arrows.push((at(3, 0, -1), at(4, 0, -1)));
                arrows.push((at(4, 0, -1), at(5, 0, -1)));
            }
            Module::Vault => {
                s.disk(at(0, 0, -1), 0, "vault_disk_1")?;
                s.stock(at(1, 2, -1), "dirt", 1_000)?;
                s.port(at(2, 1, -1), "base:vault_port_out", "dirt")?;
            }
        }
    }
    s.arrows(&arrows)?;
    let factory = s.factory()?;
    let (mut chests, mut inserts) = (Vec::new(), Vec::new());
    for (machine, chest, i) in machines {
        let mut found = recipes(factory, machine);
        found.retain(|r| chest.is_none() || r.len() == 1);
        anyhow::ensure!(!found.is_empty(), "机器没有能用的配方：{machine:?}");
        let recipe = found.swap_remove((i / kinds.len()) % found.len());
        match chest {
            Some(chest) => chests.push((chest, recipe)),
            None => inserts.push((machine, recipe)),
        }
    }
    let pos = |c: [Coord; 3]| BlockPos::new(c[0], c[1], c[2]);
    let industry = &mut factory.industry;
    for generator in generators {
        for _ in 0..16 {
            if industry.add_fuel(pos(generator), "coal", 64) == 0 {
                break;
            }
        }
    }
    for (machine, recipe) in inserts {
        for (id, _, count) in recipe {
            industry.with_machine(pos(machine), |m| m.input.insert(id, count * BATCHES));
        }
    }
    for (chest, recipe) in chests {
        for (_, key, count) in recipe {
            s.stock(chest, &key, count * BATCHES)?;
        }
    }
    Ok(())
}
