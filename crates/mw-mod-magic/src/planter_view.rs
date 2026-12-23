//! 区域种植装置的只读视图，以及它对宿主各接口的回答。

use crate::planter::{CAP, PLANTER_SEEDS};
use mw_runtime::sites::craft_link::FedByChest;
use mw_runtime::sites::power_link::Powered;
use mw_runtime::sites::world_link::{Stocked, WorldRequest, WorldRequests};

/// 装着种子时的耗能（单位/秒），暂定。
const DEMAND: u64 = 4;

/// 区域种植装置的只读视图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanterView {
    /// 装着的种子与件数。
    pub seeds: Option<(&'static str, u32)>,
    pub(crate) powered: bool,
    /// 本装置种下、仍在地里的格子：相对偏移与种子名。
    pub sown: Vec<([i32; 3], &'static str)>,
    pub(crate) requests: Vec<WorldRequest>,
}

impl Powered for PlanterView {
    fn demand_per_s(&self) -> u64 {
        if self.seeds.is_some() {
            DEMAND
        } else {
            0
        }
    }

    fn powered(&self) -> bool {
        self.powered
    }
}

impl Stocked for PlanterView {
    fn stock(&self) -> Vec<(String, u64)> {
        Vec::new()
    }

    fn accepts(&self, item: &str) -> u64 {
        match self.seeds {
            Some((held, n)) if held == item => u64::from(CAP.saturating_sub(n)),
            Some(_) => 0,
            None if PLANTER_SEEDS.contains(&item) => u64::from(CAP),
            None => 0,
        }
    }

    fn held(&self) -> Vec<(String, u64)> {
        self.seeds
            .map(|(s, n)| (s.to_owned(), u64::from(n)))
            .into_iter()
            .collect()
    }
}

impl FedByChest for PlanterView {
    fn wanted(&self) -> Vec<(&'static str, u32)> {
        match self.seeds {
            // 快用完才补，免得把箱子一下搬空。
            Some((_, n)) if n >= 8 => Vec::new(),
            Some((s, n)) => vec![(s, 16 - n)],
            None => PLANTER_SEEDS.iter().map(|&s| (s, 16)).collect(),
        }
    }
}

impl WorldRequests for PlanterView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}
