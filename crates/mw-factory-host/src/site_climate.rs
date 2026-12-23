//! 站点所在地的气候：宿主给出按位置查气候的函数，喂世界事件时告诉关心气候的站点。

use crate::{FactoryState, SiteHost};
use mw_runtime::sites::world_link::ClimateAware;
use mw_runtime::sites::SiteViews;
use mw_world::BlockPos;
use std::sync::Arc;

/// 按位置查气候带：（温度档，湿度档）。
pub type ClimateAt = Arc<dyn Fn(BlockPos) -> (u8, u8) + Send + Sync>;

/// 一个关心气候的站点模块。
pub(crate) type ClimateWatch = (fn(&mut SiteHost, &str), &'static str);

fn tell<V: ClimateAware + Send + Sync + 'static>(host: &mut SiteHost, target: &str) {
    let Some(at) = host.climate_at.clone() else {
        return;
    };
    let stale: Vec<(BlockPos, (u8, u8))> = match host.snapshot::<SiteViews<V>>() {
        Some(views) => views
            .iter()
            .map(|(p, v)| (BlockPos::new(p.x, p.y, p.z), v.climate_seen()))
            .filter_map(|(p, seen)| Some((p, at(p))).filter(|&(_, now)| now != seen))
            .collect(),
        None => return,
    };
    for (pos, (temp, humid)) in stale {
        if let Err(e) = host.command(target, "climate", pos, &format!("{temp} {humid}")) {
            eprintln!("气候通知失败：{e}");
        }
    }
}

impl SiteHost {
    /// 登记关心气候的站点模块。
    pub fn watch_climate<V: ClimateAware + Send + Sync + 'static>(&mut self, target: &'static str) {
        self.climate_watches.push((tell::<V>, target));
    }

    pub(crate) fn pump_climate(&mut self) {
        for i in 0..self.climate_watches.len() {
            let (tell, target) = self.climate_watches[i];
            tell(self, target);
        }
    }
}

impl FactoryState {
    /// 宿主给出各地的气候（随维度可换）。
    pub fn report_climate(&mut self, at: ClimateAt) {
        if let Some(sites) = &mut self.sites {
            sites.climate_at = Some(at);
        }
    }
}
