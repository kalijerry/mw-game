//! 门和机器缓冲之间的搬运：收扇区件和燃料，发远航合同，退走样件和远航回货。

use mw_endgame::warp_gate::sector::{Sector, SectorKind};
use mw_endgame::warp_gate::voyage::contract;
use mw_endgame::warp_gate::{supply, WarpGateState};
use mw_machine::Machine;

/// 跃迁门用到的宿主物品编号。
#[derive(Clone, Debug, Default)]
pub struct WarpGateIds {
    /// 九种扇区件和它们的物品编号。
    pub sectors: Vec<(Sector, u32)>,
    /// 走样退回的件，与 [`SectorKind::ALL`] 同序。
    pub rework: [Option<u32>; 3],
    /// 星核燃料物品编号。
    pub fuel: Option<u32>,
    /// 回货里的星际微粒。
    pub particle: Option<u32>,
    /// 回货里的铂矿。
    pub ore: Option<u32>,
    /// 各级合同要的货。
    pub goods: Vec<(&'static str, u32)>,
}

impl WarpGateIds {
    /// 把稳定键名解析为宿主物品编号。
    pub fn resolve(item: impl Fn(&str) -> Option<u32>) -> Self {
        let levels = 0..mw_endgame::warp_gate::voyage::VOYAGE_LEVELS;
        let goods = levels.flat_map(contract);
        Self {
            sectors: Sector::all()
                .filter_map(|s| Some((s, item(s.item_key())?)))
                .collect(),
            rework: SectorKind::ALL.map(|k| item(k.rework_key())),
            fuel: item("star_core_fuel"),
            particle: item("stellar_particle"),
            ore: item("ore_platinum"),
            goods: goods
                .filter_map(|&(key, _)| Some((key, item(key)?)))
                .collect(),
        }
    }

    fn good(&self, key: &str) -> Option<u32> {
        self.goods.iter().find(|g| g.0 == key).map(|g| g.1)
    }

    /// 本级合同的货在输入缓冲里齐了就取走。
    fn load_contract(&self, m: &mut Machine, level: u8) -> bool {
        let list = contract(level);
        let ready = list
            .iter()
            .all(|&(key, n)| self.good(key).is_some_and(|id| m.input.count(id) >= n));
        if ready {
            for &(key, n) in list {
                if let Some(id) = self.good(key) {
                    m.input.extract(id, n);
                }
            }
        }
        ready
    }

    /// 搬一轮。
    /// 门口在等上环的件数，按段型。
    pub(crate) fn waiting(&self, m: &Machine) -> [u8; 3] {
        let mut n = [0u32; 3];
        for &(sector, id) in &self.sectors {
            n[sector.kind as usize] += m.input.count(id);
        }
        n.map(|n| n.min(u32::from(u8::MAX)) as u8)
    }

    /// 堆场只收环上还缺的件数：多出来的留在上游，不在门口越堆越多。
    fn fit_yard(&self, state: &WarpGateState, m: &mut Machine) {
        let waiting = self.waiting(m);
        for &(sector, id) in &self.sectors {
            let kind = sector.kind;
            let want = supply::lacking(state.ring(), kind);
            let room = u32::from(want.saturating_sub(waiting[kind as usize]));
            m.input.set_capacity(id, m.input.count(id) + room);
        }
    }

    pub(crate) fn exchange(&self, state: &mut WarpGateState, m: &mut Machine) {
        for (kind, id) in SectorKind::ALL.into_iter().zip(self.rework) {
            if let Some(id) = id {
                while state.rework(kind) > 0 && m.output.insert(id, 1) == 1 {
                    state.take_rework(kind);
                }
            }
        }
        // 上不了环的件留在输入缓冲里，等工位空出来或承力段试完。
        for &(sector, id) in &self.sectors {
            while !state.is_activated()
                && m.input.count(id) > 0
                && state.ring().target(sector, state.aids().cranes).is_ok()
                && m.input.extract(id, 1) == 1
            {
                let _ = state.place(sector);
            }
        }
        self.fit_yard(state, m);
        if let Some(fuel) = self.fuel {
            let have = m.input.count(fuel);
            if have > 0 && m.input.extract(fuel, have) == have {
                state.add_fuel(u64::from(have));
            }
        }
        if state.can_depart() && self.load_contract(m, state.voyage().level) {
            state.depart();
        }
        let back = *state.voyage();
        let mut put = |id: Option<u32>, n: u32| match id {
            Some(id) if n > 0 => m.output.insert(id, n),
            _ => 0,
        };
        let particles = put(self.particle, back.particles);
        let ore = put(self.ore, back.ore);
        state.take_returns(particles, ore);
    }
}
