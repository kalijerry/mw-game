//! 库网写命令：下单、撤单、从网络取到背包、从背包存进网络。
//!
//! 与工厂窗口命令同一套顺序：先核对，写交接日志，再提交；提交不成作废日志并整条拒绝。
//! 存取的一条日志含玩家域与库网两部分。回执的修订是提交后的库网修订。

mod bag;
mod chain_craft;
mod craft;

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::recovery::Refusal;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_session::{Digest, OpId, PlayerId};
use mw_vault_host::{GearOp, VaultOp};

/// 已通过票据与会话准入的库网命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_vault_cmd(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    match run(st, ticket, who, cmd, now) {
        Ok(receipt) => {
            let saved = st
                .online
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.online.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(e) => {
            let why = Refusal::from_error(&e);
            let saved = st.seal_not_executed(player, op, digest, why);
            st.online.sessions.disconnected(player, now);
            saved?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    (player, op, digest): (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Vault { pos, op: action } = cmd else {
        bail!("not a vault command");
    };
    if !st.chests.containers.locks.allows(*pos, player.0) {
        bail!("容器已上锁");
    }
    st.ensure_player(player, ticket, now)?;
    if matches!(action, VaultOp::CutFace { .. }) {
        may_cut(st, ticket, player, *pos)?;
    }
    if !super::vault_reach::reaches(st, player, *pos) {
        bail!("终端够不着");
    }
    // 经随身终端动货或合成要有电，做成了才扣。
    let remote = matches!(
        action,
        VaultOp::Take { .. }
            | VaultOp::Put { .. }
            | VaultOp::TakeFluid { .. }
            | VaultOp::Craft { .. }
            | VaultOp::CraftRecipe { .. }
            | VaultOp::ChainCraft { .. }
    ) && super::vault_reach::only_by_pocket(st, player, *pos);
    if remote
        && !st
            .factory
            .as_ref()
            .is_some_and(|f| f.vault_charged(player.0))
    {
        bail!("随身终端没电了，到终端跟前右键一次充满");
    }
    if matches!(
        action,
        VaultOp::CraftRecipe { .. } | VaultOp::ChainCraft { .. }
    ) {
        return chain_craft::run_craft(st, (player, op, digest), cmd, remote, now);
    }
    let action = &bag::fill_carried(st, player, action)?;
    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    if !host.vault_ready(*pos, action) {
        bail!("终端不在线");
    }
    // 合成要扣好几种料，自己算两边的差量。
    let (player_stage, disks, boxes) = match action {
        VaultOp::Craft { pattern, all } => craft::plan(st, player, *pos, pattern, *all)?,
        _ => bag::moved(st, player, *pos, action)?,
    };
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: st.factory.as_ref().map_or(0, |f| f.vault_rev()) + u64::from(disks.is_some()),
        placements: 0,
    };
    let mut parts = Vec::new();
    if let Some(stage) = &player_stage {
        parts.extend(st.player_part(player, stage));
    }
    parts.extend(disks.as_ref().and_then(|op| st.vault_part(*pos, op)));
    parts.extend(boxes.as_ref().and_then(|b| st.chest_part(b)));
    let logged = st.log_parts(
        Ledger::Command,
        (player, op, now, digest),
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let host = st
        .factory
        .as_mut()
        .ok_or_else(|| anyhow!("no factory line"))?;
    let order = host.vault_next_order();
    if disks.is_some_and(|op| !host.vault_apply(*pos, &op)) {
        st.void_logged(logged, player, op, now);
        if matches!(action, VaultOp::Gear(GearOp::MemoryPaste { .. })) {
            let line = "记忆卡贴不上：巨库里还有别的东西".to_owned();
            let _ = st.online.chat.tell(player, line);
        }
        if matches!(action, VaultOp::Gear(GearOp::BulkLock { .. })) {
            let _ = st
                .online
                .chat
                .tell(player, "巨库指定物品失败：请先清空里面的物品".into());
        }
        bail!("库网拒绝了这个操作");
    }
    // 记住是谁下的单，做完时任务进度记给他的队伍。
    super::quest::orders::placed(st, player, order);
    if let Some(boxes) = boxes {
        st.dim.chests.commit(boxes, st.dim.world.now_ms());
    }
    if let Some(stage) = player_stage {
        st.players.commit_stage(stage, st.world.now_ms());
    }
    if let (true, Some(f)) = (remote, st.factory.as_mut()) {
        f.vault_spend(player.0);
    }
    if let VaultOp::CutFace { .. } = action {
        let cut = st.factory.as_ref().is_some_and(|f| f.vault_cut(*pos) != 0);
        st.online.chat.tell(
            player,
            if cut {
                "已断开这一面"
            } else {
                "已接回这一面"
            }
            .into(),
        )?;
    }
    if let VaultOp::Gear(gear) = action {
        let point = st.factory.as_ref().filter(|f| f.vault_is_point(*pos));
        let range = matches!(gear, GearOp::PortCardAdd { .. } | GearOp::PortCardsTake);
        let line = match point.filter(|_| range) {
            Some(f) => Some(format!("接入点覆盖半径 {} 格", f.vault_point_radius(*pos))),
            None => memory_line(gear),
        };
        if let Some(line) = line {
            st.online.chat.tell(player, line)?;
        }
    }
    if let VaultOp::Gear(GearOp::BulkLock { item }) = action {
        let line = match item.as_deref() {
            Some(key) => {
                let reg = st.players.registry();
                let name = reg.id(key).map_or(key, |id| reg.get(id).name.as_str());
                format!("巨库已指定物品：{name}")
            }
            None => "巨库已取消指定物品".to_owned(),
        };
        st.online.chat.tell(player, line)?;
    }
    Ok(receipt)
}

/// 记忆卡做完后告诉本人的话。
fn memory_line(gear: &GearOp) -> Option<String> {
    match gear {
        GearOp::MemoryCopy { .. } => Some("记忆卡：已抄下这里的设置".into()),
        GearOp::DiskFluid { pour: false, .. } => Some("液体抽进了便携流体盘，潜行右键倒回".into()),
        GearOp::DiskFluid { pour: true, .. } => Some("便携流体盘里的液体倒进了储罐".into()),
        GearOp::MemoryPaste { card, .. } => {
            let name = mw_vault_host::Setup::of(card)?.name();
            Some(format!("记忆卡：已把设置贴到{name}"))
        }
        GearOp::PortCardAdd { card, .. } if card.item != mw_vault_host::SPEED_CARD => {
            Some(card_line(&card.item).to_owned())
        }
        _ => None,
    }
}

fn card_line(item: &str) -> &'static str {
    use mw_vault_host::UpgradeCard as Card;
    match Card::of(item) {
        Some(Card::Capacity) => "容量卡已装上：多一个指定格",
        Some(Card::Invert) => "反相卡已装上：名单里的不收",
        Some(Card::Fuzzy) => "模糊卡已装上：用过的同种物品也送",
        Some(Card::Craft) => "制作卡已装上：缺货时自动下单",
        Some(Card::Signal) => "信号卡已装上：挨着点亮的信号件才工作",
        _ => "功能卡已装上",
    }
}

/// 断面是改动世界里的线缆：要拿着库网扳手，并且这里许他改。
fn may_cut(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<()> {
    let held = st.players.core(player).and_then(|c| c.active().held());
    let wrench =
        held.is_some_and(|h| st.players.registry().get(h.item).key == mw_vault_host::tools::WRENCH);
    anyhow::ensure!(wrench, "要拿着库网扳手");
    let chunk = super::command::chunk_of_block(&pos);
    st.grants
        .can_edit(ticket, chunk)
        .ok_or_else(|| anyhow!("chunk access denied"))?;
    anyhow::ensure!(st.claims_allow_edit(player, pos), "claim permission denied");
    // 刚放下的线缆要先收进工厂镜像。
    st.sync_factory()
}
