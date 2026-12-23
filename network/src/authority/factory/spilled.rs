//! 拆掉有液体的储罐或断掉流体管时，服务端记下退不回去的洒出液体，供宿主取走。
//!
//! 队列设上限，防止从不取走的独立服务端持续堆积内存。

use super::FactoryHost;
use crate::authority::state::AuthorityState;
use mw_coord::Coord;
use mw_world::BlockPos;

/// 洒出液体队列上限；超出时丢弃最早的一条，诊断计数 [`FactoryHost::lost_fluids`] 仍累加。
const MAX_SPILLED_FLUIDS: usize = 256;

/// 拆掉储罐或流体管时没处装、退不回去的一条液体记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpilledFluid {
    /// 洒出位置的方块坐标。
    pub pos: [Coord; 3],
    /// 液体编号（与 `mw_factory_host` 一致）。
    pub fluid: u32,
    /// 液体键名（例如 `"water"`）；液体表查不到时为 `None`。
    pub key: Option<String>,
    /// 洒掉的毫升数。
    pub ml: u32,
}

impl FactoryHost {
    /// 记录一次事件里所有洒出液体（保留位置、种类与毫升数，空量跳过）。
    pub(super) fn record_spilled_fluids(&mut self, pos: BlockPos, fluids: &[(u32, u32)]) {
        self.lost_fluids += fluids.len() as u64;
        for &(fluid, ml) in fluids {
            if ml == 0 {
                continue;
            }
            if self.spilled_fluids.len() >= MAX_SPILLED_FLUIDS {
                self.spilled_fluids.pop_front();
            }
            let key = self.state.industry.fluid_key(fluid).map(str::to_owned);
            self.spilled_fluids.push_back(SpilledFluid {
                pos: [pos.x, pos.y, pos.z],
                fluid,
                key,
                ml,
            });
        }
    }

    /// 取走本维度已记下的洒出液体。
    pub(super) fn take_spilled_fluids(&mut self) -> Vec<SpilledFluid> {
        self.spilled_fluids.drain(..).collect()
    }
}

/// 取走主维度及所有已挂载额外维度上记下的洒出液体。
pub(in crate::authority) fn take_all_spilled_fluids(st: &mut AuthorityState) -> Vec<SpilledFluid> {
    let mut out = st
        .factory
        .as_mut()
        .map_or_else(Vec::new, FactoryHost::take_spilled_fluids);
    for dim in st.extra_dims() {
        if let Ok(more) = st.in_dim(&dim, |st| {
            st.factory
                .as_mut()
                .map_or_else(Vec::new, FactoryHost::take_spilled_fluids)
        }) {
            out.extend(more);
        }
    }
    out
}
