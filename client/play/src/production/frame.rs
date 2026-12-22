//! 一步推进里各钩子共用的现场：世界、玩家、背包和本步的请求与结果。

use crate::dropped::Dropped;
use crate::survival::{Bindings, Survival};
use mw_player::{Hit, Player, UseAction};
use mw_stream::ChunkStreamer;
use mw_world::{Registry, WorldEvent};

pub(crate) struct Frame<'a> {
    pub streamer: &'a mut ChunkStreamer,
    pub registry: &'a Registry,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub player: &'a Player,
    pub bindings: &'a Bindings,
    pub physics: &'a mut crate::physics_host::Physics,
    pub survival: Option<Survival<'a>>,
    pub events: &'a [WorldEvent],
    pub terrain_events: &'a [WorldEvent],
    pub dt: f32,
    pub eye: glam::Vec3,
    /// 玩家在每个够得着的附着空间里的位置。
    pub decks: Vec<crate::spaces::DeckFeet>,
    /// 掉落物能待的大环，按本步的姿态。
    pub rings: Vec<mw_space_drops::Deck<'a>>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub action: Option<UseAction>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub target: Option<Hit>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub pressed: bool,
    pub drops: Vec<Dropped>,
    #[cfg(feature = "factory")]
    pub vacuum_enabled: bool,
    #[cfg(feature = "factory")]
    pub vacuum_changed: bool,
    #[cfg(feature = "factory")]
    pub industry_pool: Option<&'a mw_runtime::SimPool>,
    pub times: &'a mut crate::step_times::StepTimes,
    /// 本步要执行的动作请求，到达序即队列序，由 `base:actions` 钩子消费。
    pub requests: Vec<crate::actions::Req>,
    /// 动作钩子的结果，与请求同序。
    pub results: Vec<crate::actions::ActionResult>,
    #[cfg_attr(not(feature = "vault"), allow(dead_code))]
    pub notices: &'a mut Vec<String>,
}

impl Frame<'_> {
    /// 掉落物脚下的地。
    pub fn ground(&self) -> mw_space_drops::Ground<'_> {
        mw_space_drops::Ground {
            world: self.streamer.world(),
            registry: self.registry,
            decks: &self.rings,
        }
    }

    /// 推进一次地上的掉落物。
    pub fn step_loose(&mut self, loose: &mut crate::loose::Loose, dt: f32) {
        let reach = crate::actions::Reach::of(self);
        let mut survival = self.survival.take();
        loose.step(&self.ground(), dt, &|d| reach.body(d), survival.as_mut());
        self.survival = survival;
    }
}
