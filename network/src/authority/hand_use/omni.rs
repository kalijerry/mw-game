//! 放下的万象仪的联机裁决：插入与取出核心、复制样本。规则在 `mw_omni`。
//!
//! 记录按玩家存，写在 `authority-omni` 域里；改记录和动背包同批提交。
//! 客户端只送动词和方块位置，拿的是什么、解没解锁都看服务端。

use super::campfire::{block_at, terrain};
use crate::authority::handoff::Ledger;
use crate::authority::handoff_hook::Part;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_player::Op;
use mw_omni::Record;
use mw_runtime::action::ResKey;
use mw_sandbox::omni::OMNI_BLOCK;
use mw_save::StateStore;
use mw_session::{Digest, OpId, PlayerId};
use std::collections::BTreeMap;

/// 意图的目标系统名。
pub(in crate::authority) const SYSTEM: &str = "omni";
/// 日志域名，也是存档域名。
pub(in crate::authority) const DOMAIN: &str = "authority-omni";
/// 交接日志里的写者编号。
const WRITER: u64 = crate::authority::writers::OMNI;

type Records = BTreeMap<u64, Record>;

/// 全部玩家插着的核心。
#[derive(Default)]
pub(in crate::authority) struct OmniHost {
    pub(in crate::authority) rev: u64,
    records: Records,
}

impl OmniHost {
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let mut host = Self::default();
        if let Some(bytes) = store.read_state(DOMAIN)? {
            host.load(&bytes)?;
        }
        Ok(host)
    }

    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        // 没人用过的服务器不多写一个域。
        if self.rev > 0 {
            store.write_state(DOMAIN, &encode(self.rev, &self.records))?;
        }
        Ok(())
    }

    fn load(&mut self, bytes: &[u8]) -> Result<()> {
        let bad = || anyhow!("{DOMAIN} 记录不对");
        let rev = u64::from_le_bytes(bytes.get(..8).ok_or_else(bad)?.try_into()?);
        let mut rest = &bytes[8..];
        let mut records = Records::new();
        while !rest.is_empty() {
            let player = u64::from_le_bytes(rest.get(..8).ok_or_else(bad)?.try_into()?);
            let (record, used) = Record::decode(&rest[8..]).ok_or_else(bad)?;
            records.insert(player, record);
            rest = &rest[8 + used..];
        }
        (self.rev, self.records) = (rev, records);
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::authority) fn insert_for_test(&mut self, player: PlayerId, key: &str) {
        let record = self.records.entry(player.0).or_default();
        record.insert(key).unwrap();
    }

    /// 这名玩家是否解锁了随身打开库网；还要身上带着万象仪才算数。
    pub(in crate::authority) fn can_vault(&self, player: PlayerId) -> bool {
        self.records.get(&player.0).is_some_and(Record::can_vault)
    }
}

fn encode(rev: u64, records: &Records) -> Vec<u8> {
    let mut out = rev.to_le_bytes().to_vec();
    for (player, record) in records {
        out.extend(player.to_le_bytes());
        record.encode(&mut out);
    }
    out
}

/// 重放日志里的整份记录。
pub(in crate::authority) fn redo(
    st: &mut AuthorityState,
    stage: &[u8],
    post_rev: u64,
) -> Result<()> {
    st.tools.omni.load(stage)?;
    if st.tools.omni.rev != post_rev {
        bail!("domain {DOMAIN} redone to revision {}", st.tools.omni.rev);
    }
    Ok(())
}

fn position(arg: &str) -> Result<[Coord; 3]> {
    let mut axes = arg.split(' ').map(str::parse::<Coord>);
    let mut next = || axes.next().and_then(Result::ok).context("位置不对");
    let pos = [next()?, next()?, next()?];
    ensure!(axes.next().is_none(), "位置不对");
    Ok(pos)
}

/// 执行一条意图：`insert` 插手上的核心，`remove` 取出一件，`copy` 复制手上的物品。
pub(in crate::authority) fn apply(
    st: &mut AuthorityState,
    player: PlayerId,
    verb: &str,
    arg: &str,
    now: u64,
) -> Result<()> {
    let pos = position(arg)?;
    ensure!(
        crate::authority::factory_query::in_reach(st, player, pos),
        "够不着万象仪"
    );
    let id = block_at(terrain(st)?, pos);
    let name = id.and_then(|id| st.catalog.block_names.get(id.0 as usize));
    ensure!(name.is_some_and(|n| n == OMNI_BLOCK), "那里没有放着万象仪");
    let core = st.players.state.core(player.0).context("player missing")?;
    let held = core.active().held().map(|s| {
        let key = st.players.registry().get(s.item).key.clone();
        (key, s.data.is_some())
    });
    let mut record = st
        .tools
        .omni
        .records
        .get(&player.0)
        .cloned()
        .unwrap_or_default();
    let refused = |why: mw_omni::Refusal| anyhow!(why.message());
    let (op, said) = match verb {
        "insert" => {
            let (key, _) = held.context("手上没有核心")?;
            record.insert(&key).map_err(refused)?;
            let key = ResKey::plain(key);
            let said = match record.can_vault() {
                true => "已插入：随身打开库网解锁",
                false => "已插入：复制样本解锁",
            };
            (Op::Take { key, count: 1 }, said)
        }
        "remove" => {
            let key = ResKey::plain(record.remove().map_err(refused)?.to_owned());
            (Op::Give { key, count: 1 }, "核心已取出")
        }
        "copy" => {
            let (key, has_data) = held.context("手上没有要复制的物品")?;
            record
                .copy(st.world.now_ms(), &key, has_data)
                .map_err(refused)?;
            let key = ResKey::plain(key);
            (Op::Give { key, count: 1 }, "复制了一份样本")
        }
        _ => bail!("unknown omni verb"),
    };
    let stage = st
        .players
        .plan_all(player, vec![op])
        .context("背包放不下或手上的东西不够")?;
    let mut next = st.tools.omni.records.clone();
    next.insert(player.0, record);
    let part = Part {
        name: DOMAIN.to_owned(),
        pre: st.tools.omni.rev,
        post: st.tools.omni.rev + 1,
        stage: encode(st.tools.omni.rev + 1, &next),
    };
    let mut parts = vec![part];
    parts.extend(st.player_part(player, &stage));
    let who = (
        PlayerId(WRITER),
        OpId(st.tools.omni.rev + 1),
        st.world.now_ms(),
        Digest(0),
    );
    st.log_parts(Ledger::Server, who, Handoff::None, parts, &[])?;
    st.tools.omni.rev += 1;
    st.tools.omni.records = next;
    st.players.commit_player(player, stage, now);
    st.online.chat.tell(player, said.into())?;
    Ok(())
}
