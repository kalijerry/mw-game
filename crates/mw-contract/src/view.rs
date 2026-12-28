//! 办事处和工地台给页面看的现状。

use crate::board::{Check, Stage};
use crate::office::wanted;
use crate::{Board, Book, Kind, Pos, SiteRule, Stock};

/// 办事处为什么停着或在做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfficeState {
    /// 没电。
    NoPower,
    /// 没签合同。
    Idle,
    /// 有货要检，旁边没有检测台。
    NoBench,
    /// 货齐了，但成套件太大运不出去。
    NoExit,
    /// 正在收货、检测。
    Gathering,
    /// 成套箱封好了，等工地收齐。
    Shipping,
}

/// 分项的送样情况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    /// 没送样，来货逐批检。
    Batches,
    /// 在凑样品。
    Collecting,
    /// 在检测，还剩几毫秒。
    Testing(u64),
    /// 通过了，整批免检。
    Passed,
    /// 换购的货，逐批检。
    Swapped,
}

/// 一个分项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LotView {
    /// 分项名。
    pub id: String,
    /// 现在按哪种做法；换购时是空的。
    pub spec: Option<String>,
    /// 要什么、验收合格了几件、收下还没检完几件。
    pub items: Vec<(String, u64, u64, u64)>,
    /// 送样情况。
    pub sample: Sample,
    /// 能不能换做法、送样、换购。
    pub can_cycle: bool,
    /// 能不能送样。
    pub can_sample: bool,
    /// 能不能换购，换购要交什么。
    pub swap: Option<Stock>,
}

/// 办事处页面。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfficeView {
    /// 现状。
    pub state: OfficeState,
    /// 检测台数。
    pub benches: u8,
    /// 签下的或正翻看的合同。
    pub contract: Option<String>,
    /// 签了没有。
    pub signed: bool,
    /// 合同大小。
    pub kind: Option<Kind>,
    /// 第几期、共几期（从 1 数）。
    pub phase: (usize, usize),
    /// 工地要求。
    pub site: Option<SiteRule>,
    /// 这一期的成套箱数。
    pub crates: u64,
    /// 这一期的货款。
    pub reward: Stock,
    /// 分项。
    pub lots: Vec<LotView>,
    /// 现在能不能撤。
    pub can_cancel: bool,
    /// 能翻看的合同有几张。
    pub offered: usize,
}

/// 工地台为什么停着。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteState {
    /// 没电。
    NoPower,
    /// 没有等成套箱的项目认这里（太近、旁边没水，或还没封箱）。
    Waiting,
    /// 正在收箱。
    Receiving,
}

/// 工地台页面。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteView {
    /// 现状。
    pub state: SiteState,
    /// 旁边有没有水。
    pub water: bool,
    /// 认这里的项目：名字、第几期、收到几箱、要几箱。
    pub projects: Vec<(String, usize, u64, u64)>,
    /// 这里还要收的成套箱：物品名和还差几箱。
    pub wants: Vec<(String, u64)>,
    /// 还有多少格没长出来。
    pub building: usize,
}

impl Board {
    /// `at` 处办事处的现状；那里不是办事处为 `None`。
    pub fn office_view(&self, book: &Book, at: Pos) -> Option<OfficeView> {
        let office = self.office(at)?;
        let offered = self.offered(book);
        let signed = office.contract.as_deref().and_then(|id| book.get(id));
        let shown = signed.or_else(|| offered.get(office.page % offered.len().max(1)).copied());
        let progress = shown.and_then(|c| self.active.get(&c.id));
        let fresh = crate::Progress::default();
        let p = progress.unwrap_or(&fresh);
        let phase = shown.and_then(|c| c.phases.get(p.phase));
        let gathering = signed.is_some() && p.stage == Stage::Gathering;
        let mut lots = Vec::new();
        for (lot, (id, need)) in phase
            .iter()
            .flat_map(|ph| &ph.lots)
            .zip(shown.map_or_else(Vec::new, |c| wanted(c, p)))
        {
            let state = p.lots.get(id).cloned().unwrap_or_default();
            let swapped = p.is_swapped(id);
            let sample = match (swapped, &state.sample, &state.sampling) {
                (true, ..) => Sample::Swapped,
                (_, Check::Passed, _) => Sample::Passed,
                (_, Check::Testing(left), _) => Sample::Testing(*left),
                (_, Check::None, Some(_)) => Sample::Collecting,
                _ => Sample::Batches,
            };
            // 封箱时台上的账已清，发货期间按收齐显示。
            let sealed = p.stage == Stage::Shipping;
            let items = need.iter().map(|(item, &n)| {
                let ok = state.accepted.get(item).copied().unwrap_or(0);
                let shown = if sealed { n } else { ok };
                (item.clone(), n, shown, state.held(item) - ok)
            });
            let spec = lot.specs.get(state.spec).filter(|_| !swapped);
            lots.push(LotView {
                id: id.to_owned(),
                spec: spec.filter(|_| lot.specs.len() > 1).map(|s| s.id.clone()),
                items: items.collect(),
                sample,
                can_cycle: gathering && !swapped && lot.specs.len() > 1,
                can_sample: gathering && sample == Sample::Batches,
                swap: (gathering && p.swapped.is_none() && !lot.swap.is_empty())
                    .then(|| lot.swap.clone()),
            });
        }
        let waiting = lots.iter().any(|l| l.items.iter().any(|i| i.3 > 0));
        let ready = !lots.is_empty() && lots.iter().all(|l| l.items.iter().all(|i| i.2 >= i.1));
        let oversize = shown.is_some_and(|c| c.site.as_ref().is_some_and(|s| s.oversize));
        let state = match (office.powered, signed.is_some(), p.stage) {
            (false, ..) => OfficeState::NoPower,
            (_, false, _) => OfficeState::Idle,
            (_, _, Stage::Shipping) => OfficeState::Shipping,
            _ if ready && oversize && !office.exit => OfficeState::NoExit,
            _ if office.benches == 0 && waiting => OfficeState::NoBench,
            _ => OfficeState::Gathering,
        };
        Some(OfficeView {
            state,
            benches: office.benches,
            contract: shown.map(|c| c.id.clone()),
            signed: signed.is_some(),
            kind: shown.map(|c| c.kind),
            phase: (p.phase + 1, shown.map_or(0, |c| c.phases.len())),
            site: shown.and_then(|c| c.site.clone()),
            crates: phase.map_or(0, |ph| ph.crates),
            reward: phase.map_or_else(Stock::new, |ph| ph.reward.clone()),
            lots,
            can_cancel: signed.is_some() && p.stage == Stage::Gathering,
            offered: offered.len(),
        })
    }

    /// `at` 处工地台的现状；那里不是工地台为 `None`。
    pub fn site_view(&self, book: &Book, at: Pos) -> Option<SiteView> {
        let desk = &self.sites.iter().find(|s| s.0 == at)?.1;
        let mut wants = Vec::new();
        let projects: Vec<(String, usize, u64, u64)> = self
            .active
            .iter()
            .filter_map(|(id, p)| {
                let c = book.get(id)?;
                let rule = c.site.as_ref()?;
                // 认准了这处工地的项目，两期之间也列着；还没认地的只在发货时列。
                let here = match p.site {
                    Some((locked, _)) => locked == at,
                    None => {
                        p.stage == Stage::Shipping
                            && crate::site::fits(rule, p.packed_at, at, desk.water)
                    }
                };
                let phase = c.phases.get(p.phase)?;
                if !here {
                    return None;
                }
                if p.stage == Stage::Shipping {
                    let left = phase.crates.saturating_sub(p.received);
                    wants.push((rule.crate_item.clone(), left));
                }
                Some((id.clone(), p.phase + 1, p.received, phase.crates))
            })
            .collect();
        let state = match (desk.powered, projects.is_empty()) {
            (false, _) => SiteState::NoPower,
            (_, true) => SiteState::Waiting,
            _ => SiteState::Receiving,
        };
        Some(SiteView {
            state,
            water: desk.water,
            projects,
            wants,
            building: self.builds.len(),
        })
    }
}
