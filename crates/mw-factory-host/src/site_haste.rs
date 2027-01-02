//! 站点划出的加速区域交给工场。区域结束处把一步切成两段，结果与推进步长无关。

use crate::site_host::SiteHost;
use crate::state::FactoryState;
use mw_mod_machine::HasteZone;
use mw_runtime::sites::supply_link::Hastes;
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;

/// 一类会加速周围设备的站点。
pub(crate) type HasteWatch = fn(&SiteHost) -> Vec<(HasteZone, u64)>;

fn zones<V: Hastes + Send + Sync + 'static>(host: &SiteHost) -> Vec<(HasteZone, u64)> {
    let Some(views) = host.snapshot::<SiteViews<V>>() else {
        return Vec::new();
    };
    views
        .iter()
        .filter_map(|(p, v)| {
            let h = v.haste().filter(|h| h.left_ms > 0)?;
            let center = BlockPos::new(p.x, p.y, p.z);
            let zone = HasteZone {
                center,
                radius: h.radius,
                pct: h.pct,
            };
            Some((zone, h.left_ms))
        })
        .collect()
}

impl SiteHost {
    /// 登记视图类型 `V` 的站点会加速周围加工设备。
    pub fn watch_haste<V: Hastes + Send + Sync + 'static>(&mut self) {
        self.hastes.push(zones::<V>);
    }
}

impl FactoryState {
    /// 把当前的加速区域交给工场，返回这一步最多能走多久而区域不变。
    pub(crate) fn apply_haste(&mut self) -> u64 {
        let Some(sites) = self.sites.as_ref().filter(|s| !s.is_idle()) else {
            self.industry.shop.set_haste(&[]);
            return u64::MAX;
        };
        let found: Vec<_> = sites.hastes.iter().flat_map(|watch| watch(sites)).collect();
        let zones: Vec<_> = found.iter().map(|&(zone, _)| zone).collect();
        self.industry.shop.set_haste(&zones);
        found
            .iter()
            .map(|&(_, left)| left)
            .min()
            .unwrap_or(u64::MAX)
    }
}
