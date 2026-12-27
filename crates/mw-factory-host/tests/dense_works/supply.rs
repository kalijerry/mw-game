//! 给测试厂房接电、接水。

use super::{Shop, FURNACE_AT, PRESS_AT, TOWER_AT};
use mw_content::chem_fluid_id;
use mw_machine::{SiteKind, SiteSpec};
use mw_power::SourceKind;
use mw_world::BlockPos;

impl Shop {
    /// 一台四档机器，下面垫着电缆和电源。
    pub(super) fn creative(&mut self, at: BlockPos, name: &str) {
        self.put(at.offset([0, -1, 0]), "cable_t4");
        self.put(at.offset([0, -1, -1]), "creative_source");
        self.put(at, name);
    }

    /// 别的档位的机器：脚下铺本档电缆，旁边登记一个同档的免费电源。
    pub(super) fn wired(&mut self, at: BlockPos, name: &str, tier: u8) {
        self.put(at.offset([0, -1, 0]), &format!("cable_t{tier}"));
        self.put(at, name);
        self.flush();
        self.source("test_machine", &[at.offset([0, -1, 1])], tier, 5_000);
    }

    pub(super) fn source(
        &mut self,
        owner: &'static str,
        feeds: &[BlockPos],
        tier: u8,
        output: u64,
    ) {
        let spec = SiteSpec {
            tier,
            width: 1,
            priority: 0,
            kind: SiteKind::Source {
                kind: SourceKind::Free,
                max_output: output,
            },
        };
        let want: Vec<_> = feeds.iter().map(|&p| (p, spec)).collect();
        let f = &mut self.state.industry.shop.factory;
        f.set_site_terminals_for(owner, &want);
        for &feed in feeds {
            let i = f.power.site_source(feed).expect("电源没接上");
            f.plant.grid_mut().set_free_output(i, output);
        }
    }

    /// 凉水塔的水会蒸发、废水会积满：补满一头，倒空另一头。
    pub(super) fn water(&mut self) {
        self.fill(TOWER_AT, "soft_water");
        self.with(TOWER_AT, |tray| {
            let mut waste = tray.tanks_out[0].write().unwrap();
            let all = waste.amount();
            waste.drain(all);
        });
    }

    pub(super) fn fill(&mut self, at: BlockPos, fluid: &str) {
        let fluid = chem_fluid_id(fluid).unwrap();
        self.with(at, |tray| {
            let mut tank = tray.tanks_in[0].write().unwrap();
            let short = 4_000 - tank.amount();
            if short > 0 {
                tank.fill(fluid, short).unwrap();
            }
        });
    }

    /// 压机和烧结炉用的电。
    pub(super) fn power(&mut self, tier: u8, output: u64) {
        let feeds = [PRESS_AT, FURNACE_AT].map(|p| p.offset([0, 2, 0]));
        self.source("test", &feeds, tier, output);
    }
}
