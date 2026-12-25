//! 实时服的底座生物与天气。仅模拟线程推进和存档，网络线程只递交授权请求。
mod admin;
mod adrift;
mod blast;
mod cadence;
#[cfg(test)]
pub(in crate::authority) use blast::fuses::pick_fuses;
mod client;
mod crew;
mod deaths;
mod domain;
mod down;
mod fall;
mod feet;
mod fetch;
mod ground;
mod hostile;
mod hurt;
mod kinds;
mod limits;
mod pack_view;
mod passengers;
pub use limits::WildlifeLimits;
mod pasture;
mod physics;
mod physics_drops;
mod physics_view;
pub(super) use physics_view::PhysicsBlocks;
mod residency;
mod service;
mod streams;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_blast;
#[cfg(test)]
mod tests_cadence;
#[cfg(test)]
mod tests_crew;
#[cfg(test)]
mod tests_domain;
#[cfg(test)]
mod tests_physics;
#[cfg(test)]
mod tests_sim;
mod tick;
mod vehicles;
pub(in crate::authority) use vehicles::{Footing, LATE};
pub(super) mod village;
mod wire;

use super::AuthorityGrants;
use anyhow::{anyhow, ensure, Result};
use domain::{deltas, read_actor_group, run_actors};
use mw_mod_actors::{decode_group, encode_group, ActorsRead, ActorsState, Op as ActorOp};
use mw_mod_environment::EnvironmentState;
use mw_runtime::{ActorDelta, ActorSpec, Residency, StateStore};
use mw_save::ENVIRONMENT_DOMAIN;
use mw_wire::EnvironmentSync;
use mw_world::{
    environment::{Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS},
    ChunkPos,
};
use std::collections::BTreeSet;
use streams::{runtime_chunk, Streams};

pub use client::{WildActor, WildlifeClient, WildlifeView};
pub(super) use wire::Query;
pub(crate) const REQUEST: &[u8; 4] = b"MWE1";

/// 底座内置的最简被动游走生物种类名称。
const WANDERER: &str = "base:wanderer";
const WANDERER_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 350,
    height_mm: 1200,
    speed_mm_s: 1400,
    residency: Residency::Persistent,
};

/// 环境、被动生物与物理的服务端宿主。三者的状态分别由各自的域包独占，
/// 这里只做接线：环境域经 `check`、`apply`、`commit`，生物域经 `execute` 原地执行。
pub(super) struct Wildlife {
    actors: ActorsState,
    env: EnvironmentState,
    /// 环境同步帧的镜像，修订恒为域修订加一（与旧实现从 1 起步一致），每次提交后经
    /// [`Self::refresh_environment`] 刷新。
    sync: EnvironmentSync,
    streams: Streams,
    loaded: BTreeSet<ChunkPos>,
    loaded_rev: u64,
    sim_cache: Option<(
        mw_world::sim_range::SimRange,
        u64,
        Vec<mw_runtime::ChunkPos>,
    )>,
    physics: physics::PhysicsHost,
    blast: blast::BlastHost,
    crews: crew::CrewHost,
    /// 正在乘载具的玩家与载具编号；只在内存里，重启后都算下了船。
    riders: std::collections::BTreeMap<u64, vehicles::Ride>,
    /// 各活跃生物的受伤序号，任何伤害源均递增，销毁时清理。
    hurt_seqs: std::collections::BTreeMap<u64, u16>,
    /// 当前处于倒地状态的生物编号（例如被打倒下的工作犬），销毁时清理。
    down_actors: BTreeSet<u64>,
    /// 近期击杀记录，经 `MWE1/D` 区分死亡与卸载。
    deaths: deaths::RecentDeaths,
    pub(super) village: village::Village,
    /// 踏上会动的空间的那些；不进存档，重开后按位置重新认。
    passengers: mw_passengers::Passengers,
    adrift: adrift::Adrift,
    cadence: cadence::Cadence,
}

impl Wildlife {
    /// 只带底座生物种类的开档。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn open(
        store: &mut dyn StateStore,
        seed: i64,
        now: u64,
        positions: &BTreeSet<ChunkPos>,
        limits: WildlifeLimits,
    ) -> Result<Self> {
        Self::open_with(store, seed, now, positions, limits, &[])
    }

    /// 开档，并在底座游走者之后登记选装玩法包的生物种类。
    pub(super) fn open_with(
        store: &mut dyn StateStore,
        seed: i64,
        now: u64,
        positions: &BTreeSet<ChunkPos>,
        limits: WildlifeLimits,
        kinds: &[(&str, ActorSpec)],
    ) -> Result<Self> {
        let all = kinds::with_base(kinds);
        let template = ActorsState::new(seed as u64, &all).map_err(anyhow::Error::msg)?;
        let raw = read_actor_group(store)?;
        let mut actors =
            decode_group(&template, |d| raw.get(d).cloned()).map_err(anyhow::Error::msg)?;
        // 旧档的时钟可能落在当前游戏时刻之前：跳过那段，不补走。
        run_actors(&mut actors, ActorOp::Resume { clock_ms: now })
            .map_err(|e| anyhow!("actor clock {e}"))?;
        let env = match store.read_state(ENVIRONMENT_DOMAIN)? {
            Some(bytes) => Environment::from_bytes(&bytes).map_err(anyhow::Error::msg)?,
            None => {
                let mut e = Environment::new(DEFAULT_DAY_MS).map_err(anyhow::Error::msg)?;
                e.set_time_of_day(TimeOfDay::Day.phase_ms(DEFAULT_DAY_MS));
                e
            }
        };
        let weather = WeatherRegistry::new();
        ensure!(
            weather.get(env.weather()).is_some(),
            "unknown saved weather"
        );
        let env = EnvironmentState::new(env, weather, seed as u64);
        let outside: BTreeSet<_> = actors
            .book()
            .active()
            .map(|a| wire::chunk(a.pose.pos_mm))
            .filter(|p| !positions.contains(p))
            .collect();
        for pos in outside {
            run_actors(
                &mut actors,
                ActorOp::Park {
                    region: runtime_chunk(pos),
                },
            )
            .map_err(|e| anyhow!("actor park {e}"))?;
        }
        let table = actors.names().names().to_vec();
        let mut streams = Streams::new(limits, table)?;
        let initial: Vec<_> = actors
            .book()
            .active()
            .copied()
            .map(ActorDelta::Spawned)
            .collect();
        streams.publish(actors.book(), &initial);
        let mut cadence = cadence::Cadence::default();
        for a in actors.book().active() {
            cadence.record(a.id, now);
        }
        let mut host = Self {
            actors,
            sync: EnvironmentSync {
                revision: env.rev() + 1,
                env: env.env().clone(),
                frozen: false,
            },
            env,
            streams,
            loaded: BTreeSet::new(),
            loaded_rev: 0,
            sim_cache: None,
            physics: physics::PhysicsHost::open(store, now)?,
            blast: blast::BlastHost::open(store, now)?,
            crews: crew::CrewHost::open(store)?,
            riders: Default::default(),
            hurt_seqs: Default::default(),
            down_actors: BTreeSet::new(),
            deaths: Default::default(),
            village: village::Village::open(store)?,
            passengers: mw_passengers::Passengers::new(seed as u64),
            adrift: adrift::Adrift::default(),
            cadence,
        };
        for &pos in positions {
            host.load(pos);
        }
        Ok(host)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        for (name, bytes) in encode_group(&self.actors_to_save()) {
            store.write_state(name, &bytes)?;
        }
        store.write_state(ENVIRONMENT_DOMAIN, &self.env.env().to_bytes())?;
        self.village.save(store)?;
        self.physics.save(store)?;
        self.blast.save(store)?;
        self.crews.save(store)
    }

    /// 环境域状态，供跨域编排（睡觉跳夜）直接核对与提交；改完须调 [`Self::refresh_environment`]。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn environment_state_mut(&mut self) -> &mut EnvironmentState {
        &mut self.env
    }

    /// 当前环境，供选装玩法包的宿主读取天气与时刻。
    #[cfg_attr(not(feature = "farm"), allow(dead_code))]
    pub(in crate::authority) fn environment(&self) -> &Environment {
        self.env.env()
    }

    /// 按当前天气表判断现在是否夜里。
    pub(in crate::authority) fn is_night(&self) -> bool {
        use mw_mod_environment::EnvironmentRead;
        self.env.env().view(self.env.weather()).is_night
    }

    /// 从环境域状态刷新同步帧镜像：修订取域修订加一。
    pub(super) fn refresh_environment(&mut self) {
        self.sync = EnvironmentSync {
            revision: self.env.rev() + 1,
            env: self.env.env().clone(),
            frozen: self.env.frozen(),
        };
    }

    /// 执行一个生物操作，把产生的增量发布给分区流并返回。
    fn run_actor_op(&mut self, op: ActorOp) -> Vec<ActorDelta> {
        let Ok(events) = run_actors(&mut self.actors, op) else {
            return Vec::new();
        };
        let changes = deltas(&self.actors, &events);
        self.streams.publish(self.actors.book(), &changes);
        changes
    }

    /// 顺序执行一批生物操作，合并全部增量后只发布一次分区流。
    fn run_actor_ops(&mut self, ops: impl IntoIterator<Item = ActorOp>) -> Vec<ActorDelta> {
        let mut events = Vec::new();
        for op in ops {
            if let Ok(mut part) = run_actors(&mut self.actors, op) {
                events.append(&mut part);
            }
        }
        if events.is_empty() {
            return Vec::new();
        }
        let changes = deltas(&self.actors, &events);
        self.streams.publish(self.actors.book(), &changes);
        changes
    }
}

/// 生物读取在模拟线程上再核对一次作用域：入队之后才发生的换维也使旧请求作废。
pub(super) fn reply_for(
    st: &mut crate::authority::state::AuthorityState,
    query: Query,
) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    if let Some(scope) = query.scope() {
        let (player, _) = st
            .grants
            .authorize_any(query.ticket())
            .context("invalid ticket")?;
        st.dims
            .admit(player, scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
    }
    // 生物、环境与物理按请求作用域的维度读，没有作用域的读主维度；环境请求按发起人所在维度。
    let dim = match query.scope() {
        Some(scope) => scope.dim.clone(),
        None => crate::authority::dim_route::issuer_dim(st, query.ticket()),
    };
    st.in_dim(&dim, |st| st.wildlife.reply(&st.grants, query))?
}
