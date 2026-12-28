//! 厂房图纸：整座厂房的外壳、设备和出入口摆在哪。玩家放下终端，就能按图把其余的补齐。
//! 大车间的图纸由脚本画好，放在数据文件里，见 [`drawing`]。
//!
//! 加一张图纸：新建一个文件写出它的 [`HallPrint`]，再在 `list.rs` 的总表里加一行；名字写进语言表
//! `ui.site.act.print_<id>`。图纸只管厂房本身，墙外的管线、货柜和电源由玩家自己接。
//! `mw-showcase` 的样板厂房照同一份图纸搭，所以每张图纸都有一座真在运转的实物。

mod additive;
mod alum_hall;
mod alum_shop;
mod battery;
mod beam;
mod bio;
mod car_hall;
mod car_shop;
mod cement_shop;
mod ceramic;
mod chip;
mod chip_shop;
mod composite;
mod copper;
mod copper_shop;
mod data;
mod drawing;
mod driveline;
mod glass;
mod glass_shop;
mod gridworks;
mod isotope;
mod list;
mod nano;
mod nuclear_aux;
mod pack;
mod pack_shop;
mod paper;
mod pcb_hall;
mod pcb_shop;
mod refinery;
mod steel;
mod switchyard;
mod textile;
mod warehouse;
mod welding;
mod works;

pub use list::HALL_PRINTS;

use crate::plants::sealing_blocks;
use crate::CellState;
use mw_mod_structure::PlanCell;
use mw_world::body::{cells_of, turned};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, AIR, UNBREAKABLE};
use std::collections::BTreeMap;

/// 图纸上的一格，相对外壳的西北下角；y=0 是地板，与地面齐平。
pub type PrintCell = [i32; 3];
/// 朝向后缀，下标与整机的朝向编号一致。
const TURNS: [&str; 4] = ["", ":east", ":south", ":west"];

/// 一张厂房图纸。方块名都不带 `base:`。
pub struct HallPrint {
    /// 稳定键。
    pub id: &'static str,
    /// 归哪种终端。
    pub terminal_block: &'static str,
    /// 终端站的格子，图纸绕它转向。
    pub terminal: PrintCell,
    /// 外壳最后一格。
    pub last: PrintCell,
    /// 外壳上某一格用什么方块。
    pub shell: fn(PrintCell) -> &'static str,
    /// 厂房里面的隔墙；`None` 是一整间，函数对空着的格子返回 `None`。
    pub rooms: Option<fn(PrintCell) -> Option<&'static str>>,
    /// 设备、门和出入口；落在外壳上的顶掉那一格墙。
    pub fixtures: &'static [(PrintCell, &'static str)],
}

/// 图纸摆到世界里之后还差什么。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HallPlan {
    /// 逐格清单，不含终端。
    pub cells: Vec<PlanCell>,
    /// 挡着施工的格数：设备要占的地方有别的方块，或图上的格子放着箱子、机器、基岩这类不能直接盖掉的。
    pub blocked: usize,
}

impl HallPlan {
    /// 平面图：墙、设备和出入口各占地上哪些格，不画地板和屋顶。高度一律是 0。
    /// 同一格上下几样状态不同时，先报放错的，再报缺的。
    pub fn floor(&self, reg: &dyn BlockRegistry) -> Vec<(BlockPos, CellState)> {
        let ys = self.cells.iter().map(|c| c.pos.y);
        let (low, high) = (ys.clone().min(), ys.max());
        let mut out: BTreeMap<(Coord, Coord), CellState> = BTreeMap::new();
        for c in &self.cells {
            if Some(c.pos.y) == low || Some(c.pos.y) == high {
                continue;
            }
            let state = match (c.ok, c.found) {
                (true, _) => CellState::Present,
                (false, Some(_)) => CellState::Wrong,
                (false, None) => CellState::Missing,
            };
            let body = c.expected.first().map(|&b| cells_of(reg, c.pos, b));
            for p in body.into_iter().flatten().chain([c.pos]) {
                let seen = out.entry((p.x, p.z)).or_insert(state);
                if *seen != CellState::Wrong && state != CellState::Present {
                    *seen = state;
                }
            }
        }
        let flat = |((x, z), state)| (BlockPos::new(x, 0, z), state);
        out.into_iter().map(flat).collect()
    }

    /// 还要放的格子与方块。
    pub fn gaps(&self) -> impl Iterator<Item = (BlockPos, BlockId)> + '_ {
        let open = self.cells.iter().filter(|c| !c.ok);
        open.filter_map(|c| Some((c.pos, *c.expected.first()?)))
    }
}

/// 这种终端能用的图纸与编号。`block` 是带 `base:` 的方块名。
pub fn hall_prints_of(block: &str) -> impl Iterator<Item = (u8, &'static HallPrint)> + '_ {
    let all = (0u8..).zip(HALL_PRINTS.iter().copied());
    // 能转向的终端带朝向后缀。
    let own = block.strip_prefix("base:").map(|n| n.split(':').next());
    all.filter(move |(_, p)| own == Some(Some(p.terminal_block)))
}

/// 玩家朝 `yaw`（弧度，0 朝北，顺时针）看时图纸该转几个直角，让厂房铺在面前。
pub fn hall_turn(yaw: f32) -> u8 {
    // 不转时厂房从终端往东、往南铺，适合面朝南的人。
    let quarter = (yaw / std::f32::consts::FRAC_PI_2).round() as i32;
    (quarter - 2).rem_euclid(4) as u8
}

impl HallPrint {
    /// 图纸上每一格放什么：外壳在前，设备和出入口顶掉同一格的墙。不含终端。
    pub fn layout(&self) -> BTreeMap<PrintCell, &'static str> {
        if let Some(drawn) = drawing::layout_of(self.id) {
            return drawn.clone();
        }
        if let Some(aux) = nuclear_aux::layout_of(self.id) {
            return aux;
        }
        let mut out = BTreeMap::new();
        let [lx, ly, lz] = self.last;
        let floor = (0..=lx).flat_map(|x| (0..=lz).map(move |z| (x, z)));
        for at in floor.flat_map(|(x, z)| (0..=ly).map(move |y| [x, y, z])) {
            let part = if (0..3).any(|i| at[i] == 0 || at[i] == self.last[i]) {
                Some((self.shell)(at))
            } else {
                self.rooms.and_then(|rooms| rooms(at))
            };
            out.extend(part.map(|part| (at, part)));
        }
        out.extend(self.fixtures.iter().copied());
        out
    }

    /// 终端在 `terminal`、图纸转 `turn` 个直角时的清单。`block` 读世界，区块没加载返回 `None`。
    ///
    /// 普通墙和门的格子上，玩家已经放了别的密封方块（换过的窗、自己开的门、穿墙的管）就算数，
    /// 不会被拆。方块表里缺图上的方块时返回 `None`。
    pub fn plan(
        &self,
        reg: &dyn BlockRegistry,
        terminal: BlockPos,
        turn: u8,
        block: impl Fn(BlockPos) -> Option<BlockId>,
    ) -> Option<HallPlan> {
        let sealing = sealing_blocks(reg);
        let mut names: BTreeMap<&str, Kind> = BTreeMap::new();
        let mut out = HallPlan::default();
        for (at, name) in self.layout() {
            let kind = match names.get(name) {
                Some(k) => k,
                None => names.entry(name).or_insert(Kind::find(reg, name, turn)?),
            };
            let from = [0, 1, 2].map(|i| at[i] - self.terminal[i]);
            let pos = terminal.offset(turned(from, turn));
            let now = block(pos);
            let ok = now.is_some_and(|b| {
                b == kind.want
                    || kind.plain && sealing.contains(&b)
                    || kind
                        .glow
                        .is_some_and(|g| b == g.base || b == g.ready || b == g.lit)
                    || (kind.first.0..kind.first.0 + kind.variants).contains(&b.0)
            });
            // 泥土、旧墙这些直接盖掉，不算放错；要玩家自己挪走的才报。
            let fixed =
                |b: &BlockId| *b != AIR && (reg.is_usable(*b) || reg.break_ms(*b) == UNBREAKABLE);
            let found = now.filter(|b| !ok && fixed(b));
            if !ok {
                let taken = |p: &BlockPos| {
                    block(*p).is_some_and(|b| b != AIR && (reg.is_solid(b) || reg.is_liquid(b)))
                };
                out.blocked += usize::from(found.is_some());
                out.blocked += cells_of(reg, pos, kind.want).filter(taken).count();
            }
            out.cells.push(PlanCell {
                pos,
                expected: vec![kind.want],
                found,
                ok,
            });
        }
        Some(out)
    }
}

/// 图上的一种方块。
struct Kind {
    /// 转好方向要放的那个编号。
    want: BlockId,
    /// 同一种方块的第一个编号；四个朝向放哪个都算对。
    first: BlockId,
    variants: u32,
    /// 普通墙或门，别的密封方块可以顶替。
    plain: bool,
    /// 有发光变体时，本名与 `_ready`、`_lit` 都算同一件。
    glow: Option<mw_world::glow::Glow>,
}

impl Kind {
    fn find(reg: &dyn BlockRegistry, name: &str, turn: u8) -> Option<Self> {
        let (base, facing) = name
            .split_once(':')
            .map_or((name, ""), |(b, _)| (b, &name[b.len()..]));
        let full = format!("base:{base}");
        let first = reg.lookup(&full)?;
        let turns = cells_of(reg, BlockPos::new(0, 0, 0), first)
            .next()
            .is_some();
        let want = if turns {
            let own = TURNS.iter().position(|t| *t == facing)?;
            reg.lookup(&format!("{full}{}", TURNS[(own + usize::from(turn)) % 4]))?
        } else {
            first
        };
        Some(Self {
            want,
            first,
            variants: if turns { 4 } else { 1 },
            plain: crate::plants::is_plain_shell(base),
            glow: mw_world::glow::glow_of(reg, &full),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn the_hall_unrolls_in_front_of_the_player() {
        // 朝北、东、南、西看，厂房的远角都要在面前那一侧。
        let ahead = [[0, -1], [1, 0], [0, 1], [-1, 0]];
        for (quarter, dir) in ahead.into_iter().enumerate() {
            let turn = hall_turn(quarter as f32 * FRAC_PI_2);
            let far = turned([40, 0, 10], turn);
            assert!(far[0] * dir[0] + far[2] * dir[1] > 0, "朝向 {quarter}");
        }
        assert_eq!(hall_turn(-0.1), hall_turn(std::f32::consts::TAU - 0.1));
    }

    #[test]
    fn every_print_is_a_closed_box_with_a_door_and_known_ids() {
        for print in HALL_PRINTS {
            let layout = print.layout();
            let inside = |c: &PrintCell| (0..3).all(|i| (0..=print.last[i]).contains(&c[i]));
            assert!(layout.keys().all(inside), "{} 有东西在墙外", print.id);
            assert!(!layout.contains_key(&print.terminal), "{}", print.id);
            let way_in = |n: &&str| n.contains("door") || *n == "air_shower";
            assert!(layout.values().any(way_in), "{}", print.id);
        }
    }

    /// 放在单元测试里：PR 的基本检查只跑单元测试，新厂房漏了图纸要在合入前拦下。
    #[test]
    fn every_plant_has_a_print() {
        for terminal in (0..).map_while(crate::plants::terminal_block) {
            let drawn = HALL_PRINTS.iter().any(|p| p.terminal_block == terminal);
            assert!(drawn, "{terminal} 没有厂房图纸");
        }
    }
}
