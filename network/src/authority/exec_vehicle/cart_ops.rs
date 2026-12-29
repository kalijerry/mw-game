//! 功能矿车交互与收回守恒处理：
//! - `op = 6`：向动力炉矿车投入 1 件手持燃料；
//! - `op = 7`：将手持物品存入容器矿车（运输箱 27 格 / 漏斗 5 格）；
//! - `op = 8`：从容器矿车取出首个非空堆放回背包；
//! - 收回容器矿车时先确保所有物品能完整散落进掉落域（上限不足时拒绝收回，绝不吞物）。

use crate::authority::command::CommandReceipt;
use crate::authority::death_scatter::{table_index, DROP_CAP, PILE};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::carts::refuel_furnace_cart;
use anyhow::{bail, ensure, Context, Result};
use mw_coord::Coord;
use mw_items::ItemStack;
use mw_journal::Handoff;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_session::{Digest, OpId, PlayerId};
use mw_transport::{CART_CHEST_KIND, CART_FURNACE_KIND, CART_HOPPER_KIND};

/// 执行 `op = 6..=8` 的功能矿车交互命令。
pub(super) fn interact_cart(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    (op, id, kind): (u8, u64, &str),
    receipt: &CommandReceipt,
) -> Result<()> {
    match op {
        6 => refuel(st, who, id, kind, receipt),
        7 => deposit(st, who, id, kind, receipt),
        8 => withdraw(st, who, id, kind, receipt),
        _ => bail!("unknown cart op {op}"),
    }
}

fn refuel(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    id: u64,
    kind: &str,
    receipt: &CommandReceipt,
) -> Result<()> {
    ensure!(kind == CART_FURNACE_KIND, "not a furnace cart");
    let player = who.0;
    let items = st.chests.items().clone();
    let held_key = st
        .players
        .core(player)
        .and_then(|c| c.active().held())
        .map(|s| items.get(s.item).key.clone())
        .context("hold fuel in hand")?;
    ensure!(
        mw_mod_containers::fuel_burn_ms(&held_key).is_some(),
        "held item is not fuel"
    );
    let rec = st
        .wildlife
        .carts
        .ensure(id, kind, &items)
        .context("cart missing")?;
    let mut trial = rec.clone();
    ensure!(
        refuel_furnace_cart(&mut trial, &held_key).is_some(),
        "furnace cart fuel full"
    );
    if let Some(stage) = super::stage_item(st, player, &held_key, false)? {
        let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
        st.log_parts(
            Ledger::Command,
            who,
            Handoff::None,
            parts,
            &receipt.encode(),
        )?;
        st.players.commit_stage(stage, st.world.now_ms());
    }
    if let Some(rec) = st.wildlife.carts.records.get_mut(&id) {
        let _ = refuel_furnace_cart(rec, &held_key);
    }
    Ok(())
}

fn deposit(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    id: u64,
    kind: &str,
    receipt: &CommandReceipt,
) -> Result<()> {
    ensure!(
        matches!(kind, CART_CHEST_KIND | CART_HOPPER_KIND),
        "not a container cart"
    );
    let player = who.0;
    let items = st.chests.items().clone();
    let held = st
        .players
        .core(player)
        .and_then(|c| c.active().held())
        .context("no item in hand")?;
    ensure!(held.data.is_none(), "items with extra data unsupported");
    let key_name = items.get(held.item).key.clone();
    let rec = st
        .wildlife
        .carts
        .ensure(id, kind, &items)
        .context("cart missing")?;
    let mut next_chest = rec.container.clone().context("cart has no container")?;
    let gave = next_chest.give(held);
    ensure!(gave > 0, "cart container full");
    let snap = st.players.snap(player, st.player_feet(player));
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::Take {
            key: ResKey::plain(key_name),
            count: gave,
        },
    };
    let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    st.players.commit_stage(stage, st.world.now_ms());
    if let Some(rec) = st.wildlife.carts.records.get_mut(&id) {
        rec.container = Some(next_chest);
    }
    Ok(())
}

fn withdraw(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    id: u64,
    kind: &str,
    receipt: &CommandReceipt,
) -> Result<()> {
    ensure!(
        matches!(kind, CART_CHEST_KIND | CART_HOPPER_KIND),
        "not a container cart"
    );
    let player = who.0;
    let items = st.chests.items().clone();
    let rec = st
        .wildlife
        .carts
        .ensure(id, kind, &items)
        .context("cart missing")?;
    let mut next_chest = rec.container.clone().context("cart has no container")?;
    let Some(taken) = next_chest.take(u32::MAX, &|_| true) else {
        bail!("cart container empty");
    };
    let key_name = items.get(taken.item).key.clone();
    let snap = st.players.snap(player, st.player_feet(player));
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::Give {
            key: ResKey::plain(key_name),
            count: taken.count,
        },
    };
    let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    st.players.commit_stage(stage, st.world.now_ms());
    if let Some(rec) = st.wildlife.carts.records.get_mut(&id) {
        rec.container = Some(next_chest);
    }
    Ok(())
}

/// 收回容器矿车前纯只读预校验并构造单条多行散落载荷；掉落上限不足或无法映射时拒绝，绝不改状态。
pub(super) fn plan_cart_scatter(
    st: &AuthorityState,
    id: u64,
    pos_mm: [Coord; 3],
) -> Result<Option<Vec<u8>>> {
    let Some(chest) = st.wildlife.carts.get(id).and_then(|r| r.container.clone()) else {
        return Ok(None);
    };
    let stacks: Vec<ItemStack> = chest.slots().iter().flatten().copied().collect();
    if stacks.is_empty() {
        return Ok(None);
    }
    let items = st.chests.items().clone();
    let cell = pos_mm.map(|v| v.div_euclid(1_000));
    let mut spawn_mm = [0 as Coord; 3];
    for i in 0..3 {
        spawn_mm[i] = cell[i]
            .checked_mul(1_000)
            .and_then(|v| v.checked_add(500))
            .context("cart scatter coordinate overflow")?;
    }
    let mut lines = Vec::new();
    let mut need_piles = 0usize;
    for s in stacks {
        ensure!(s.data.is_none(), "cart holds items with extra data");
        let key = ResKey::plain(items.get(s.item).key.clone());
        let item_idx = table_index(st, &key).context("cart item cannot scatter without table")?;
        let mut left = s.count;
        while left > 0 {
            let chunk = left.min(PILE);
            need_piles = need_piles
                .checked_add(1)
                .context("cart scatter pile count overflow")?;
            lines.push(format!(
                "spawn {} {} {} 0 0 0 {item_idx} {chunk} 0",
                spawn_mm[0], spawn_mm[1], spawn_mm[2]
            ));
            left -= chunk;
        }
    }
    let cur_drops = st
        .world
        .snapshot_of::<DropsSnapshot>(DROPS_ID)
        .map(|(_, d)| d.drop_count)
        .context("drops domain unavailable")?;
    ensure!(
        cur_drops
            .checked_add(need_piles)
            .is_some_and(|total| total <= DROP_CAP),
        "cart not empty and drop cap reached"
    );
    Ok(Some(lines.join("\n").into_bytes()))
}
