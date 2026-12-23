//! 蜂箱站点与世界相接的几处：周围方块的答复、管路来的乙醇，和宿主读取的几个视图接口。
use crate::{ApiarySite, HusbandrySnapshot};
use mw_runtime::sites::supply_link::Piped;
use mw_runtime::sites::world_link::{ClimateAware, WorldRequest, WorldRequests};

impl ApiarySite {
    /// 认领一批周围方块；整轮看完才换掉场地里的记录。
    pub(crate) fn saw(&mut self, args: &[&str]) -> Result<Vec<u8>, String> {
        if let Some(found) = self.around.answer(self.at, args)? {
            self.sys.site.near = found;
            self.sys.settle_to(self.at);
        }
        Ok(Vec::new())
    }
    /// 管路来的乙醇存进场地储罐，1 毫升记 1000 微份。
    pub(crate) fn pour(&mut self, fluid: &str, ml: &str) -> Result<Vec<u8>, String> {
        let ml: u32 = ml.parse().map_err(|_| "无效毫升数")?;
        if fluid != ETHANOL {
            return Err("这种流体用不上".into());
        }
        let have = self.sys.site.tank.entry(FLUID_ETHANOL.into()).or_default();
        *have = have.saturating_add(ml.saturating_mul(1000));
        self.sys.settle_to(self.at);
        Ok(Vec::new())
    }
}

/// 管路里的乙醇键。
const ETHANOL: &str = "ethanol";
/// 突变条件里写的乙醇标识。
const FLUID_ETHANOL: &str = "base:fluid_ethanol";
/// 储罐上限：够三次突变。
const TANK_ML: u32 = 3_000;

impl Piped for HusbandrySnapshot {
    fn thirst(&self) -> Option<(&'static str, u32)> {
        let have = self.tank_ethanol_micro / 1000;
        let room = TANK_ML.saturating_sub(have);
        (self.life_any() && room >= 1000).then_some((ETHANOL, room))
    }
}

impl WorldRequests for HusbandrySnapshot {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl ClimateAware for HusbandrySnapshot {
    fn climate_seen(&self) -> (u8, u8) {
        self.climate
    }
}
