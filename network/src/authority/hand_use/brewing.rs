//! 服务端炼药台（`base:brewing_stand`）状态托管、持久化与右键交互。
//!
//! 规则来自 `mw_sandbox::brewing`，与单机共用。按 `(维度, 64 位坐标)` 索引，
//! 随世界安全边界存入 `authority-brewing` 状态域；拆除方块时在提交后清理。

use crate::authority::command::CommandReceipt;
use crate::authority::exec_act::Planned;
use crate::authority::fishing::{PostUse, Used};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::Outcome;
use mw_coord::Coord;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::brewing::{
    BrewingStand, BREWING_STAND, BREW_FUEL_KEY, FUEL_CHARGES_PER_POWDER, MAX_FUEL_COUNT,
};
use mw_sandbox::brewing_recipes::{
    bottle_from_key, brew_step, BrewBottle, POTION_PAYLOAD_DOMAIN, POTION_PAYLOAD_VERSION,
};
use mw_save::StateStore;
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 服务端炼药台持久化域名。
pub(super) const DOMAIN: &str = "authority-brewing";

/// 全局炼药台状态表。
#[derive(Clone, Debug, Default)]
pub(in crate::authority) struct BrewingHost {
    pub(in crate::authority) stands: BTreeMap<(String, [Coord; 3]), BrewingStand>,
    last_ms: Option<u64>,
}

impl BrewingHost {
    /// 从存档读取全部炼药台状态；缺失则为空表。
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        Ok(Self {
            stands: super::brewing_save::load(store)?,
            last_ms: None,
        })
    }

    /// 随世界批次保存全部炼药台；空表时移除域键。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        super::brewing_save::save(self, store)
    }

    /// 按游戏时间推进全部活跃炼药台。
    pub(in crate::authority) fn step(&mut self, now_ms: u64) {
        let dt = match self.last_ms {
            Some(prev) => now_ms.saturating_sub(prev).min(60_000) as u32,
            None => 0,
        };
        self.last_ms = Some(now_ms);
        if dt == 0 {
            return;
        }
        for stand in self.stands.values_mut() {
            stand.tick(dt);
        }
    }

    /// 读取指定坐标炼药台的比较器输出（`0..=15`）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn comparator(&self, dim: &str, pos: [Coord; 3]) -> u8 {
        self.stands
            .get(&(dim.to_owned(), pos))
            .map_or(0, BrewingStand::comparator_signal)
    }
}

/// 构造含完整附加数据（如 `payload.base:potion`）的稳定 [`ResKey`]。
pub(super) fn stack_res_key(
    reg: &mw_items::ItemRegistry,
    stack: mw_items::ItemStack,
    key: &str,
) -> ResKey {
    let data = stack
        .data
        .and_then(|d| reg.try_item_data(d))
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    ResKey::new(key.to_owned(), data)
}

/// 若右键命中 `base:brewing_stand`，规划装填燃料/药瓶/原料或取回成品药水（提交后才写入状态）。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let is_stand = views
        .terrain
        .block(pos)
        .and_then(|id| st.catalog.block_names.get(id.0 as usize))
        .is_some_and(|n| n == BREWING_STAND);
    if !is_stand {
        return Ok(None);
    }
    let dim = st.route.cur_dim.as_str().to_owned();
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let slot_idx = u16::try_from(active.selected).context("slot")?;
    let reg = views.player.registry();
    let held = active.held();
    let chunk = ChunkPos::new(
        pos[0].div_euclid(i64::from(CHUNK_SIZE)),
        pos[1].div_euclid(i64::from(CHUNK_SIZE)),
        pos[2].div_euclid(i64::from(CHUNK_SIZE)),
    );
    let mut stand = st
        .tools
        .brewing
        .stands
        .get(&(dim.clone(), pos))
        .cloned()
        .unwrap_or_default();
    let mut stages = BaseStages::default();
    let note;
    if let Some(stack) = held {
        let key = reg.get(stack.item).key.clone();
        let short = key.strip_prefix("base:").unwrap_or(&key);
        let held_res = stack_res_key(reg, stack, &key);
        let can_ing_blaze = short == BREW_FUEL_KEY
            && stand.fuel_charges == FUEL_CHARGES_PER_POWDER
            && stand
                .ingredient
                .as_ref()
                .is_none_or(|(k, c)| k == BREW_FUEL_KEY && *c < 64);
        if short == BREW_FUEL_KEY && !can_ing_blaze {
            if !stand.add_fuel(1) {
                bail!("brewing stand fuel slot full ({MAX_FUEL_COUNT})");
            }
            take_one(views, player, slot_idx, held_res, &mut stages)?;
            note = format!("已加入炽核粉（剩余燃料 {} 次）", stand.fuel_charges);
        } else if let Some(bottle) = decode_held_bottle(reg, stack, &key) {
            let Some(empty) = stand.bottles.iter().position(Option::is_none) else {
                bail!("brewing stand bottle slots full");
            };
            stand.bottles[empty] = Some(bottle);
            take_one(views, player, slot_idx, held_res, &mut stages)?;
            note = format!("已放入药瓶（比较器 {}）", stand.comparator_signal());
        } else if is_known_ingredient(short) {
            if let Some((cur, c)) = &mut stand.ingredient {
                if cur != short || *c >= 64 {
                    bail!("brewing stand ingredient slot occupied");
                }
                *c += 1;
            } else {
                stand.ingredient = Some((short.to_owned(), 1));
            }
            take_one(views, player, slot_idx, held_res, &mut stages)?;
            note = format!("已放入原料 {short}（燃料 {}）", stand.fuel_charges);
        } else {
            return Ok(None);
        }
    } else if let Some(idx) = stand.bottles.iter().position(Option::is_some) {
        let Some(bottle) = stand.bottles[idx].take() else {
            return Ok(None);
        };
        let give_key = bottle.item_key();
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: Op::Give {
                key: bottle_res_key(bottle, give_key),
                count: 1,
            },
        };
        let checked =
            PlayerDomain::check(views.player, &intent).map_err(|r| anyhow::anyhow!("{r:?}"))?;
        let mut pstage = PlayerStage::default();
        PlayerDomain::apply(views.player, &mut pstage, &checked.plan)
            .map_err(|r| anyhow::anyhow!("{r:?}"))?;
        stages.player = pstage;
        note = format!("取出 {give_key}（比较器 {}）", stand.comparator_signal());
    } else {
        let note = format!(
            "炼药台：燃料 {}/{} · 比较器 {}",
            stand.fuel_charges,
            FUEL_CHARGES_PER_POWDER,
            stand.comparator_signal()
        );
        let _ = st.online.chat.tell(player, note);
        return Ok(Some(Used::Quiet(quiet_receipt(st, chunk))));
    }
    let planned = Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    };
    let post = PostUse::Brewing {
        dim,
        pos,
        stand,
        player,
        note,
    };
    Ok(Some(Used::CommitThen(Box::new(planned), Box::new(post))))
}

fn quiet_receipt(st: &AuthorityState, chunk: ChunkPos) -> CommandReceipt {
    let (revision, placements) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or((0, 0), |(rev, t)| (rev, t.placements));
    CommandReceipt {
        chunk,
        revision,
        placements,
    }
}

fn decode_held_bottle(
    reg: &mw_items::ItemRegistry,
    stack: mw_items::ItemStack,
    key: &str,
) -> Option<BrewBottle> {
    if let Some(payload) = reg.payload(stack, POTION_PAYLOAD_DOMAIN) {
        if payload.version == POTION_PAYLOAD_VERSION {
            return BrewBottle::decode(&payload.bytes);
        }
    }
    bottle_from_key(key)
}

fn bottle_res_key(bottle: BrewBottle, item_key: &str) -> ResKey {
    match bottle {
        BrewBottle::Potion { .. } => {
            let mut raw = vec![POTION_PAYLOAD_VERSION];
            raw.extend_from_slice(&bottle.encode());
            ResKey::new(
                item_key.to_owned(),
                vec![(format!("payload.{POTION_PAYLOAD_DOMAIN}"), raw)],
            )
        }
        _ => ResKey::plain(item_key.to_owned()),
    }
}

fn is_known_ingredient(short: &str) -> bool {
    brew_step(BrewBottle::Water, short).is_some()
        || brew_step(BrewBottle::Awkward, short).is_some()
        || matches!(
            short,
            "signal_wire" | "glow_dust" | "ferment_paste" | "burst_powder" | "mist_essence"
        )
}

fn take_one(
    views: &BaseViews<'_>,
    player: PlayerId,
    slot: u16,
    key: ResKey,
    stages: &mut BaseStages,
) -> Result<()> {
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::TakeSlot {
            slot,
            key,
            count: 1,
        },
    };
    let checked =
        PlayerDomain::check(views.player, &intent).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let mut pstage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut pstage, &checked.plan)
        .map_err(|r| anyhow::anyhow!("{r:?}"))?;
    stages.player = pstage;
    Ok(())
}

impl AuthorityState {
    /// 推进全部活跃炼药台（每个模拟刻调用）。
    pub(in crate::authority) fn step_brewing(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        self.tools.brewing.step(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
