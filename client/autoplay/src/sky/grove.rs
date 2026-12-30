//! 岛上的树场：砍树干、敲树叶收树苗并防止困在树冠里，补种在草地和西侧泥土树台上。

use super::plan::{
    leaf_escape_cells, sort_tree_spots, tree_spot_ok, FLOOR, SCAN_HALF_Z, SCAN_MAX_X, SCAN_MIN_X,
};
use crate::bot::{Bot, Stuck};
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 树能长到的高度范围（覆盖常规圆冠与宽冠）。
const HEIGHTS: std::ops::RangeInclusive<Coord> = 64..=76;
/// 查挡光时比树高再往上看几格。
const SKY: Coord = 16;
/// 原岛同时种几棵。
const BASE_PLOTS: usize = 3;
/// 西侧泥土树台建成后同时种几棵。
const EXPANDED_PLOTS: usize = 6;
/// 敲树叶时最多收这么多棵苗。
const STOCK: u32 = 32;

impl Bot {
    /// 让背包里没留用的原木到 `n` 根。
    pub(crate) fn fell(&mut self, n: u32) -> Result<(), Stuck> {
        let out = self.fell_inner(n);
        self.return_to_floor();
        out
    }

    fn fell_inner(&mut self, n: u32) -> Result<(), Stuck> {
        while self.free("log") < n {
            if self.late() {
                return Err(format!("超过时限还差 {} 根原木", n - self.free("log")));
            }
            self.escape_leaves();
            let had = self.free("log");
            let before = self.growing("base:log").len();
            let hit = self.harvest("base:log", "log", n);
            let after = self.growing("base:log").len();
            if hit && self.free("log") > had {
                // 每砍完一批树干或树干清空就顺手敲树叶，保住树苗库存并清出低垂树冠。
                if after < before && (after == 0 || self.free("sapling_oak") < STOCK / 2) {
                    self.harvest("base:leaves", "sapling_oak", STOCK);
                    self.clear_low_leaves();
                }
                continue;
            }
            if before > 0 && !hit {
                // 有树干但够不着：多半被低垂树叶挡住，先敲树叶再试。
                if self.harvest("base:leaves", "sapling_oak", STOCK) {
                    continue;
                }
            }
            self.replant()?;
            for _ in 0..200 {
                self.tick(FrameInput::default());
            }
        }
        Ok(())
    }

    /// 砍完树或敲完树冠后回到岛面高度（`FLOOR + 1`），免得滞留在树干/树叶上导致后续摆机找不到地。
    fn return_to_floor(&mut self) {
        let me = self.cell();
        if me.y <= FLOOR + 1 {
            return;
        }
        let goal = crate::path::mid(BlockPos::new(0, FLOOR + 1, 0));
        let _ = self.go(goal, &|bot, p| p.y == FLOOR + 1 && bot.stands(p));
    }

    /// 困在树叶里、被低垂树叶顶头或站在高处树冠上时，主动敲开脱困。
    pub(crate) fn escape_leaves(&mut self) {
        if !self.sky {
            return;
        }
        let me = self.cell();
        let trapped = self.name(me) == "base:leaves"
            || self.name(me.offset([0, 1, 0])) == "base:leaves"
            || (me.y > FLOOR + 1 && self.name(me.offset([0, -1, 0])) == "base:leaves");
        if !trapped {
            return;
        }
        let safe_drop = self.is_solid(BlockPos::new(me.x, FLOOR, me.z));
        for p in leaf_escape_cells(me, safe_drop) {
            if self.name(p) == "base:leaves" {
                let _ = self.break_cell(p);
            }
        }
    }

    /// 清掉人行高度（`FLOOR + 1..=FLOOR + 2`）上挡路和压住种植格的低矮树叶。
    fn clear_low_leaves(&mut self) {
        for y in FLOOR + 1..=FLOOR + 2 {
            for x in SCAN_MIN_X..=SCAN_MAX_X {
                for z in -SCAN_HALF_Z..=SCAN_HALF_Z {
                    let p = BlockPos::new(x, y, z);
                    if self.name(p) == "base:leaves" {
                        let _ = self.reach(p).and_then(|()| self.break_cell(p));
                    }
                }
            }
        }
    }

    /// 树场范围内叫 `name` 的方块，从低到高。
    fn growing(&self, name: &str) -> Vec<BlockPos> {
        let mut out = Vec::new();
        for y in HEIGHTS {
            for x in SCAN_MIN_X..=SCAN_MAX_X {
                for z in -SCAN_HALF_Z..=SCAN_HALF_Z {
                    let p = BlockPos::new(x, y, z);
                    if self.name(p) == name {
                        out.push(p);
                    }
                }
            }
        }
        out
    }

    /// 所有可供种树的草地与泥土块（仅限 `FLOOR` 层）。
    fn tree_soils(&self) -> Vec<BlockPos> {
        let mut out = Vec::new();
        for x in SCAN_MIN_X..=SCAN_MAX_X {
            for z in -SCAN_HALF_Z..=SCAN_HALF_Z {
                let p = BlockPos::new(x, FLOOR, z);
                if matches!(self.name(p), "base:grass" | "base:dirt") {
                    out.push(p);
                }
            }
        }
        out
    }

    /// 挨个敲掉够得着的，按需捡起掉落物；敲到过任何一个返回真。
    fn harvest(&mut self, block: &str, item: &str, want: u32) -> bool {
        let mut any = false;
        let is_leaves = block == "base:leaves";
        let item_id = self.id(item).ok();
        let mut broken = 0u32;
        for at in self.growing(block) {
            if self.free(item) >= want || self.late() {
                break;
            }
            let had = self.have(item);
            if self.reach(at).and_then(|()| self.break_cell(at)).is_ok() {
                any = true;
                broken += 1;
                if !is_leaves
                    || broken.is_multiple_of(6)
                    || item_id.is_some_and(|id| self.game.loose_items().any(|d| d.item == id.0))
                {
                    self.pick_up(item, had);
                }
            }
        }
        if is_leaves && any && self.free(item) < want {
            let had = self.have(item);
            self.pick_up(item, had);
        }
        any
    }

    fn plot_target(&self) -> usize {
        if self.grove_expanded {
            EXPANDED_PLOTS
        } else {
            BASE_PLOTS
        }
    }

    /// 没树可砍：补种树苗，优先种在西侧泥土树台和远离东侧机器台面的位置。
    fn replant(&mut self) -> Result<(), Stuck> {
        let target = self.plot_target();
        let planted = self.saplings_in_light();
        if planted >= target {
            return Ok(());
        }
        let need = (target - planted) as u32;
        if self.free("sapling_oak") < need {
            let had = self.have("sapling_oak");
            self.pick_up("sapling_oak", had);
        }
        self.fetch("sapling_oak", need);
        if self.free("sapling_oak") < need {
            self.harvest("base:leaves", "sapling_oak", need);
        }
        let east = self.island_edge(true).unwrap_or(4);
        let mut existing = self.growing("base:sapling_oak");
        let mut spots: Vec<BlockPos> = self
            .tree_soils()
            .into_iter()
            .map(|p| p.offset([0, 1, 0]))
            .filter(|&up| {
                !self.is_solid(up)
                    && !self.wet(up)
                    && self.sunlit(up)
                    && tree_spot_ok(up, east, &[])
            })
            .collect();
        sort_tree_spots(&mut spots);
        for at in spots {
            if self.free("sapling_oak") == 0 || self.saplings_in_light() >= target {
                break;
            }
            if !tree_spot_ok(at, east, &existing) {
                continue;
            }
            if self.place_firmly("sapling_oak", at).is_ok() {
                existing.push(at);
            }
        }
        if self.growing("base:sapling_oak").is_empty() {
            return Err("树砍完了，树叶也没敲出能种的树苗".into());
        }
        Ok(())
    }

    fn saplings_in_light(&self) -> usize {
        self.growing("base:sapling_oak")
            .into_iter()
            .filter(|&p| self.sunlit(p))
            .count()
    }

    /// 头顶一直到树能长到的高处都没有挡光的方块。
    fn sunlit(&self, at: BlockPos) -> bool {
        (at.y + 1..=*HEIGHTS.end() + SKY).all(|y| {
            let p = BlockPos::new(at.x, y, at.z);
            !self.is_solid(p) || self.name(p) == "base:leaves"
        })
    }
}
