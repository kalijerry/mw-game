//! 刷石机接一只箱子：摆好以后等着圆石攒够，当存货取。

use super::plan::FLOOR;
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use mw_world::BlockPos;

/// 一次最多等这么多块，再多分几趟。
const LOT: u32 = 64;

impl Bot {
    /// 让背包里没留用的圆石到 `n` 块。
    pub(crate) fn tap_cobble(&mut self, n: u32, depth: u32) -> Result<(), Stuck> {
        while self.free("cobble") < n {
            let chest = match self.tap {
                Some(at) if self.game.chest_at(at).is_some() => at,
                _ => self.build_tap(depth)?,
            };
            let want = (n - self.free("cobble")).min(LOT);
            let held = self.wait_tap(chest, want)?;
            let before = self.free("cobble");
            self.note_store(chest, "cobble", held);
            self.fetch("cobble", n);
            if self.free("cobble") <= before {
                return Err("刷石机箱子里的圆石取不出来".into());
            }
        }
        Ok(())
    }

    /// 客户端只有开着箱子才看得见里面，所以先等够时间再开窗数。
    fn wait_tap(&mut self, chest: BlockPos, want: u32) -> Result<u32, Stuck> {
        let mut pause = f64::from(want) * 2.0;
        for _ in 0..4 {
            self.wait(pause as f32);
            self.open(chest, |o| o.chest.is_some())?;
            let held = self.stored(chest, "cobble");
            if held >= want {
                return Ok(held);
            }
            pause = f64::from(want - held) * 2.0 + 10.0;
        }
        // 这一套不出货：下回换个地方重摆。
        self.tap = None;
        Err("刷石机一直不出圆石".into())
    }

    /// 摆箱子和刷石机：人站在后头朝箱子看，刷石机就朝着箱子。
    fn build_tap(&mut self, depth: u32) -> Result<BlockPos, Stuck> {
        self.obtain("chest", 1, depth + 1)?;
        self.obtain("cobble_maker", 1, depth + 1)?;
        self.obtain("chest", 1, depth + 1)?;
        let cur = self.cell();
        let me = BlockPos::new(cur.x, FLOOR + 1, cur.z);
        let mut why = String::from("身边没有两格空地");
        for r in 0..5 {
            for x in -r..=r {
                for z in -r..=r {
                    for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
                        let back = me.offset([x, 0, z]);
                        let maker = back.offset(d);
                        let chest = maker.offset(d);
                        let free = |p: BlockPos, b: &Bot| {
                            !b.is_solid(p) && !b.wet(p) && b.is_solid(p.offset([0, -1, 0]))
                        };
                        if !(free(back, self) && free(maker, self) && free(chest, self)) {
                            continue;
                        }
                        if let Err(e) = self.go(mid(back), &|_, c| c == back) {
                            why = e;
                            continue;
                        }
                        let placed = self
                            .place_at("chest", chest)
                            .and_then(|()| self.place_at("cobble_maker", maker));
                        match placed {
                            Ok(()) => {
                                self.tap = Some(chest);
                                return Ok(chest);
                            }
                            Err(e) if self.have("chest") > 0 => why = e,
                            // 箱子已经摆下了：收回来再换地方。
                            Err(e) => {
                                why = e;
                                self.break_cell(chest)?;
                                self.pick_up("chest", 0);
                            }
                        }
                    }
                }
            }
        }
        Err(why)
    }
}
