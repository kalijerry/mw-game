//! 门和机器缓冲之间的搬运：收分段和燃料，发远航合同，退走样分段和远航回货。

use mw_endgame::warp_gate::voyage::contract;
use mw_endgame::warp_gate::{WarpGateState, WarpSegment};
use mw_machine::Machine;

/// 跃迁门用到的宿主物品编号。
#[derive(Clone, Debug, Default)]
pub struct WarpGateIds {
    /// 与 [`WarpSegment::ALL`] 同序的 4 个分段物品编号。
    pub segments: [Option<u32>; 4],
    /// 走样退回的分段，顺序同上。
    pub rework: [Option<u32>; 4],
    /// 复合陶瓷轻结构段。
    pub light: Option<u32>,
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
            segments: WarpSegment::ALL.map(|s| item(s.item_key())),
            rework: WarpSegment::ALL.map(|s| item(&format!("{}_rework", s.item_key()))),
            light: item("warp_seg_structure_light"),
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
    pub(crate) fn exchange(&self, state: &mut WarpGateState, m: &mut Machine) {
        for (idx, seg) in WarpSegment::ALL.into_iter().enumerate() {
            if state.rework().contains(&seg) {
                if let Some(id) = self.rework[idx] {
                    if m.output.insert(id, 1) == 1 {
                        state.take_rework(seg);
                    }
                }
            }
            if state.is_activated() || state.has_segment(seg) {
                continue;
            }
            if self.segments[idx].is_some_and(|id| m.input.extract(id, 1) == 1) {
                state.install_segment(seg);
            } else if seg == WarpSegment::Structure
                && self.light.is_some_and(|id| m.input.extract(id, 1) == 1)
            {
                state.install_light_structure();
            }
        }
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
