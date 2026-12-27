//! 一张在办合同、一个办事处、一座工地台各自记着什么。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Pos, Stock};

/// 一张合同走到哪。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stage {
    /// 在办事处收货。
    #[default]
    Gathering,
    /// 成套箱已经封好，等工地收齐。
    Shipping,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Check {
    #[default]
    None,
    /// 样品在检测，还剩几毫秒。
    Testing(u64),
    Passed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LotState {
    pub spec: usize,
    pub sample: Check,
    /// 要送样，样品还没收齐时放在这里。
    pub sampling: Option<Stock>,
    /// 验收合格的货。
    pub accepted: Stock,
    /// 收下了、还没检的货。
    pub queue: Stock,
    /// 正在检测台上的一批，和还剩几毫秒。
    pub bench: Option<(Stock, u64)>,
}

impl LotState {
    pub fn held(&self, item: &str) -> u64 {
        let batch = self.bench.as_ref().map(|b| &b.0);
        let piles = [Some(&self.accepted), Some(&self.queue), batch];
        let extra = self.sampling.as_ref();
        let all = piles.into_iter().chain([extra]).flatten();
        all.filter_map(|s| s.get(item)).sum()
    }

    /// 取出手上全部的货。
    pub fn drain(&mut self) -> Stock {
        let mut out = std::mem::take(&mut self.accepted);
        let batch = self.bench.take().map(|b| b.0);
        for pile in [
            Some(std::mem::take(&mut self.queue)),
            batch,
            self.sampling.take(),
        ] {
            for (item, n) in pile.into_iter().flatten() {
                add(&mut out, &item, n);
            }
        }
        out
    }
}

/// 一张在办的合同。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    /// 经办的办事处；办事处拆了是空的，等别的接手。
    pub office: Option<Pos>,
    /// 走到第几期，从 0 数。
    pub phase: usize,
    /// 这一期走到哪一步。
    pub stage: Stage,
    pub(crate) lots: BTreeMap<String, LotState>,
    /// 有多种做法的分项最后按哪种交的。
    #[serde(default)]
    pub(crate) chosen: BTreeMap<String, String>,
    /// 换购了哪一期的哪个分项。
    pub(crate) swapped: Option<(usize, String)>,
    /// 封箱时办事处在哪，量工地距离用。
    pub(crate) packed_at: Pos,
    /// 这一期工地已经收到几箱。
    pub(crate) received: u64,
    /// 工地台和朝向；第一箱到了就定下。
    pub(crate) site: Option<(Pos, u8)>,
}

impl Progress {
    pub(crate) fn is_swapped(&self, lot: &str) -> bool {
        self.swapped
            .as_ref()
            .is_some_and(|(p, l)| *p == self.phase && l == lot)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Office {
    pub contract: Option<String>,
    /// 翻到第几张。
    pub page: usize,
    pub benches: u8,
    /// 有没有大件运出通道，宿主看过世界后告知。
    #[serde(default)]
    pub exit: bool,
    #[serde(skip)]
    pub powered: bool,
    /// 欠着没放进出货格的货款和退货。
    pub owed: Stock,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SiteDesk {
    pub turn: u8,
    pub water: bool,
    #[serde(skip)]
    pub powered: bool,
    pub owed: Stock,
}

pub(crate) fn add(stock: &mut Stock, item: &str, n: u64) {
    if n > 0 {
        *stock.entry(item.to_owned()).or_default() += n;
    }
}
