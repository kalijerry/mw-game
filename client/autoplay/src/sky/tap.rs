//! 刷石机接一只箱子：摆好以后等着圆石攒够，当存货取。

use crate::bot::{Bot, Stuck};
use crate::path::mid;
use mw_player::FrameInput;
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

    fn wait_tap(&mut self, chest: BlockPos, want: u32) -> Result<u32, Stuck> {
        // 两秒一块，多给一分钟。
        let limit = self.diary.all.secs.values().sum::<f64>() + f64::from(want) * 2.5 + 60.0;
        loop {
            let held = self.stored(chest, "cobble");
            if held >= want {
                return Ok(held);
            }
            if self.diary.all.secs.values().sum::<f64>() > limit {
                return Err(format!("刷石机一直不出圆石（箱子里 {held} 块）"));
            }
            for _ in 0..20 {
                self.tick(FrameInput::default());
            }
        }
    }

    /// 摆箱子和刷石机：人站在后头朝箱子看，刷石机就朝着箱子。
    fn build_tap(&mut self, depth: u32) -> Result<BlockPos, Stuck> {
        self.obtain("chest", 1, depth + 1)?;
        self.obtain("cobble_maker", 1, depth + 1)?;
        self.obtain("chest", 1, depth + 1)?;
        let me = self.cell();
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
                        match self
                            .place_at("chest", chest)
                            .and_then(|()| self.place_at("cobble_maker", maker))
                        {
                            Ok(()) => {
                                self.tap = Some(chest);
                                return Ok(chest);
                            }
                            Err(e) => return Err(e),
                        }
                    }
                }
            }
        }
        Err(why)
    }
}
