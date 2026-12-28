//! 整体搬迁器：空手点一台机器，整台拿走；装着机器时点哪一面，就摆到那一面外的空格。
//! 能不能搬在 `FactoryState::movable`，手里拿的是什么在 `mw_sandbox::mover`。
//!
//! 内容从不经过物品：拿起时停放到工厂的远处坐标，原地同时拆掉空机器；放下时挪回新位置。
//! 地形、背包和工厂三份差量写在同一条日志里，任何一步被拒就什么都不变。

use super::FactoryHost;
use crate::authority::block_table::reference;
use crate::authority::exec_act::Planned;
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::face_neighbor;
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_coord::{coord, Coord};
use mw_mod_factory::FactoryStage;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::mover::{self, Load};
use mw_session::PlayerId;
use mw_world::{BlockPos, BlockRegistry, Body, ChunkPos, CHUNK_SIZE};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// 别人在这么久之内看过这台机器，就算正在用。
const BUSY_MS: u64 = 3_000;
/// 停放拿起来的机器的高度，远低于世界能载入的范围。
const HOLD_Y: i32 = -(1 << 30);

/// 每台机器最近是谁在什么时候看过。
pub(super) type Viewers = Mutex<BTreeMap<[Coord; 3], BTreeMap<u64, u64>>>;

impl FactoryHost {
    /// 记下 `player` 在 `now_ms` 看了 `pos` 处的窗口。
    pub(in crate::authority) fn note_viewer(&self, pos: [Coord; 3], player: u64, now_ms: u64) {
        let mut seen = self.viewers.lock().unwrap_or_else(|e| e.into_inner());
        seen.retain(|_, who| {
            who.retain(|_, at| now_ms.saturating_sub(*at) <= BUSY_MS);
            !who.is_empty()
        });
        seen.entry(pos).or_default().insert(player, now_ms);
    }

    fn busy(&self, pos: [Coord; 3], player: u64, now_ms: u64) -> bool {
        let seen = self.viewers.lock().unwrap_or_else(|e| e.into_inner());
        seen.get(&pos).is_some_and(|who| {
            who.iter()
                .any(|(&other, &at)| other != player && now_ms.saturating_sub(at) <= BUSY_MS)
        })
    }
}

/// 手持搬迁器右键时接手；不是搬迁器、或空搬迁器点的不是机器，返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    (pos, face): ([Coord; 3], u8),
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let reg = views.player.registry();
    let Some(held) = active.held() else {
        return Ok(None);
    };
    if !mover::is_mover(&reg.get(held.item).key) {
        return Ok(None);
    }
    // 工厂要先看过此前的全部方块变化，停放的内容才不会被旧变化冲掉。
    st.sync_factory()?;
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let at = |p: [Coord; 3]| BlockPos::new(p[0], p[1], p[2]);
    let now = st.world.now_ms();
    let load = mover::load(reg, held);
    let (cell, block, next, factory) = match &load {
        None => {
            let id = views.terrain.block(pos).context("block missing")?;
            let name = st
                .catalog
                .block_names
                .get(id.0 as usize)
                .context("block name")?;
            let name = name.clone();
            let blocks = reference()?;
            let big = blocks.lookup(&name).is_some_and(|i| match blocks.body(i) {
                Some(Body::Home(cells)) => !cells.is_empty(),
                Some(Body::Fill(_)) => true,
                None => false,
            });
            if big {
                return tell(st, player, pos, "占好几格的设备不能整个搬走。");
            }
            let Some(host) = st.factory.as_ref() else {
                return Ok(None);
            };
            match host.state.movable(at(pos), id, &name) {
                Ok(false) => return Ok(None),
                Ok(true) => {}
                Err(why) => return tell(st, player, pos, why),
            }
            if !st.chests.containers.locks.allows(pos, player.0) || host.busy(pos, player.0, now) {
                return tell(st, player, pos, "有别人正在用这台机器，等他用完再搬。");
            }
            // 时间和玩家拼成停放坐标：每次拿起都是一个新位置。
            let hold = BlockPos::new(
                coord((now % (1 << 30)) as i32),
                coord(HOLD_Y),
                coord((player.0 % (1 << 30)) as i32),
            );
            if host.state.holds_moved(hold) {
                return tell(st, player, pos, "搬迁器还没缓过来，再点一次。");
            }
            let next = Load { hold, block: name };
            let stage = FactoryStage::haul(pos, [hold.x, hold.y, hold.z]);
            (pos, "base:air".to_owned(), Some(next), stage)
        }
        Some(load) => {
            let cell = face_neighbor(pos, face).context("bad face")?;
            let free = views
                .terrain
                .block(cell)
                .and_then(|b| st.catalog.block_names.get(b.0 as usize))
                .is_some_and(|n| n == "base:air");
            if !free || stands_in(st, views, cell) {
                return tell(st, player, pos, "这一面外面没有空位放机器。");
            }
            let hold = load.hold;
            if !st
                .factory
                .as_ref()
                .is_some_and(|h| h.state.holds_moved(hold))
            {
                // 复制出来的搬迁器，或换了维度：里面没有可放的东西，什么都不动。
                return tell(
                    st,
                    player,
                    pos,
                    "这里取不出这台机器：它已经放下，或是在别的世界拿起的。",
                );
            }
            let stage = FactoryStage::haul([hold.x, hold.y, hold.z], cell);
            (cell, load.block.clone(), None, stage)
        }
    };
    let mut stages = BaseStages::default();
    let id = views.terrain.block_id(&block).context("block missing")?;
    stages.terrain.set(cell, id);
    let stack = mover::with_load(reg, held, next.as_ref());
    stages.player = swap(views, player, active.selected, held, stack)?;
    let [x, y, z] = cell.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let planned = Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: ChunkPos::new(x, y, z),
    };
    Ok(Some(Used::Move(Box::new((planned, factory)))))
}

fn tell(
    st: &mut AuthorityState,
    player: PlayerId,
    pos: [Coord; 3],
    why: &str,
) -> Result<Option<Used>> {
    st.online.chat.tell(player, why.into())?;
    super::wand::quiet(st, pos).map(Some)
}

/// 有没有在线玩家正站在这一格里。
fn stands_in(st: &AuthorityState, views: &BaseViews<'_>, cell: [Coord; 3]) -> bool {
    st.online.active_players.keys().any(|&p| {
        let Some(feet) = crate::authority::factory_query::feet_of(st, p) else {
            return views.player.core(p.0).is_none();
        };
        let [x, y, z] = feet.map(|v| v.floor() as Coord);
        cell == [x, y, z] || cell == [x, y + 1, z]
    })
}

/// 手里这一把换成装上或卸下机器后的样子。
fn swap(
    views: &BaseViews<'_>,
    player: PlayerId,
    slot: usize,
    from: mw_items::ItemStack,
    to: mw_items::ItemStack,
) -> Result<PlayerStage> {
    let reg = views.player.registry();
    let key = |s: mw_items::ItemStack| {
        let data = s.data.map(|d| (*reg.item_data(d)).clone());
        ResKey::new(
            reg.get(s.item).key.clone(),
            data.unwrap_or_default().into_iter().collect(),
        )
    };
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::SwapOne {
            slot: u16::try_from(slot).context("slot")?,
            from: key(from),
            to: key(to),
        },
    };
    let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    Ok(stage)
}
