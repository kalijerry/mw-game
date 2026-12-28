//! 岛上的树场：砍树干，敲树叶收树苗，种下等它长成再砍。

use crate::bot::{Bot, Stuck};
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 岛的水平范围和树能长到的高度。
const SPAN: Coord = 8;
const HEIGHTS: std::ops::RangeInclusive<Coord> = 64..=76;
/// 同时种几棵。
const PLOTS: usize = 2;

impl Bot {
    /// 让背包里没留用的原木到 `n` 根。
    pub(crate) fn fell(&mut self, n: u32) -> Result<(), Stuck> {
        while self.free("log") < n {
            if self.late() {
                return Err(format!("超过时限还差 {} 根原木", n - self.free("log")));
            }
            let had = self.free("log");
            if self.harvest("base:log", "log", n) && self.free("log") > had {
                continue;
            }
            self.replant()?;
            if std::env::var_os("MW_GROVE").is_some() {
                let logs = self.growing("base:log");
                eprintln!(
                    "grove logs {logs:?} saplings {:?} leaves {} saps {} t {:.0}",
                    self.growing("base:sapling_oak"),
                    self.growing("base:leaves").len(),
                    self.free("sapling_oak"),
                    self.diary.all.total(),
                );
                for at in logs.iter().take(2) {
                    let r = self.reach(*at).and_then(|()| self.break_cell(*at));
                    eprintln!("grove cut {at:?} {r:?}");
                }
            }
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
        let planted = self.growing("base:sapling_oak").len();
        if planted >= PLOTS {
            return Ok(());
        }
        let need = (PLOTS - planted) as u32;
        if self.free("sapling_oak") < need {
            self.harvest("base:leaves", "sapling_oak", need);
        }
        let mut spots = Vec::new();
        for p in self.growing("base:grass") {
            let up = p.offset([0, 1, 0]);
            // 离水和边上留一格，树冠别盖住出生点的工位。
            if !self.is_solid(up) && !self.wet(up) && p.x.abs() <= 3 && p.z.abs() <= 3 {
                spots.push(up);
            }
        }
        // 种在远离出生点的角上。
        spots.sort_by_key(|p| std::cmp::Reverse(p.x.abs() + p.z.abs()));
        for at in spots {
            if self.free("sapling_oak") == 0
                || self.growing("base:sapling_oak").len() >= PLOTS
            {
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
}
