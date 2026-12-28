//! 网页指令在权威线程的执行：以配对玩家的身份，玩家离线也行。
//!
//! 网页指令没有会话，不能走玩家命令的触达与视线核对，所以走 `mw_actions::factory::run_factory_web`，
//! 只放行选配方和 `route:` 设置。授权按玩家核对：要有 `web` 命令权限、未被封禁或踢出，且目标格所在
//! 区块在该玩家的写授权内。通过后与玩家命令一样先写交接日志、再提交工厂域；日志记录用玩家编号和
//! 递增的网页操作号，所以崩溃重放只重做工厂域差量，结果与在线执行一致。一条指令的最后一条记录还带
//! [`WebReceipt`]，重启时交还网关，同一指令重发不会再做一次。

use super::grants::CommandPerm;
use super::handoff::Ledger;
use super::state::AuthorityState;
use crate::web::{Action, Job, WebReceipt};
use anyhow::{anyhow, bail, Result};
use mw_actions::factory::run_factory_web;
use mw_coord::{coord, Coord};
use mw_journal::Handoff;
use mw_mod_factory::{FactoryOp, FactoryRead, Kind};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};
use serde_json::{json, Value};

pub(super) fn chunk_of(pos: [Coord; 3]) -> ChunkPos {
    ChunkPos::new(
        pos[0].div_euclid(coord(CHUNK_SIZE)),
        pos[1].div_euclid(coord(CHUNK_SIZE)),
        pos[2].div_euclid(coord(CHUNK_SIZE)),
    )
}

impl AuthorityState {
    /// 每刻执行网页排进来的指令，并回复等待的网关线程。
    pub(super) fn run_web_jobs(&mut self) {
        let Some(jobs) = self
            .server
            .srv_world
            .web
            .as_ref()
            .map(|w| w.shared().ops().take())
        else {
            return;
        };
        for job in jobs {
            if !job.claim.start() {
                continue;
            }
            let result = self.run_web_job(&job).map_err(|e| e.to_string());
            let _ = job.reply.send(result);
        }
    }

    pub(in crate::authority) fn run_web_job(&mut self, job: &Job) -> Result<Value> {
        let player = PlayerId(job.player);
        if !self.grants.has_command(player, CommandPerm::Web) {
            bail!("no_access");
        }
        match &job.action {
            Action::Op(op) => {
                let result = json!({"pos": op.pos, "item": op.item});
                self.web_keeps_modules(player, op)?;
                self.web_apply(player, op.clone(), Some(&job.receipt(result.clone())))?;
                Ok(result)
            }
            Action::Target { node, item, keep } => {
                let result = json!({"node": node, "item": item, "keep_at_least": keep});
                let receipt = job.receipt(result.clone());
                self.web_target(player, *node, (item, *keep), &receipt)?;
                Ok(result)
            }
            Action::Vault { pos, op } => {
                let result = json!({"pos": pos});
                let receipt = job.receipt(result.clone());
                self.web_vault(player, *pos, op, &receipt)?;
                Ok(result)
            }
        }
    }

    /// 维持目标：同物品的旧维持模块先拆掉再装新的；装失败则装回原来的。
    fn web_target(
        &mut self,
        player: PlayerId,
        node: [Coord; 3],
        (item, keep): (&str, u32),
        receipt: &WebReceipt,
    ) -> Result<()> {
        let at = BlockPos::new(node[0], node[1], node[2]);
        let lines = self
            .factory
            .as_ref()
            .ok_or_else(|| anyhow!("not_supported"))?
            .config_lines(at);
        let prefix = format!("route:add:maintain:{item}:");
        let adds: Vec<&String> = lines
            .iter()
            .filter(|l| l.starts_with("route:add:"))
            .collect();
        let old = adds.iter().position(|l| l.starts_with(&prefix));
        let old_line = old.map(|i| adds[i].clone());
        let configure = |spec: String| FactoryOp {
            kind: Kind::Configure,
            pos: node,
            item: spec,
            n: 1,
        };
        // 网页不碰背包：没装维持模块的节点要先在游戏里装一个。
        if old.is_none() && !self.is_creative(player) {
            return Err(anyhow!("not_installed"));
        }
        if let Some(i) = old {
            // 不带回执：停在拆和装之间时，重发应当继续装完。
            self.web_apply(player, configure(format!("route:del:{i}")), None)?;
        }
        let add = configure(format!("{prefix}{keep}"));
        if let Err(e) = self.web_apply(player, add, Some(receipt)) {
            if let Some(line) = old_line {
                let _ = self.web_apply(player, configure(line), None);
            }
            return Err(e);
        }
        Ok(())
    }

    fn is_creative(&self, player: PlayerId) -> bool {
        let core = self.players.state.core(player.0);
        core.is_some_and(|c| c.mode == mw_mod_player::Mode::Creative)
    }

    /// 装拆节点实物件的设置要动背包，网页上拒绝。
    fn web_keeps_modules(&self, player: PlayerId, op: &FactoryOp) -> Result<()> {
        // 没有授权的照旧由 `web_apply` 回 `no_access`，不在这里透露节点内容。
        if !self.grants.may_edit(player, chunk_of(op.pos)) || self.is_creative(player) {
            return Ok(());
        }
        let changed = self.factory.as_ref().and_then(|host| {
            // 本来就不许的操作照旧回 `refused`。
            run_factory_web(&host.view(), op.clone()).ok()?;
            let (mut before, mut after) = host.view().module_change(op.pos, op.kind, &op.item)?;
            before.sort();
            after.sort();
            Some(before != after)
        });
        if changed == Some(true) {
            bail!("not_installed");
        }
        Ok(())
    }

    /// 预设卡套用配方：和页面按钮一样记日志、可重放。
    pub(super) fn load_card(
        &mut self,
        player: PlayerId,
        pos: [Coord; 3],
        recipe: &str,
    ) -> Result<()> {
        let item = format!(
            "{}{}{recipe}",
            mw_factory_host::SITE_SPEC,
            mw_packs::ARM_CARD_KEY
        );
        let op = FactoryOp {
            kind: Kind::Configure,
            pos,
            item,
            n: 1,
        };
        self.web_apply(player, op, None)
    }

    pub(super) fn next_web_op(&mut self) -> u64 {
        self.server.srv_world.web_ops += 1;
        self.server.srv_world.web_ops
    }

    /// 核对授权、规则，先写日志再提交工厂域。失败时状态不变。
    fn web_apply(
        &mut self,
        player: PlayerId,
        op: FactoryOp,
        receipt: Option<&WebReceipt>,
    ) -> Result<()> {
        if !self.grants.may_edit(player, chunk_of(op.pos)) {
            bail!("no_access");
        }
        let host = self
            .factory
            .as_ref()
            .ok_or_else(|| anyhow!("not_supported"))?;
        let stage = run_factory_web(&host.view(), op).map_err(|_| anyhow!("refused"))?;
        let Some(part) = self.factory_part(&stage) else {
            bail!("unchanged");
        };
        let (now, web_op) = (self.world.now_ms(), self.next_web_op());
        let who = (player, OpId(web_op), now, Digest(0));
        let bytes = receipt.map(WebReceipt::encode).unwrap_or_default();
        let ledger = if receipt.is_some() {
            Ledger::Web
        } else {
            Ledger::Server
        };
        let logged = self.log_parts(ledger, who, Handoff::None, vec![part], &bytes)?;
        let host = self
            .factory
            .as_mut()
            .ok_or_else(|| anyhow!("not_supported"))?;
        if let Err(e) = host.commit(&stage) {
            self.void_logged(logged, player, OpId(web_op), now);
            return Err(e);
        }
        Ok(())
    }
}
