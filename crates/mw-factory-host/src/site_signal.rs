//! 站点与信号电路来往：送信号的站点登记成只出的端口，听信号的登记成只进的端口。
//!
//! 只把变化搭进 [`crate::circuit_link`] 已有的那条消息，电路两个宿主不用改；电路给的读数
//! 随开关件读数一起记日志，重放时同样交回站点。

use crate::{FactoryState, SiteHost};
use mw_runtime::sites::power_link::Signals;
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;
use std::collections::BTreeMap;

/// 六面全开。
const ALL: u8 = 0x3f;

/// 一个端口：出面、进面、送出的强度。
pub(crate) type Port = (u8, u8, u8);
/// 全部站点端口。
pub(crate) type Ports = BTreeMap<BlockPos, Port>;

/// 一个登记了信号来往的站点模块。
#[derive(Clone, Copy)]
pub(crate) struct SignalWatch {
    ports: fn(&SiteHost, &mut Ports),
    target: &'static str,
}

fn ports<V: Signals + Send + Sync + 'static>(host: &SiteHost, out: &mut Ports) {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return;
    };
    for (p, v) in views.iter() {
        let (outs, level) = v.emits().map_or((0, 0), |l| (ALL, l));
        let ins = if v.listens() { ALL } else { 0 };
        if outs | ins != 0 {
            out.insert(BlockPos::new(p.x, p.y, p.z), (outs, ins, level));
        }
    }
}

impl SiteHost {
    /// 登记 `target` 站点（视图类型 `V`）与信号电路来往。
    pub fn watch_signals<V: Signals + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.signals.push(SignalWatch {
            ports: ports::<V>,
            target,
        });
    }

    fn signal_ports(&self) -> Ports {
        let mut out = Ports::new();
        for w in &self.signals {
            (w.ports)(self, &mut out);
        }
        out
    }

    /// `pos` 处听信号的站点模块。
    fn listener(&self, pos: BlockPos) -> Option<&'static str> {
        self.signals.iter().find_map(|w| {
            let mut own = Ports::new();
            (w.ports)(self, &mut own);
            own.get(&pos).filter(|p| p.1 != 0).map(|_| w.target)
        })
    }
}

impl FactoryState {
    pub(crate) fn site_ports(&self) -> Ports {
        let mut ports = self
            .sites
            .as_ref()
            .map_or_else(Ports::new, SiteHost::signal_ports);
        self.console_alarm.ports(&mut ports);
        for (pos, level) in self.industry.stock.levels() {
            ports.insert(pos, (ALL, 0, level));
        }
        let factory = &self.industry.shop.factory;
        for (pos, level) in self.vault_signals.levels(&self.vault_towers, factory) {
            ports.insert(pos, (ALL, 0, level));
        }
        ports
    }

    /// `pos` 处储能塔信号口送出的强度，没有信号口时是空。
    pub fn vault_signal_level(&self, pos: BlockPos) -> Option<u8> {
        let factory = &self.industry.shop.factory;
        let mut all = self.vault_signals.levels(&self.vault_towers, factory);
        all.find(|&(p, _)| p == pos).map(|(_, level)| level)
    }

    /// 电路给 `pos` 某面的读数如果归某个站点，交给它并返回真。
    pub(crate) fn site_heard(&mut self, pos: BlockPos, face: u8, level: u8) -> bool {
        let Some(sites) = &mut self.sites else {
            return false;
        };
        let Some(target) = sites.listener(pos) else {
            return false;
        };
        // 站点刚被拆掉时命令会失败，读数作废即可。
        let _ = sites.command(target, "signal", pos, &format!("{face} {level}"));
        true
    }
}
