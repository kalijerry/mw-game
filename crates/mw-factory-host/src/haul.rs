//! 大件运输在工厂运行态里的接线：事件、发运场和就位座的货格、存档与只读查询。
//!
//! 发运场和就位座是没有配方的普通机器，料和车经管道、传送带进发运场的进货格，
//! 到货从就位座的出货格取走。

use mw_items::ItemRegistry;
use mw_machine::Dropped;
use mw_mod_haul::{HaulSite, YardIo, YardView, JOBS};
use mw_world::{BlockPos, BlockRegistry, Coord, World, WorldEvent};

use crate::{FactoryState, Industry};

/// 货口。
struct Slots<'a>(&'a mut Industry);

fn at(p: [Coord; 3]) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl YardIo for Slots<'_> {
    fn stock(&mut self, yard: [Coord; 3], key: &str) -> u32 {
        let Some(item) = self.0.items().id(key) else {
            return 0;
        };
        let held = self.0.with_machine(at(yard), |m| {
            let items = m.input.items().into_iter();
            items
                .filter(|&(i, _)| i == item.0)
                .map(|(_, n)| n)
                .sum::<u32>()
        });
        held.unwrap_or(0)
    }

    fn take(&mut self, yard: [Coord; 3], key: &str, n: u32) {
        if let Some(item) = self.0.items().id(key).map(|i| i.0) {
            self.0.with_machine(at(yard), |m| m.input.extract(item, n));
        }
    }

    fn deliver(&mut self, pad: [Coord; 3], items: &[(&str, u32)]) -> bool {
        let ids: Option<Vec<(u32, u32)>> = items
            .iter()
            .map(|&(k, n)| Some((self.0.items().id(k)?.0, n)))
            .collect();
        let Some(ids) = ids else {
            return false;
        };
        let done = self.0.with_machine(at(pad), |m| {
            let mut put = Vec::new();
            for &(item, n) in &ids {
                let got = m.output.insert(item, n);
                put.push((item, got));
                if got < n {
                    // 放不全就整批收回，件还停在就位座外面。
                    for &(item, got) in &put {
                        m.output.extract(item, got);
                    }
                    return false;
                }
            }
            true
        });
        done.unwrap_or(false)
    }
}

/// 一个世界里的大件运输。
pub(crate) struct Haul(HaulSite);

impl Haul {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self(HaulSite::new(blocks))
    }

    /// 喂世界事件，返回拆掉的发运场名下在途的料。
    pub(crate) fn apply(
        &mut self,
        items: &ItemRegistry,
        world: &World,
        events: &[WorldEvent],
    ) -> Vec<Dropped> {
        let gone = self.0.apply(world, events).into_iter();
        gone.map(|(pos, stock)| Dropped {
            pos,
            items: stock
                .into_iter()
                .filter_map(|(k, n)| Some((items.id(k)?.0, n)))
                .collect(),
            fluids: Vec::new(),
        })
        .collect()
    }

    pub(crate) fn advance(&mut self, industry: &mut Industry, ms: u64) {
        self.0.advance(ms, &mut Slots(industry));
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        self.0.save()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.0.load(bytes)
    }
}

impl FactoryState {
    /// `pos` 处发运场的状态；不是发运场为 `None`。
    pub fn haul_view(&self, pos: BlockPos) -> Option<YardView> {
        self.haul.0.view(pos)
    }

    /// 换要发的件；在途时不能换。
    pub fn set_haul_job(&mut self, pos: BlockPos, job: u8) -> bool {
        self.haul.0.set_job(pos, job)
    }

    /// 换拆成几段；在途时不能换。
    pub fn set_haul_parts(&mut self, pos: BlockPos, parts: u8) -> bool {
        self.haul.0.set_parts(pos, parts)
    }

    /// 取走上次以来的到货，换成任务计数：`haul:delivered` 和 `haul:delivered/<件>`，
    /// 以及这批的走法 `haul:whole`、`haul:split`、`haul:road`、`haul:water`、`haul:tandem`。
    pub fn take_haul_signals(&mut self) -> Vec<(String, u32)> {
        let mut out = Vec::new();
        for done in self.haul.0.take_done() {
            let job = JOBS[usize::from(done.job)].key;
            out.push(("haul:delivered".to_owned(), 1));
            out.push((format!("haul:delivered/{job}"), 1));
            let shape = if done.split { "split" } else { "whole" };
            out.push((format!("haul:{shape}"), 1));
            let way = if done.water { "water" } else { "road" };
            out.push((format!("haul:{way}"), 1));
            if done.tandem {
                out.push(("haul:tandem".to_owned(), 1));
            }
        }
        out
    }
}

impl FactoryState {
    /// 按设置文本改发运场。
    pub(crate) fn set_haul(&mut self, pos: BlockPos, setting: crate::HaulSetting) -> bool {
        match setting {
            crate::HaulSetting::Job(n) => self.set_haul_job(pos, n),
            crate::HaulSetting::Parts(n) => self.set_haul_parts(pos, n),
        }
    }
}
