//! 把一条流体做法展成接管图：从源头机器一级接一级流到出成品的那台。
//!
//! 只读流体配方表，不认识世界和玩家。主线上进两种流体的级，第二种各另起一条支线；
//! 主线内部只从上一级的第一个输出罐取（管子默认只抽那一个）；支线内部和支线末端可以取第二个罐。

use mw_items::FluidRecipe;
use std::collections::BTreeSet;

/// 线上的一级。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stage {
    /// 摆哪台机器，物品键。
    pub(crate) machine: String,
    /// 这一级要出的东西：最后一级是成品，前面的是流体。
    pub(crate) product: String,
    /// 跑一次要投的固体料。
    pub(crate) items: Vec<(String, u32)>,
    /// 这条配方的全部进料名（固体和流体），好在机器上点中它。
    pub(crate) inputs: Vec<String>,
    /// 跑一次要进多少毫升流体；源头为 0。
    pub(crate) ml_in: u32,
    /// 跑一次出多少（件或毫升）。
    pub(crate) out: u32,
    /// 下一级从这台的第几个输出罐取，从 1 起；只有支线内部会不是 1。
    pub(crate) feed: u8,
    /// 这台机器出的、火炬烧得掉的流体：（第几个输出罐，从 1 起；跑一次的毫升数）。
    pub(crate) gases: Vec<(u8, u32)>,
    /// 要接火炬的输出罐；由 [`super::vent`] 按要跑的次数定。
    pub(crate) vent: Option<u8>,
}

/// 一条做法要摆的线。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    /// 主线，源头在前，出成品的那台在末尾。
    pub(crate) main: Vec<Stage>,
    /// 第二种流体的支线，按接进主线的先后排。
    pub(crate) sides: Vec<Side>,
}

/// 一条支线。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Side {
    /// 源头在前，末尾那级接进主线。
    pub(crate) stages: Vec<Stage>,
    /// 接支线的那台跑一次要从支线进多少毫升。
    pub(crate) ml: u32,
    /// 主线上接支线的那一级。
    pub(crate) join: usize,
    /// 支线末级要从它的第几个输出罐取，从 1 起。
    pub(crate) outlet: u8,
}

/// 查表要用到的几样东西。
pub(crate) struct Catalog<'a> {
    /// 全部流体配方。
    pub(crate) fluids: &'a [FluidRecipe],
    /// 做这条配方要摆哪台机器。
    pub(crate) machine: &'a dyn Fn(&FluidRecipe) -> String,
    /// 一件东西估计要多久拿到；拿不到为无穷大。
    pub(crate) cost: &'a dyn Fn(&str) -> f64,
}

impl Catalog<'_> {
    /// `r` 的流体产物里有火炬工序的那些。
    fn gases(&self, r: &FluidRecipe) -> Vec<(u8, u32)> {
        let burns = |k: &str| {
            let mut flare = self.fluids.iter().filter(|f| f.station == super::FLARE);
            flare.any(|f| f.fluids_in.first().is_some_and(|i| i.0 == k))
        };
        let outs = (1u8..).zip(&r.fluids_out);
        let gases = outs.filter(|(_, (k, _))| burns(k));
        gases.map(|(at, (_, ml))| (at, *ml)).collect()
    }

    /// 投料和机器加起来有多贵；进料流体另算。
    fn price(&self, r: &FluidRecipe) -> f64 {
        let items: f64 = r
            .items_in
            .iter()
            .map(|(k, n)| (self.cost)(k) * f64::from(*n))
            .sum();
        items + (self.cost)(&(self.machine)(r))
    }

    /// 出 `product`、按 `inputs` 进料要摆的线。`busy` 是正在凑的东西，当料用就绕成圈了。
    pub(crate) fn plan(
        &self,
        product: &str,
        inputs: &[(String, u32)],
        busy: &[String],
    ) -> Result<Plan, String> {
        let same = |r: &&FluidRecipe| {
            let mine = r.items_in.iter().chain(&r.fluids_in);
            mine.eq(inputs.iter())
        };
        let gives = |r: &&FluidRecipe| {
            let mut all = r.items_out.iter().chain(&r.fluids_out);
            all.any(|(k, _)| k == product)
        };
        let target = self.fluids.iter().filter(gives).find(same);
        let target = target.ok_or_else(|| format!("流体配方表里没有出 {product} 的这条做法"))?;
        let mut used: BTreeSet<String> = busy.iter().cloned().collect();
        used.insert(product.to_owned());
        let mut sides = Vec::new();
        let main = self.up(target, product, &mut used, Some(&mut sides))?;
        Ok(Plan { main, sides })
    }

    /// 出 1000 毫升要摆的机器和投料加起来有多贵。按跑几次算料：一块铁锭只化出
    /// 100 毫升，不能当成和高炉一炉同样多。
    fn total(&self, line: &[Stage]) -> f64 {
        let lots = line.last().map_or(1, |s| 1000u32.div_ceil(s.out.max(1)));
        line.iter()
            .zip(runs(line, lots))
            .map(|(s, n)| {
                let items = s.items.iter();
                let items: f64 = items.map(|(k, c)| (self.cost)(k) * f64::from(*c)).sum();
                items * f64::from(n) + (self.cost)(&s.machine)
            })
            .sum()
    }

    /// 这种流体可以出在前 `outlets` 个输出罐里；一并返回用的是第几个，从 1 起。
    fn source(
        &self,
        fluid: &str,
        outlets: usize,
        used: &mut BTreeSet<String>,
        branch: Option<&mut Vec<Side>>,
    ) -> Result<(Vec<Stage>, u8), String> {
        if !used.insert(fluid.to_owned()) {
            return Err(format!("{fluid} 的做法绕成了圈"));
        }
        let bucket = format!("bucket_{fluid}");
        let makers = self
            .fluids
            .iter()
            .filter_map(|m| {
                let mut outs = m.fluids_out.iter().take(outlets);
                let at = outs.position(|(k, _)| k == fluid)?;
                Some((m, at as u8 + 1))
            })
            .filter(|(m, _)| m.items_in.iter().all(|(k, _)| *k != bucket))
            .filter(|(m, _)| self.price(m).is_finite());
        let mut why = format!("{fluid} 没有拿得到的来源");
        let mut found: Option<(Vec<Stage>, f64, Vec<Side>, u8)> = None;
        for (m, outlet) in makers {
            let mut own = Vec::new();
            let inner = branch.is_some().then_some(&mut own);
            match self.up(m, fluid, used, inner) {
                Ok(line) => {
                    let side: f64 = own.iter().map(|b| self.total(&b.stages)).sum();
                    let price = self.total(&line) + side;
                    if found.as_ref().is_none_or(|(_, was, ..)| price < *was) {
                        found = Some((line, price, own, outlet));
                    }
                }
                Err(e) => why = e,
            }
        }
        used.remove(fluid);
        let (line, _, own, outlet) = found.ok_or(why)?;
        if let Some(sides) = branch {
            sides.extend(own);
        }
        Ok((line, outlet))
    }

    /// 以 `r` 收尾的直线，源头在前。`branch` 为空表示这条线本身是支线，不许再分叉。
    fn up(
        &self,
        r: &FluidRecipe,
        product: &str,
        used: &mut BTreeSet<String>,
        mut branch: Option<&mut Vec<Side>>,
    ) -> Result<Vec<Stage>, String> {
        let mut outs = r.items_out.iter().chain(&r.fluids_out);
        let out = outs.find(|(k, _)| k == product).map_or(0, |(_, n)| *n);
        let stage = Stage {
            machine: (self.machine)(r),
            product: product.to_owned(),
            items: r.items_in.clone(),
            inputs: r
                .items_in
                .iter()
                .chain(&r.fluids_in)
                .map(|i| i.0.clone())
                .collect(),
            ml_in: r.fluids_in.first().map_or(0, |(_, n)| *n),
            out,
            feed: 1,
            gases: self.gases(r),
            vent: None,
        };
        if let Some((k, _)) = r.items_in.iter().find(|(k, _)| used.contains(k)) {
            return Err(format!("{product} 要先有 {k}，绕成了圈"));
        }
        let (fluid, second) = match r.fluids_in.as_slice() {
            [] => return Ok(vec![stage]),
            [(fluid, _)] => (fluid, None),
            [(fluid, _), second] if branch.is_some() => (fluid, Some(second)),
            [_, _] => return Err(format!("{product} 要两种流体进料，这里接不了第二条支线")),
            _ => return Err(format!("{product} 要三种以上流体进料，还不会接")),
        };
        // 先展开上游，支线就按接进主线的先后排好。
        let inner = branch.as_deref_mut();
        let (mut line, feed) = match self.source(fluid, 1, used, inner) {
            // 支线内部两级之间贴得了泵件：头一个罐出不了的，第二个罐也行（焦炉煤气）。
            Err(_) if branch.is_none() => self.source(fluid, 2, used, None)?,
            other => other?,
        };
        if let Some(last) = line.last_mut() {
            last.feed = feed;
        }
        if let (Some((other, ml)), Some(sides)) = (second, branch) {
            // 支线末端贴得了泵件，第二个输出罐也取得到。
            let (stages, outlet) = self.source(other, 2, used, None)?;
            sides.push(Side {
                stages,
                ml: *ml,
                join: line.len(),
                outlet,
            });
        }
        line.push(stage);
        Ok(line)
    }
}

/// 支线末级要跑几次：主线末级做 `lots` 次，每次进 `ml` 毫升。
pub(crate) fn side_lots(side: &[Stage], ml: u32, lots: u32) -> u32 {
    side.last()
        .map_or(0, |s| (ml * lots).div_ceil(s.out.max(1)))
}

/// 最后一级做 `lots` 次时，每一级各要跑几次。
pub(crate) fn runs(line: &[Stage], lots: u32) -> Vec<u32> {
    let mut out = vec![0; line.len()];
    let mut need = lots;
    for i in (0..line.len()).rev() {
        out[i] = need;
        if i > 0 {
            need = (need * line[i].ml_in).div_ceil(line[i - 1].out.max(1));
        }
    }
    out
}

#[cfg(test)]
mod tests;
