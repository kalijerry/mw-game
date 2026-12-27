//! 办事处页面上能做的事：翻看、签约、定规格、送样、换购和撤单。

use crate::board::{add, Check, Progress, Stage};
use crate::office::wanted;
use crate::{Board, Book, Contract, Kind, Pos};

impl Board {
    /// 这张合同现在能不能签：区域权限够，只签一次的还没办过，也没在别处办着。
    pub fn open(&self, c: &Contract) -> bool {
        let allowed = c.requires.iter().all(|r| self.done(r) > 0);
        let again = c.kind == Kind::Small || self.done(&c.id) == 0;
        let free = self.active.get(&c.id).is_none_or(|p| p.office.is_none());
        allowed && again && free
    }

    /// 办事处能翻看的合同。
    pub(crate) fn offered<'a>(&self, book: &'a Book) -> Vec<&'a Contract> {
        book.contracts().iter().filter(|c| self.open(c)).collect()
    }

    /// 翻到下一张能签的合同。
    pub fn next(&mut self, book: &Book, at: Pos) -> bool {
        let n = self.offered(book).len();
        let Some(office) = self.office_mut(at).filter(|o| o.contract.is_none()) else {
            return false;
        };
        office.page = (office.page + 1) % n.max(1);
        true
    }

    /// 签下 `id`（或接手办到一半的）。
    pub fn take(&mut self, book: &Book, at: Pos, id: &str) -> bool {
        let Some(c) = book.get(id).filter(|c| self.open(c)) else {
            return false;
        };
        let Some(office) = self.office_mut(at).filter(|o| o.contract.is_none()) else {
            return false;
        };
        office.contract = Some(c.id.clone());
        office.page = 0;
        let progress = self
            .active
            .entry(c.id.clone())
            .or_insert_with(Progress::default);
        progress.office = Some(at);
        self.milestones.push("signed".to_owned());
        true
    }

    fn signed(&mut self, at: Pos) -> Option<(String, &mut Progress)> {
        let id = self.office(at)?.contract.clone()?;
        let progress = self.active.get_mut(&id)?;
        Some((id, progress))
    }

    /// 放下这张合同：手上的货退到出货格，办完的期数保留。成套箱已经封好时不能撤。
    pub fn cancel(&mut self, at: Pos) -> bool {
        let Some((id, p)) = self.signed(at) else {
            return false;
        };
        if p.stage == Stage::Shipping {
            return false;
        }
        let mut back = crate::Stock::new();
        for lot in p.lots.values_mut() {
            for (item, n) in lot.drain() {
                add(&mut back, &item, n);
            }
        }
        p.lots.clear();
        p.office = None;
        if p.swapped.as_ref().is_some_and(|s| s.0 == p.phase) {
            p.swapped = None;
        }
        if p.phase == 0 {
            self.active.remove(&id);
        }
        if let Some(office) = self.office_mut(at) {
            office.contract = None;
            for (item, n) in back {
                add(&mut office.owed, &item, n);
            }
        }
        true
    }

    fn lot_of(book: &Book, id: &str, phase: usize, lot: &str) -> Option<crate::Lot> {
        let lots = &book.get(id)?.phases.get(phase)?.lots;
        lots.iter().find(|l| l.id == lot).cloned()
    }

    /// 换下一种做法。收下的货退回，送样作废。
    pub fn cycle_spec(&mut self, book: &Book, at: Pos, lot: &str) -> bool {
        let Some((id, p)) = self.signed(at) else {
            return false;
        };
        let found = Self::lot_of(book, &id, p.phase, lot);
        let Some(found) = found.filter(|l| l.specs.len() > 1) else {
            return false;
        };
        if p.stage != Stage::Gathering || p.is_swapped(lot) {
            return false;
        }
        let state = p.lots.entry(lot.to_owned()).or_default();
        let back = state.drain();
        state.sample = Check::None;
        state.spec = (state.spec + 1) % found.specs.len();
        if let Some(office) = self.office_mut(at) {
            for (item, n) in back {
                add(&mut office.owed, &item, n);
            }
        }
        true
    }

    /// 这个分项先送样：每样留一件上检测台，通过后整批免检。
    pub fn sample(&mut self, book: &Book, at: Pos, lot: &str) -> bool {
        let Some((id, p)) = self.signed(at) else {
            return false;
        };
        let known = Self::lot_of(book, &id, p.phase, lot).is_some();
        if !known || p.stage != Stage::Gathering || p.is_swapped(lot) {
            return false;
        }
        let state = p.lots.entry(lot.to_owned()).or_default();
        if state.sample != Check::None || state.sampling.is_some() {
            return false;
        }
        state.sampling = Some(Default::default());
        true
    }

    /// 缺的这一项向别的区域换购：改交换购单上的货。一张合同只能换一个分项。
    pub fn swap(&mut self, book: &Book, at: Pos, lot: &str) -> bool {
        let Some((id, p)) = self.signed(at) else {
            return false;
        };
        let found = Self::lot_of(book, &id, p.phase, lot);
        if found.is_none_or(|l| l.swap.is_empty()) || p.stage != Stage::Gathering {
            return false;
        }
        if p.swapped.is_some() {
            return false;
        }
        let state = p.lots.entry(lot.to_owned()).or_default();
        let back = state.drain();
        state.sample = Check::None;
        p.swapped = Some((p.phase, lot.to_owned()));
        if let Some(office) = self.office_mut(at) {
            for (item, n) in back {
                add(&mut office.owed, &item, n);
            }
        }
        self.milestones.push("swap".to_owned());
        true
    }

    /// 办事处当前合同这一期还要收哪些物品键。
    pub fn needs(&self, book: &Book, at: Pos) -> Vec<String> {
        let id = self.office(at).and_then(|o| o.contract.as_ref());
        let found = id.and_then(|id| Some((book.get(id)?, self.active.get(id)?)));
        let lots = found.map_or_else(Vec::new, |(c, p)| wanted(c, p));
        lots.into_iter().flat_map(|l| l.1.keys().cloned()).collect()
    }
}
