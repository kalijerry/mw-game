//! 合成、烧炼、浇铸，以及“我要若干件某物”这件事本身：挑最省的做法，把缺的料逐层补齐。

use crate::bot::{Bot, Stuck};
use crate::endgame::star_smelter::{CATALYST_FORGE_CONTROLLER, STAR_FORGE_CONTROLLER};
use crate::endgame::PARTICLE_COLLECTOR;
use crate::fluid::is_fluid_way;
use crate::hands::inv;
use crate::know::{How, Way};
use mw_items::{Kind, Recipe};
use mw_play::{Action, ContainerOp};
use mw_player::FrameInput;
use mw_world::BlockPos;
mod craft;
pub use craft::boxed;

/// 逐层补料最多几层。
const DEEPEST: u32 = 24;
/// 一次合成最多做几份，受合成格堆叠和一次取成品的上限限制。
const MOST_BATCH: u32 = 64;
/// 排做法时流体配方的价钱乘几。
const FLUID_WEIGHT: f64 = 4.0;

impl Bot {
    /// 弄到若干件没被留用的 `item`。
    pub fn get(&mut self, item: &str, n: u32) -> Result<(), Stuck> {
        self.obtain(item, n, 0)
    }

    pub(crate) fn obtain(&mut self, item: &str, n: u32, depth: u32) -> Result<(), Stuck> {
        if self.free(item) >= n {
            return Ok(());
        }
        self.fetch(item, n);
        if self.free(item) >= n {
            return Ok(());
        }
        if self.late() {
            return Err(format!("超过时限，还没拿到 {item}"));
        }
        if depth > DEEPEST || self.chasing.iter().any(|k| k == item) {
            return Err(format!(
                "{item} 的做法绕成了圈（{}）",
                self.chasing.join(" → ")
            ));
        }
        self.chasing.push(item.to_owned());
        let out = self.best_way(item, n, depth);
        self.chasing.pop();
        out
    }

    fn best_way(&mut self, item: &str, n: u32, depth: u32) -> Result<(), Stuck> {
        let mut ways: Vec<Way> = match self.pinned.get(item) {
            Some(way) => vec![way.clone()],
            None => self.book.ways(item).to_vec(),
        };
        ways.retain(|w| self.book.way_cost(&self.items, w).is_finite());
        if ways.is_empty() {
            return Err(format!("{item} 没有任何拿得到的来源"));
        }
        // 正在凑的东西又当料或当工位用，这条做法走不通。
        ways.retain(|w| !self.chasing.iter().any(|k| w.needs(k)));
        if ways.is_empty() {
            return Err(format!(
                "{item} 的做法全都绕成了圈（{}）",
                self.chasing.join(" → ")
            ));
        }
        let price = |w: &Way| {
            // 手里有现成料的做法先用。
            let short: f64 = w
                .inputs
                .iter()
                .map(|(k, c)| (k, c.saturating_sub(self.free(k))))
                .filter(|(_, c)| *c > 0)
                .map(|(k, c)| f64::from(c) * self.book.cost(k) + self.hunt(k))
                .sum();
            // 还没有的工位要现做，整个算进这一次。
            let station = match w.station() {
                Some(s) if self.free(s) == 0 && self.placed(s).is_none() => self.book.cost(s),
                _ => 0.0,
            };
            // 眼下没见过的方块还得去找。
            let hunt = match w.how {
                How::Dig(b, _) if self.sense.count(b) == 0 => 60.0,
                _ => 0.0,
            };
            (short + w.secs) / f64::from(w.out) + (station + hunt) / f64::from(n)
        };
        // 摆管线又慢又费东西：流体做法要便宜好几倍才先用。
        let weighed = |w: &Way| price(w) * if is_fluid_way(w) { FLUID_WEIGHT } else { 1.0 };
        ways.sort_by(|a, b| weighed(a).total_cmp(&weighed(b)));
        let mut why = String::new();
        // 只试三条真做过的；撞上“绕成了圈”的不占名额，后面可能就有手工的做法。
        let mut tried = 0;
        for w in &ways {
            if tried == 3 {
                break;
            }
            match self.follow(item, w, n, depth) {
                Ok(()) => return Ok(()),
                Err(e) if self.late() => return Err(e),
                Err(e) => {
                    tried += u32::from(!e.contains("绕成了圈"));
                    // 最省的做法为什么不成最要紧；“绕成了圈”不说明问题，有别的原因就换掉。
                    if why.is_empty() || why.contains("绕成了圈") {
                        why = e;
                    }
                }
            }
        }
        Err(why)
    }

    /// 只能挖来、眼下又没见过的东西，加上去找的时间。
    fn hunt(&self, item: &str) -> f64 {
        let ways = self.book.ways(item);
        let unseen = |w: &Way| matches!(w.how, How::Dig(b, _) if self.sense.count(b) == 0);
        if !ways.is_empty() && ways.iter().all(unseen) {
            60.0
        } else {
            0.0
        }
    }

    fn follow(&mut self, item: &str, w: &Way, n: u32, depth: u32) -> Result<(), Stuck> {
        if let How::Dig(block, need) = &w.how {
            if let Some((kind, tier)) = need {
                self.arm(*kind, *tier, depth)?;
            }
            return self.dig_for(item, *block, n);
        }
        if w.how == How::Tap {
            return self.tap_cobble(n, depth);
        }
        if w.how == How::Grove {
            return self.fell(n);
        }
        let mut redo = 0;
        while self.free(item) < n {
            let before = self.free(item);
            let lots = (n - before).div_ceil(w.out).min(self.batch(w));
            let inputs = self.solid_inputs(w);
            self.supply(&inputs, lots, depth)?;
            let deaths = self.diary.all.deaths;
            let done = self.carry_out(w, lots, depth);
            for (k, c) in &inputs {
                self.release(k, c * lots);
            }
            // 半路死了丢了料，重新备一遍。
            let short = done.as_ref().is_err_and(|e| {
                e.contains("时少了") || e.contains("手上没有") || self.write_off(e, w)
            });
            if (self.diary.all.deaths > deaths || short) && redo < 4 && self.free(item) <= before {
                redo += 1;
                continue;
            }
            done?;
            if self.free(item) <= before {
                return Err(format!("照 {:?} 做了，{item} 却没有变多", w.how));
            }
        }
        Ok(())
    }

    fn batch(&self, w: &Way) -> u32 {
        let inputs = self.solid_inputs(w);
        let bulky = inputs.iter().map(|(_, c)| *c).max().unwrap_or(1);
        let most = (MOST_BATCH / bulky.max(1)).max(1);
        match is_fluid_way(w) {
            true => most.min(crate::fluid::MOST_RUNS),
            false => most,
        }
    }

    /// 备齐 `lots` 份料并留用。后备的料会挪用先备的时，留用让它另找来源。
    pub(crate) fn supply(
        &mut self,
        inputs: &[(String, u32)],
        lots: u32,
        depth: u32,
    ) -> Result<(), Stuck> {
        for (i, (k, c)) in inputs.iter().enumerate() {
            if let Err(e) = self.obtain(k, c * lots, depth + 1) {
                for (k, c) in &inputs[..i] {
                    self.release(k, c * lots);
                }
                return Err(e);
            }
            self.keep(k, c * lots);
        }
        Ok(())
    }

    /// 备一把够格的工具。
    pub fn arm(&mut self, kind: mw_world::ToolKind, tier: u8, depth: u32) -> Result<(), Stuck> {
        if self.best_tool(kind).is_some_and(|(_, t)| t.tier >= tier) {
            return Ok(());
        }
        let tools = self.book.tools(&self.items, kind, tier);
        let key = tools
            .first()
            .ok_or_else(|| format!("没有 {tier} 级的 {kind:?} 可做"))?
            .clone();
        self.obtain(&key, 1, depth + 1)
    }

    fn carry_out(&mut self, w: &Way, lots: u32, depth: u32) -> Result<(), Stuck> {
        match &w.how {
            How::Grid(id) => self.craft(id, lots, depth),
            How::Smelt(_) => self.smelt(&w.inputs, lots, w.secs, depth),
            How::Cast(i) => self.cast(*i, depth),
            How::Machine(station, _) if station == PARTICLE_COLLECTOR => {
                self.gather_particles(lots, depth)
            }
            How::Machine(station, _) if station == CATALYST_FORGE_CONTROLLER => {
                self.run_catalyst_forge(w, lots, depth)
            }
            How::Machine(station, _) if station == STAR_FORGE_CONTROLLER => {
                self.run_star_forge(w, lots, depth)
            }
            How::Machine(..) if is_fluid_way(w) => self.run_fluid(w, lots, depth),
            How::Machine(station, _) => self.process(station, w, lots, depth),
            How::Melt(from, to, _) => self.pour(from, to, w, lots, depth),
            How::Dig(..) | How::Grove | How::Tap => Ok(()),
        }
    }
}
