//! 服务端炼药锅（`base:cauldron`）状态托管、持久化、滴水石承接与右键交互。

use crate::authority::exec_act::Planned;
use crate::authority::fishing::{PostUse, Used};
use crate::authority::hand_use::brewing::stack_res_key;
use crate::authority::state::AuthorityState;
use anyhow::{Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::Outcome;
use mw_coord::Coord;
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_sandbox::brewing::CAULDRON;
use mw_sandbox::brewing_recipes::{
    bottle_from_key, effect_code, BrewBottle, POTION_PAYLOAD_DOMAIN, POTION_PAYLOAD_VERSION,
};
use mw_sandbox::cauldron::{Cauldron, DripSource};
use mw_save::StateStore;
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 服务端炼药锅持久化域名。
pub(super) const DOMAIN: &str = "authority-cauldron";

/// 全局炼药锅状态表。
#[derive(Clone, Debug, Default)]
pub(in crate::authority) struct CauldronHost {
    pub(in crate::authority) cauldrons: BTreeMap<(String, [Coord; 3]), Cauldron>,
    last_ms: Option<u64>,
}

impl CauldronHost {
    /// 从存档读取全部炼药锅状态。
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        Ok(Self {
            cauldrons: super::cauldron_save::load(store)?,
            last_ms: None,
        })
    }

    /// 随世界批次保存炼药锅状态；空表时移除域键。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        super::cauldron_save::save(self, store)
    }

    /// 读取指定坐标炼药锅的比较器信号（`0..=3`）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn comparator(&self, dim: &str, pos: [Coord; 3]) -> u8 {
        self.cauldrons
            .get(&(dim.to_owned(), pos))
            .map_or(0, Cauldron::comparator_signal)
    }

    /// 按滴水石检测结果推进一次滴落计时。
    pub(in crate::authority) fn step_with(
        &mut self,
        now_ms: u64,
        mut source_of: impl FnMut(&str, [Coord; 3]) -> DripSource,
    ) {
        let dt = match self.last_ms {
            Some(prev) => now_ms.saturating_sub(prev).min(60_000) as u32,
            None => 0,
        };
        self.last_ms = Some(now_ms);
        if dt == 0 {
            return;
        }
        for ((dim, pos), c) in &mut self.cauldrons {
            let src = source_of(dim, *pos);
            c.drip_tick(dt, src);
        }
    }
}

/// 若右键命中 `base:cauldron`，处理桶瓶互转、漂洗染色护甲/旗帜与药水浸箭。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let is_cauldron = views
        .terrain
        .block(pos)
        .and_then(|id| st.catalog.block_names.get(id.0 as usize))
        .is_some_and(|n| n == CAULDRON);
    if !is_cauldron {
        return Ok(None);
    }
    let dim = st.route.cur_dim.as_str().to_owned();
    let core = views.player.core(player.0).context("player missing")?;
    let active = core.active();
    let slot_idx = u16::try_from(active.selected).context("slot")?;
    let reg = views.player.registry();
    let Some(stack) = active.held() else {
        return Ok(None);
    };
    let key = reg.get(stack.item).key.clone();
    let short = key.strip_prefix("base:").unwrap_or(&key);
    let held_res = stack_res_key(reg, stack, &key);
    let mut cauldron = st
        .tools
        .cauldrons
        .cauldrons
        .get(&(dim.clone(), pos))
        .cloned()
        .unwrap_or_default();
    let mut stages = BaseStages::default();
    let note;
    if let Some(to) = cauldron.use_bucket(short) {
        swap_one(
            views,
            player,
            slot_idx,
            held_res,
            ResKey::plain(to.to_owned()),
            &mut stages,
        )?;
        note = format!("炼药锅液面比较器：{}", cauldron.comparator_signal());
    } else if short == "glass_bottle" {
        let Some(bottle) = cauldron.fill_bottle() else {
            return Ok(None);
        };
        let to = bottle_res_key(bottle);
        swap_one(views, player, slot_idx, held_res, to, &mut stages)?;
        note = format!(
            "已盛取 {}（比较器 {}）",
            bottle.item_key(),
            cauldron.comparator_signal()
        );
    } else if let Some(bottle) = decode_bottle(reg, stack, &key) {
        if !cauldron.pour_bottle(bottle) {
            return Ok(None);
        }
        swap_one(
            views,
            player,
            slot_idx,
            held_res,
            ResKey::plain("glass_bottle".to_owned()),
            &mut stages,
        )?;
        note = format!("已倒入炼药锅（比较器 {}）", cauldron.comparator_signal());
    } else if let Some((dipped, spec)) = cauldron.tip_arrows(short, 1) {
        let to = arrow_res_key(spec);
        swap_one(views, player, slot_idx, held_res, to, &mut stages)?;
        note = format!(
            "已浸渍 {dipped} 支药箭（比较器 {}）",
            cauldron.comparator_signal()
        );
    } else if let Some(cleaned) = cauldron.wash_item(&key) {
        swap_one(
            views,
            player,
            slot_idx,
            held_res,
            ResKey::plain(cleaned),
            &mut stages,
        )?;
        note = format!("已漂洗物品（比较器 {}）", cauldron.comparator_signal());
    } else {
        return Ok(None);
    }
    let chunk = ChunkPos::new(
        pos[0].div_euclid(i64::from(CHUNK_SIZE)),
        pos[1].div_euclid(i64::from(CHUNK_SIZE)),
        pos[2].div_euclid(i64::from(CHUNK_SIZE)),
    );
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
    let post = PostUse::Cauldron {
        dim,
        pos,
        cauldron,
        player,
        note,
    };
    Ok(Some(Used::CommitThen(Box::new(planned), Box::new(post))))
}

fn decode_bottle(
    reg: &mw_items::ItemRegistry,
    stack: mw_items::ItemStack,
    key: &str,
) -> Option<BrewBottle> {
    if let Some(p) = reg.payload(stack, POTION_PAYLOAD_DOMAIN) {
        if p.version == POTION_PAYLOAD_VERSION {
            return BrewBottle::decode(&p.bytes);
        }
    }
    bottle_from_key(key)
}

pub(in crate::authority) fn bottle_res_key(bottle: BrewBottle) -> ResKey {
    match bottle {
        BrewBottle::Potion { .. } => {
            let mut raw = vec![POTION_PAYLOAD_VERSION];
            raw.extend_from_slice(&bottle.encode());
            ResKey::new(
                bottle.item_key().to_owned(),
                vec![(format!("payload.{POTION_PAYLOAD_DOMAIN}"), raw)],
            )
        }
        _ => ResKey::plain(bottle.item_key().to_owned()),
    }
}

fn arrow_res_key(spec: BrewBottle) -> ResKey {
    let key = match spec {
        BrewBottle::Potion {
            effect: effect_code::FROSTBITE,
            ..
        } => "frost_arrow",
        _ => "tipped_arrow",
    };
    let mut raw = vec![POTION_PAYLOAD_VERSION];
    raw.extend_from_slice(&spec.encode());
    ResKey::new(
        key.to_owned(),
        vec![(format!("payload.{POTION_PAYLOAD_DOMAIN}"), raw)],
    )
}

fn swap_one(
    views: &BaseViews<'_>,
    player: PlayerId,
    slot: u16,
    from: ResKey,
    to: ResKey,
    stages: &mut BaseStages,
) -> Result<()> {
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::SwapOne { slot, from, to },
    };
    let checked =
        PlayerDomain::check(views.player, &intent).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let mut pstage = PlayerStage::default();
    PlayerDomain::apply(views.player, &mut pstage, &checked.plan)
        .map_err(|r| anyhow::anyhow!("{r:?}"))?;
    stages.player = pstage;
    Ok(())
}
