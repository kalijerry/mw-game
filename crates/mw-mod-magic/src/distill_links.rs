//! 蒸馏器视图接到宿主的几个接口：出货、取电、从管路取水。

use crate::distill::{DistillView, BUCKET_ML, EMPTY_BUCKET, EXTRACT, FULL_BUCKET, HERB};
use crate::tuning::{DISTILL_HERB_CAP, DISTILL_WATER_CAP_ML};
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::supply_link::Piped;
use mw_runtime::sites::world_link::Stocked;

impl Stocked for DistillView {
    fn stock(&self) -> Vec<(String, u64)> {
        vec![
            (EXTRACT.to_owned(), u64::from(self.extract)),
            (EMPTY_BUCKET.to_owned(), u64::from(self.buckets)),
        ]
    }

    fn accepts(&self, item: &str) -> u64 {
        match item {
            HERB => u64::from(DISTILL_HERB_CAP - self.herbs),
            // 水箱装得下整桶才收，免得倒掉半桶。
            FULL_BUCKET => u64::from(self.water_ml + BUCKET_ML <= DISTILL_WATER_CAP_ML),
            _ => 0,
        }
    }
}

impl Powered for DistillView {
    fn demand_per_s(&self) -> u64 {
        self.demand_per_s
    }

    fn powered(&self) -> bool {
        self.powered
    }
}

impl Piped for DistillView {
    fn thirst(&self) -> Option<(&'static str, u32)> {
        // 管路只补到一桶的量，手倒的水桶仍装得下。
        let room = BUCKET_ML.saturating_sub(self.water_ml);
        (room > 0).then_some(("water", room))
    }
}
