//! 区域吸附装置借用权威吸取流程。普通箱内放样品，每次核心扫描最多付费一次。
use crate::authority::state::AuthorityState;
use mw_packs::{CoreView, CORE_ID};
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;

impl AuthorityState {
    pub(super) fn gather_life_drops(&mut self) {
        let Some(host) = self.dim.factory.as_ref() else {
            return;
        };
        let Some(cores) = host
            .state
            .sites
            .as_ref()
            .and_then(|s| s.snapshot::<SiteViews<CoreView>>())
        else {
            return;
        };
        let pending: Vec<_> = cores
            .iter()
            .filter_map(|(p, v)| {
                let [x, y, z] = v.collector?;
                let chest = [
                    p.x.checked_add(x)?,
                    p.y.checked_add(y)?,
                    p.z.checked_add(z)?,
                ];
                let names: Vec<_> = self
                    .chests
                    .lookup(chest)
                    .0?
                    .keyed()
                    .into_iter()
                    .flatten()
                    .map(|(key, _)| key.item)
                    .collect();
                (!names.is_empty()).then_some((BlockPos::new(p.x, p.y, p.z), chest, names))
            })
            .collect();
        let Some(host) = self.dim.factory.as_mut() else {
            return;
        };
        let Some(sites) = host.state.sites.as_mut() else {
            return;
        };
        for (core, chest, names) in pending {
            if sites.command(CORE_ID, "gather", core, "").is_ok() {
                host.state.vacuum.burst(chest, 3, names);
            }
        }
    }
}
