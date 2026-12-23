//! 玩法包钩子派发辅助：把方块/生物交互、破坏、帧推进与准星查询转发给已挂载的包。

use crate::actor_host::ActorHost;
use crate::dropped::Dropped;
use crate::game::VoxelGame;
use crate::look_extra::LookLine;
use crate::pack::PACKS_ID;
use crate::pack_ctx::{InteractionOutcome, PackContext};
use crate::survival::{Mode, Survival};
use glam::{DVec3, IVec3};
use mw_runtime::local::Interval;
use mw_vitals::DamageSource;
use mw_world::environment::EnvironmentView;
use mw_world::{BlockId, BlockPos, WorldEvent};

pub(crate) const MELEE_COOLDOWN_MS: u64 = 400;

pub(crate) struct PackStepIO<'a, 'b> {
    pub survival: Option<&'a mut Survival<'b>>,
    pub drops: &'a mut Vec<Dropped>,
    pub notices: &'a mut Vec<String>,
    pub pending_damage: &'a mut Vec<(DamageSource, u32)>,
    pub env: &'a EnvironmentView,
    pub player_pos: DVec3,
    pub player_eye: DVec3,
    pub player_sprinting: bool,
    pub melee_bonus: u32,
}

impl VoxelGame {
    fn with_pack_ctx<R>(
        &mut self,
        io: &mut PackStepIO<'_, '_>,
        now_ms: u64,
        sim_range: Option<&mw_world::sim_range::SimRange>,
        mut f: impl FnMut(&mut dyn crate::pack::GameplayPack, &mut PackContext<'_>) -> R,
        mut stop: impl FnMut(&R) -> bool,
    ) -> Vec<R> {
        // 宿主在上一帧末尾攒下的通知，随这次派发广播。
        let mut outbox = std::mem::take(&mut self.dim.physics.blast.struck);
        outbox.append(&mut self.dim.circuit.heard);
        if std::mem::take(&mut self.life.revived) {
            outbox.push(crate::PackEvent::PlayerRevived);
        }
        let (quiet, wet, bounty) = self.rite_zones();
        let planted = self.planted();
        let Some(state) = self.dim.simulation.edit(PACKS_ID) else {
            return Vec::new();
        };
        if state.packs.is_empty() {
            return Vec::new();
        }
        let items = &state.base.items;
        let packs = &mut state.packs;
        let terrain = &mut state.actions.terrain;
        let world = self.dim.streamer.world_mut();
        let registry = &*self.registry;
        let bindings = &self.bindings;
        let mode = io.survival.as_deref().map_or(Mode::Creative, |s| s.mode);
        let mut results = Vec::with_capacity(packs.len());
        // 同一份上下文字段要建多次（正常派发与事件广播），用宏避免借用闭包。
        macro_rules! ctx {
            ($inv:expr, $events:expr) => {
                PackContext {
                    world: &mut *world,
                    registry,
                    bindings,
                    items,
                    inv: $inv,
                    mode,
                    actors: ActorHost::new(&mut self.dim.actors),
                    drops: &mut *io.drops,
                    notices: &mut *io.notices,
                    pending_damage: &mut *io.pending_damage,
                    env: io.env,
                    weather: &self.env.weather,
                    player_pos: io.player_pos,
                    player_eye: io.player_eye,
                    player_sprinting: io.player_sprinting,
                    melee_bonus: io.melee_bonus,
                    seed: self.admin.seed,
                    now_ms,
                    quiet: &quiet,
                    wet: &wet,
                    bounty: &bounty,
                    planted: &planted,
                    events: $events,
                    terrain: &mut *terrain,
                    sim_range,
                }
            };
        }
        for pack in packs.iter_mut() {
            let inv = io.survival.as_deref_mut().map(|s| &mut *s.inv);
            let mut ctx = ctx!(inv, &mut outbox);
            let res = f(pack.as_mut(), &mut ctx);
            let should_stop = stop(&res);
            results.push(res);
            if should_stop {
                break;
            }
        }
        // 把本次派发里各包发出的事件广播给全部包；广播中再发的事件丢弃，避免互相触发。
        for ev in std::mem::take(&mut outbox) {
            // 靶块中箭：电路不是玩法包，直接交给它，并报累计次数。
            if let crate::PackEvent::ArrowInBlock { pos } = ev {
                let site = self.dim.circuit.site_mut();
                if let Some(hits) = site.strike([pos.x, pos.y, pos.z]) {
                    let hits = hits.to_string();
                    let text = crate::i18n::tr_args("play.combat.target_hit", &[("n", &hits)]);
                    io.notices.push(text);
                }
                continue;
            }
            for pack in packs.iter_mut() {
                let inv = io.survival.as_deref_mut().map(|s| &mut *s.inv);
                let mut sink = Vec::new();
                pack.on_event(&ev, &mut ctx!(inv, &mut sink));
            }
        }
        results
    }

    pub(crate) fn dispatch_attack_actor(
        &mut self,
        actor_id: u64,
        io: &mut PackStepIO<'_, '_>,
    ) -> bool {
        let outcomes = self.with_pack_ctx(
            io,
            self.dim.simulation.now_ms(),
            None,
            |pack, ctx| pack.on_attack_actor(actor_id, ctx),
            |o| o.stops(),
        );
        outcomes.into_iter().any(InteractionOutcome::is_handled)
    }

    #[cfg(feature = "combat")]
    pub(crate) fn dispatch_shoot(
        &mut self,
        shot: &crate::bow::ShotRequest,
        io: &mut PackStepIO<'_, '_>,
    ) -> bool {
        let outcomes = self.with_pack_ctx(
            io,
            self.dim.simulation.now_ms(),
            None,
            |pack, ctx| pack.on_shoot(shot, ctx),
            |o| o.stops(),
        );
        outcomes.into_iter().any(InteractionOutcome::is_handled)
    }

    pub(crate) fn dispatch_use_actor(
        &mut self,
        actor_id: u64,
        io: &mut PackStepIO<'_, '_>,
    ) -> bool {
        let outcomes = self.with_pack_ctx(
            io,
            self.dim.simulation.now_ms(),
            None,
            |pack, ctx| pack.on_use_actor(actor_id, ctx),
            |o| o.stops(),
        );
        outcomes.into_iter().any(InteractionOutcome::is_handled)
    }

    pub(crate) fn dispatch_break_block(
        &mut self,
        pos: BlockPos,
        block: BlockId,
        io: &mut PackStepIO<'_, '_>,
    ) -> bool {
        let outcomes = self.with_pack_ctx(
            io,
            self.dim.simulation.now_ms(),
            None,
            |pack, ctx| pack.on_break_block(pos, block, ctx),
            |o| o.stops(),
        );
        outcomes.into_iter().any(InteractionOutcome::is_handled)
    }

    pub(crate) fn dispatch_use_block(
        &mut self,
        pos: BlockPos,
        normal: IVec3,
        io: &mut PackStepIO<'_, '_>,
    ) -> bool {
        let outcomes = self.with_pack_ctx(
            io,
            self.dim.simulation.now_ms(),
            None,
            |pack, ctx| pack.on_use_block(pos, normal, ctx),
            |o| o.stops(),
        );
        outcomes.into_iter().any(InteractionOutcome::is_handled)
    }

    pub(crate) fn dispatch_step_ctx(
        &mut self,
        events: &[WorldEvent],
        time: Interval,
        sim_range: Option<&mw_world::sim_range::SimRange>,
        io: &mut PackStepIO<'_, '_>,
    ) {
        let _ = self.with_pack_ctx(
            io,
            time.to,
            sim_range,
            |pack, ctx| pack.step_ctx(ctx, events, time),
            |_| false,
        );
    }

    pub(crate) fn look_pack_block(&self, pos: BlockPos, block_id: &str) -> Vec<LookLine> {
        let state = self.dim.simulation.state();
        if state.packs.is_empty() {
            return Vec::new();
        }
        let world = self.dim.streamer.world();
        let registry = &*self.registry;
        let items = &state.base.items;
        let mut lines = Vec::new();
        for pack in &state.packs {
            lines.extend(pack.look_block(pos, block_id, world, registry, items));
        }
        lines
    }

    pub(crate) fn flash_actor(&mut self, actor_id: u64) {
        let seen = self.seen_actor(actor_id);
        self.hit_feedback(actor_id, seen);
    }

    pub(crate) fn actor_is_down(&self, actor_id: u64) -> bool {
        let now = self.dim.simulation.now_ms();
        let packs = &self.dim.simulation.state().packs;
        packs.iter().any(|pack| pack.actor_down(actor_id, now))
    }

    pub(crate) fn look_pack_actor(&self, actor_id: u64, kind_name: &str) -> Vec<LookLine> {
        let state = self.dim.simulation.state();
        if state.packs.is_empty() {
            return Vec::new();
        }
        let world = self.dim.streamer.world();
        let items = &state.base.items;
        let mut lines = Vec::new();
        for pack in &state.packs {
            lines.extend(pack.look_actor(actor_id, kind_name, world, items));
        }
        lines
    }
}

/// 一组区域：中心格与半径。
type RiteZones = Vec<([i32; 3], u32)>;
/// 农田用的区域按世界格坐标。
type FarmZones = Vec<([mw_world::Coord; 3], u32)>;

impl VoxelGame {
    /// 种植装置种下的作物格。
    fn planted(&self) -> Vec<([i32; 3], &'static str)> {
        #[cfg(feature = "factory")]
        if let Some(factory) = self.dim.simulation.state().factory.as_ref() {
            if let Some(sites) = factory.sites.as_ref() {
                return mw_packs::planted(sites.sim());
            }
        }
        Vec::new()
    }

    /// 仪式等划出的区域：（不刷敌怪，耕地保湿，丰收）。
    fn rite_zones(&self) -> (RiteZones, FarmZones, FarmZones) {
        #[cfg(feature = "factory")]
        if let Some(factory) = self.dim.simulation.state().factory.as_ref() {
            if let Some(sites) = factory.sites.as_ref() {
                let sim = sites.sim();
                return (
                    mw_packs::quiet_zones(sim),
                    mw_packs::wet_zones(sim),
                    mw_packs::bounty_zones(sim),
                );
            }
        }
        Default::default()
    }
}
