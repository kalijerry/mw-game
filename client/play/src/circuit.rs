//! 信号电路的停放维度推进：离开的维度只运算，不写回外观。规则在 `mw-circuit`。
//!
//! 贴在机器、箱子上的信号件与开关件由工厂线推进，两边在每次推进时交换一次。
//! 联机时整套电路在服务端运行，本端不再推进活动维度。停放的维度照常运算，见 `dimension_clock`。

use crate::host::Host;
#[cfg(feature = "vault")]
use mw_circuit::Cell;
use mw_circuit::{Output, Senses, Site};
use mw_mod_containers::hopper::HOPPER_PERIOD_MS;
#[cfg(feature = "vault")]
use mw_world::BlockPos;

/// 一个维度的信号电路。
#[derive(Default)]
pub(crate) struct Circuits {
    site: Site,
    /// 已经和工厂线对上现状。
    #[cfg(feature = "factory")]
    joined: bool,
}

#[cfg(feature = "vault")]
fn cell(p: BlockPos) -> Cell {
    [p.x, p.y, p.z]
}

impl Circuits {
    pub(crate) fn site_mut(&mut self) -> &mut Site {
        &mut self.site
    }

    /// 停放的维度：只运算，外观等玩家回来再换，免得攒下没人处理的世界事件。
    pub(crate) fn advance_parked(&mut self, simulation: &mut Host, now_ms: u64, sky: Senses) {
        self.site.sense(sky);
        self.hear_factory(simulation);
        self.hear_vault(simulation, now_ms);
        let out = self.site.advance_unseen(now_ms);
        self.tell_factory(simulation, &out);
        self.tell_hoppers(simulation);
    }

    /// 停放的维度一次最多推进多久。接了机器时两边每一拍都要交换。
    pub(crate) fn parked_slice_ms(&self, longest: u64) -> u64 {
        if self.site.has_ports() {
            longest.min(mw_circuit::LINK_MS)
        } else if self.site.has_receivers() {
            // 漏斗的停机记录随一次推进的时长增长，分短些省内存。
            longest.min(5 * HOPPER_PERIOD_MS)
        } else {
            longest
        }
    }

    /// 告诉漏斗在这次推进越过的各个搬运时刻有没有被停住，告诉合成器何时刚收到信号。
    fn tell_hoppers(&self, simulation: &mut Host) {
        let mut held = self.site.held_every(HOPPER_PERIOD_MS);
        held.retain(|(_, cells)| !cells.is_empty());
        let rises = self.site.rises();
        if held.is_empty() && rises.is_empty() && simulation.state().base.hopper_stops.is_empty() {
            return;
        }
        if let Some(state) = simulation.edit(crate::base_state::FURNACES_ID) {
            state.base.hopper_stops = held.into_iter().collect();
            state.base.crafter_pulses.extend(rises);
        }
    }

    /// 收下工厂那边的变化。要在推进电路之前调用。
    #[cfg(feature = "factory")]
    fn hear_factory(&mut self, simulation: &mut Host) {
        // 工厂按拍推进，可能落后世界不到一拍，对时要用它自己停在的时刻。
        let now = simulation.now_ms() - simulation.state().beat.owed_ms();
        let factory = simulation.state().factory.as_ref();
        if !factory.is_some_and(|f| !self.joined || f.has_circuit_links()) {
            return;
        }
        let state = simulation.edit(mw_mod_machine::MACHINE_ID);
        let Some(factory) = state.and_then(|s| s.factory.as_mut()) else {
            return;
        };
        if self.joined {
            factory.take_circuit_links().apply(&mut self.site);
        } else {
            factory.join_circuit(&mut self.site, now);
            self.joined = true;
        }
    }

    /// 库存信号口往外送的强度。要在工厂对接之后：对接会撤掉不认识的端口。
    #[cfg(feature = "vault")]
    fn hear_vault(&mut self, simulation: &Host, now_ms: u64) {
        if let Some(vault) = simulation.state().vault.as_ref() {
            for (p, level) in vault.signal_outputs() {
                self.site.emit(cell(p), level, now_ms);
            }
        }
    }

    #[cfg(not(feature = "vault"))]
    fn hear_vault(&mut self, _: &Host, _: u64) {}

    /// 把电路在开关件那几面的读数交给工厂。
    #[cfg(feature = "factory")]
    fn tell_factory(&self, simulation: &mut Host, out: &Output) {
        if out.ports.is_empty() {
            return;
        }
        let state = simulation.edit(mw_mod_machine::MACHINE_ID);
        if let Some(factory) = state.and_then(|s| s.factory.as_mut()) {
            factory.feed_circuit(&out.ports);
        }
    }

    #[cfg(not(feature = "factory"))]
    fn hear_factory(&mut self, _: &mut Host) {}

    #[cfg(not(feature = "factory"))]
    fn tell_factory(&self, _: &mut Host, _: &Output) {}
}
