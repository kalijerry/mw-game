//! 岛上的树场：砍树干，敲树叶收树苗，种下等它长成再砍。

use crate::bot::{Bot, Stuck};
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 岛的水平范围和树能长到的高度。
const SPAN: Coord = 8;
const HEIGHTS: std::ops::RangeInclusive<Coord> = 64..=76;
/// 查挡光时比树高再往上看几格。
const SKY: Coord = 16;
/// 同时种几棵。
const PLOTS: usize = 3;
/// 敲树叶时最多收这么多棵苗。
const STOCK: u32 = 32;

impl Bot {
    /// 让背包里没留用的原木到 `n` 根。
    pub(crate) fn fell(&mut self, n: u32) -> Result<(), Stuck> {
        while self.free("log") < n {
            if self.late() {
                return Err(format!("超过时限还差 {} 根原木", n - self.free("log")));
            }
            let had = self.free("log");
            let felled = self.growing("base:log").len();
            if self.harvest("base:log", "log", n) && self.free("log") > had {
                // 树干砍掉就趁早把树叶敲了：树苗是这座岛唯一补不回来的东西。
                if self.growing("base:log").len() < felled && self.growing("base:log").is_empty() {
                    self.harvest("base:leaves", "sapling_oak", STOCK);
                }
                continue;
            }
            self.replant()?;
            for _ in 0..200 {
                self.tick(FrameInput::default());
            }
        }
        Ok(())
    }

    /// 岛上叫 `name` 的方块，从低到高。
    fn growing(&self, name: &str) -> Vec<BlockPos> {
        let mut out = Vec::new();
        for y in HEIGHTS {
            for x in -SPAN..=SPAN {
                for z in -SPAN..=SPAN {
                    let p = BlockPos::new(x, y, z);
                    if self.name(p) == name {
                        out.push(p);
                    }
                }
            }
        }
        out
    }

    /// 挨个敲掉够得着的，捡起掉的东西；敲到过任何一个返回真。
    fn harvest(&mut self, block: &str, item: &str, want: u32) -> bool {
        let mut any = false;
        for at in self.growing(block) {
            if self.free(item) >= want || self.late() {
                break;
            }
            let had = self.have(item);
            if self.reach(at).and_then(|()| self.break_cell(at)).is_ok() {
                any = true;
                self.pick_up(item, had);
            }
        }
        any
    }

    /// 没树可砍：补种几棵。树苗从树叶里敲。
    fn replant(&mut self) -> Result<(), Stuck> {
        // 头顶被挡住的苗不长（多半是自己垫脚留下的方块），不算数。
        let planted = self.saplings_in_light();
        if planted >= PLOTS {
            return Ok(());
        }
        let need = (PLOTS - planted) as u32;
        // 枯叶自己掉的苗躺在地上，先去捡。
        if self.free("sapling_oak") < need {
            let had = self.have("sapling_oak");
            self.pick_up("sapling_oak", had);
        }
        self.fetch("sapling_oak", need);
        if self.free("sapling_oak") < need {
            self.harvest("base:leaves", "sapling_oak", need);
        }
        let mut spots = Vec::new();
        for p in self.growing("base:grass") {
            let up = p.offset([0, 1, 0]);
            // 离水和边上留一格，树冠别盖住出生点的工位。
            if !self.is_solid(up)
                && !self.wet(up)
                && self.sunlit(up)
                && p.x.abs() <= 3
                && p.z.abs() <= 3
            {
                spots.push(up);
            }
        }
        // 种在远离出生点的角上。
        spots.sort_by_key(|p| std::cmp::Reverse(p.x.abs() + p.z.abs()));
        for at in spots {
            if self.free("sapling_oak") == 0 || self.saplings_in_light() >= PLOTS {
                break;
            }
            let near = |q: &BlockPos| (q.x - at.x).abs() + (q.z - at.z).abs() < 4;
            if self.growing("base:sapling_oak").iter().any(near) {
                continue;
            }
            let _ = self.place_firmly("sapling_oak", at);
        }
        if self.growing("base:sapling_oak").is_empty() {
            return Err("树砍完了，树叶也没敲出能种的树苗".into());
        }
        Ok(())
    }

    fn saplings_in_light(&self) -> usize {
        let all = self.growing("base:sapling_oak").into_iter();
        all.filter(|&p| self.sunlit(p)).count()
    }

    /// 头顶一直到树能长到的高处都没有挡光的方块。
    fn sunlit(&self, at: BlockPos) -> bool {
        (at.y + 1..=*HEIGHTS.end() + SKY).all(|y| {
            let p = BlockPos::new(at.x, y, at.z);
            !self.is_solid(p) || self.name(p) == "base:leaves"
        })
    }
}
