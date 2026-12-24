//! 战斗玩法包：低光照刷怪、精英词缀、追击 AI、近战击杀掉落与状态存档。
//! 规则在 `mw_mod_combat::host`（与服务端共用），本包只把结果落到单机的世界、生物台账与掉落。

use crate::bow::ShotRequest;
use crate::look_extra::LookLine;
use crate::pack::{ActorTypeReg, GameplayPack};
use crate::pack_ctx::{InteractionOutcome, PackContext, PackEvent};
use crate::packs::combat_arrows;
use crate::packs::combat_data::{
    actor_regs, COMBAT_PACK_ID, COMBAT_STATE_DOMAIN, HOUND_KIND, HOUND_TAME_ITEM, MOB_KINDS,
};
use crate::packs::combat_hit::{finish_kill, flush_due_drops, handle_blasted, PendingDrop};
use crate::packs::combat_look::look_lines;
use crate::packs::combat_ops::{
    clear_around, step_mob_ai, step_mob_suffocation, try_spawn_mob, ActorBook,
};
use crate::packs::combat_sites;
use mw_combat::tools_hostile_fauna_later::HOUND_MIN_STAGE;
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_mod_combat::host::{
    is_current_layout, mob_steps, validate, Calm, CombatHost, Feed, Strike, MOB_STEP_MS,
};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_sandbox::opening::{CALM_ARCHER_PERCENT, CALM_MS, REVIVE_CLEAR_BLOCKS, REVIVE_SHELTER_MS};
use mw_world::{Coord, World, WorldEvent};
mod gameplay_pack_combat_pack;

/// 构建一个默认的战斗玩法包实例。
pub fn combat_pack() -> Box<dyn GameplayPack> {
    Box::new(CombatPack::new())
}

/// 可选战斗玩法包：敌怪状态由 `mw-mod-combat` 的宿主持有，本包只做世界侧的接线。
///
/// 宿主需要世界种子，读档时拿不到，所以存档字节先放在 `stored`，首次推进或交互时再装入。
#[derive(Default)]
pub struct CombatPack {
    host: Option<CombatHost>,
    stored: Option<Vec<u8>>,
    pending_drops: Vec<PendingDrop>,
}

impl CombatPack {
    /// 创建空的战斗玩法包。
    pub fn new() -> Self {
        Self::default()
    }

    /// 取宿主；首次调用时装入存档内容。旧布局按生物编号到台账取种类与位置。
    fn core(&mut self, ctx: &mut PackContext<'_>) -> &mut CombatHost {
        if self.host.is_none() {
            let bytes = self.stored.take();
            let opened = CombatHost::open(
                ctx.seed as u64,
                ctx.now_ms,
                bytes.as_deref(),
                &ActorBook(&ctx.actors),
            );
            let host = match opened {
                Ok((host, note)) => {
                    if let Some(note) = note {
                        eprintln!("{note}, starting empty");
                    }
                    host
                }
                Err(e) => {
                    eprintln!("combat state unreadable, starting empty: {e}");
                    CombatHost::new(ctx.seed as u64)
                }
            };
            self.host = Some(host);
            // 单机没有进度系统给阶段，工作犬从一开始就会出现（待接进度后改读真实阶段）。
            let host = self.host.as_mut().expect("just installed");
            host.set_stage(HOUND_MIN_STAGE);
            host.set_calm(Calm {
                until_ms: CALM_MS,
                archer_percent: CALM_ARCHER_PERCENT,
            });
        }
        self.host.as_mut().expect("just installed")
    }
}
