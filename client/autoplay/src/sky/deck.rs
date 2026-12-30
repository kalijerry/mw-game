//! 扩岛：先往东蹲着接圆石机器台面，再在电气段往西蹲着扩泥土树台，原岛草地留给树。

use super::plan::{
    east_deck_plan, pick_footing, valid_bridge_step, west_grove_plan, DeckCell, DECK_HALF_Z,
    DECK_WIDTH, FLOOR, ISLAND_SPAN,
};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 接不上时重头再试几轮。
const ROUNDS: u32 = 4;
/// 一次备多少圆石。
const COBBLE_LOT: u32 = 64;
/// 一次备多少泥土（空岛配方 4 堆肥出 4 泥土）。
const DIRT_LOT: u32 = 4;

impl Bot {
    /// 东侧机器台面接好了没有。
    pub fn decked(&self) -> bool {
        self.decked
    }

    /// 西侧泥土树台接好了没有。
    pub fn grove_expanded(&self) -> bool {
        self.grove_expanded
    }

    /// 按时代推进空岛扩建：筛矿段先接圆石台面，电气段再补西侧泥土树台。
    pub fn ensure_sky_space(&mut self, era: &str) -> Result<(), Stuck> {
        if !self.decked {
            self.widen_island()?;
        }
        if era == "电气" && !self.grove_expanded {
            self.expand_grove()?;
        }
        Ok(())
    }

    /// 站在留给树的草地或泥土树台列上时，先走到东侧圆石台面的空位上。
    pub(crate) fn step_onto_deck(&mut self) {
        if !self.kept_for_trees(self.cell()) {
            return;
        }
        let Ok(east) = self.island_edge(true) else {
            return;
        };
        let target = mid(BlockPos::new(east + DECK_WIDTH / 2, FLOOR + 1, 0));
        let _ = self.go(target, &move |bot, p| {
            p.x > east && !bot.kept_for_trees(p) && bot.stands(p)
        });
    }

    /// 把东侧圆石机器台面铺好；全部铺满才置 `decked = true`。
    pub fn widen_island(&mut self) -> Result<(), Stuck> {
        let east = self.island_edge(true)?;
        let plan = east_deck_plan(east);
        let done = self.build_deck_plan(plan, "扩岛");
        if done.is_ok() {
            self.decked = true;
        }
        done
    }

    /// 往西接一块带泥土种植格的安全树台（先备 4 块泥土与圆石，蹲着向虚空外搭）。
    pub fn expand_grove(&mut self) -> Result<(), Stuck> {
        let west = self.island_edge(false)?;
        self.get("dirt", DIRT_LOT)?;
        self.keep("dirt", DIRT_LOT);
        let plan = west_grove_plan(west);
        let res = self.build_deck_plan(plan, "扩树台");
        self.release("dirt", DIRT_LOT);
        if res.is_ok() {
            self.grove_expanded = true;
        }
        res
    }

    fn build_deck_plan(&mut self, plan: Vec<DeckCell>, tag: &str) -> Result<(), Stuck> {
        let mut left: Vec<DeckCell> = plan.into_iter().filter(|c| !self.is_solid(c.pos)).collect();
        let mut bad: Vec<(BlockPos, BlockPos)> = Vec::new();
        let mut rounds = 0;
        while !left.is_empty() {
            let me = self.feet();
            let next = left
                .iter()
                .enumerate()
                .filter_map(|(i, &cell)| Some((i, cell, self.footing(cell.pos, me, &bad)?)))
                .min_by(|a, b| {
                    mid(a.2)
                        .distance_squared(me)
                        .total_cmp(&mid(b.2).distance_squared(me))
                });
            let Some((i, cell, stand)) = next else {
                if rounds == ROUNDS {
                    return Err(format!("{tag}还有 {} 格没铺上", left.len()));
                }
                rounds += 1;
                bad.clear();
                continue;
            };
            let have_item = if cell.item == "dirt" {
                self.have(cell.item)
            } else {
                self.free(cell.item)
            };
            if have_item == 0 {
                let lot = if cell.item == "dirt" {
                    DIRT_LOT
                } else {
                    COBBLE_LOT
                };
                self.get(cell.item, lot)?;
            }
            let goal = mid(stand).with_y(stand.y as f32);
            let done = self
                .go(goal, &move |_, p| p == stand)
                .and_then(|()| self.sneak_place_edge(stand, cell.pos, cell.item));
            match done {
                Ok(()) => {
                    left.swap_remove(i);
                }
                Err(e) if e == "材料用完" => {
                    let lot = if cell.item == "dirt" {
                        DIRT_LOT
                    } else {
                        COBBLE_LOT
                    };
                    self.get(cell.item, lot)?;
                }
                Err(e) => {
                    bad.push((cell.pos, stand));
                    self.diary.note(format!(
                        "{tag}从 {stand:?} 接 {:?}({}) 没成：{e}",
                        cell.pos, cell.item
                    ));
                }
            }
        }
        Ok(())
    }

    /// 蹲着贴向脚下支撑块侧面，把指定材料（圆石或泥土）安全接到虚空一侧并登记 `mine`。
    fn sneak_place_edge(&mut self, stand: BlockPos, at: BlockPos, item: &str) -> Result<(), Stuck> {
        let base = stand.offset([0, -1, 0]);
        if !valid_bridge_step(
            stand,
            at,
            self.is_solid(base),
            self.wet(base),
            self.name(base) == "base:leaves",
        ) {
            return Err("搭桥站位不安全".into());
        }
        if self.is_solid(at) {
            self.record_deck_cell(at, item);
            return Ok(());
        }
        if self.have(item) == 0 {
            return Err("材料用完".into());
        }
        self.hold(item)?;
        let deaths = self.diary.all.deaths;
        let d = Vec3::new((at.x - stand.x) as f32, 0.0, (at.z - stand.z) as f32);
        let edge = mid(stand).with_y(stand.y as f32) + d * 0.75;
        let face = mid(base) + d * 0.5;
        for i in 0..80 {
            if self.diary.all.deaths > deaths {
                return Err("搭桥时死了".into());
            }
            let on_stand_or_edge = self.cell() == stand || self.cell() == at.offset([0, 1, 0]);
            if !on_stand_or_edge || self.feet().y < stand.y as f32 - 0.5 {
                return Err("偏离搭桥站位".into());
            }
            if self.is_solid(self.cell().offset([0, 1, 0])) {
                self.escape_leaves();
                return Err("搭桥时头顶被挡".into());
            }
            if self.have(item) == 0 {
                return Err("材料用完".into());
            }
            let ready = self
                .inv
                .held()
                .is_some_and(|s| self.items.get(s.item).key == item);
            if !ready {
                self.hold(item)?;
            }
            let gap = (edge - self.feet()).with_y(0.0).dot(d);
            let (mouse_delta, _) = self.turn_to(face - d * 0.02);
            let facing = self
                .game
                .player()
                .look
                .direction()
                .with_y(0.0)
                .normalize_or_zero()
                .dot(d);
            let mut input = FrameInput {
                mouse_delta,
                ..FrameInput::default()
            };
            input.movement.sneak = true;
            input.movement.sprint = false;
            input.sprint_pressed = false;
            input.movement.jump = false;
            input.movement.forward = if gap > 0.05 && facing.abs() > 0.7 {
                facing.signum()
            } else {
                0.0
            };
            input.use_pressed = ready && gap < 0.14 && i % 5 == 0;
            self.tick(input);
            if self.is_solid(at) {
                self.record_deck_cell(at, item);
                return Ok(());
            }
        }
        Err("搭桥没成功".into())
    }

    fn record_deck_cell(&mut self, at: BlockPos, item: &str) {
        self.mine.insert([at.x, at.y, at.z]);
        self.placed_as.insert([at.x, at.y, at.z], item.to_owned());
    }

    /// 原岛草地/泥土的东西边界 `x`（扫描多行，避免中线偶发缺块导致找不到岛边）。
    pub(super) fn island_edge(&self, east: bool) -> Result<Coord, Stuck> {
        let mut found: Option<Coord> = None;
        for z in -DECK_HALF_Z..=DECK_HALF_Z {
            for x in -ISLAND_SPAN..=ISLAND_SPAN {
                let p = BlockPos::new(x, FLOOR, z);
                if matches!(self.name(p), "base:grass" | "base:dirt") {
                    found = Some(match (found, east) {
                        (None, _) => x,
                        (Some(cur), true) => cur.max(x),
                        (Some(cur), false) => cur.min(x),
                    });
                }
            }
        }
        found.ok_or_else(|| "找不到岛边".to_owned())
    }

    /// 能往 `at` 接一块的安全站位。
    fn footing(&self, at: BlockPos, me: Vec3, bad: &[(BlockPos, BlockPos)]) -> Option<BlockPos> {
        pick_footing(at, me, bad, |base| {
            let name = self.name(base);
            if !self.is_solid(base) || self.wet(base) || name == "base:leaves" {
                return None;
            }
            let s = base.offset([0, 1, 0]);
            if self.is_solid(s) || self.is_solid(s.offset([0, 1, 0])) || self.wet(s) {
                return None;
            }
            Some(self.is_usable(base))
        })
    }

    /// 台面接好后，原岛草/泥土及西侧泥土树台列（含上方多层）一律留给树，不再摆机器。
    pub(crate) fn kept_for_trees(&self, at: BlockPos) -> bool {
        if !self.decked {
            return false;
        }
        let base = BlockPos::new(at.x, FLOOR, at.z);
        matches!(self.name(base), "base:grass" | "base:dirt")
    }
}
