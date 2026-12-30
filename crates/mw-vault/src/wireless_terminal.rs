//! 便携无线库网终端（分档解锁）：绑定主库网核心后，按档位开放基地内或跨维度远程存取与下单。
//!
//! 复用 `Pocket` 的电池与操作编号去重逻辑、`wireless::covered_with_relay` 的同维/中继覆盖
//! 以及 `mw_world::load_tickets::LoadTickets` 协作接口；跨维度直连收附加耗电，配对中继可降耗。

mod codec;
mod types;

pub use types::{LinkAccess, TerminalCtx, TerminalError};

use crate::access::{Acl, Perm, PlayerId};
use crate::engine::Engine;
use crate::federation::NetId;
use crate::job::JobId;
use crate::media::Medium;
use crate::plan::{Chooser, Request};
use crate::pocket::{Gate, Pocket};
use crate::processor::Processor;
use crate::vault::Stock;
use crate::wireless::{covered, covered_with_relay, AccessPoint, Area, BPS_SCALE};
use crate::wireless_config::{cell_chunk, TerminalTier, WirelessRules};
use crate::{Cell, Key};

/// 绑定到主库网核心、支持分档解锁与跨维度下单的便携无线终端。
#[derive(Clone, Debug)]
pub struct WirelessTerminal {
    pocket: Pocket,
    tier: TerminalTier,
    core_anchor: Option<(Area, Cell)>,
}

impl WirelessTerminal {
    /// 创建处于指定初始档位（默认 `Local`）且未绑定的便携无线终端。
    pub fn new(tier: TerminalTier, rules: WirelessRules) -> Self {
        let mut pocket = Pocket::new();
        pocket.battery = rules.terminal_battery_full;
        Self {
            pocket,
            tier,
            core_anchor: None,
        }
    }

    /// 返回当前终端档位。
    pub fn tier(&self) -> TerminalTier {
        self.tier
    }

    /// 返回当前剩余电量。
    pub fn battery(&self) -> u32 {
        self.pocket.battery
    }

    /// 若已绑定主库网核心，返回 `(网络编号, 绑定者, 核心区域, 核心坐标)`。
    pub fn bound_info(&self) -> Option<(NetId, PlayerId, Area, Cell)> {
        let (net, by) = self.pocket.bound()?;
        let (area, at) = self.core_anchor?;
        Some((net, by, area, at))
    }

    /// 绑定到主库网核心：校验绑定者查看权限与核心处存在在线接入点。
    pub fn bind_core(
        &mut self,
        net: NetId,
        core_area: Area,
        core_at: Cell,
        by: PlayerId,
        acl: &Acl,
        points: &[AccessPoint],
    ) -> Result<(), TerminalError> {
        if !acl.perm(by).has(Perm::VIEW) {
            return Err(TerminalError::Permission);
        }
        if !covered(points, net, core_area, core_at) {
            return Err(TerminalError::CoreOffline);
        }
        self.pocket.bind(net, by);
        self.core_anchor = Some((core_area, core_at));
        Ok(())
    }

    /// 单调升级档位（不允许通过升级接口降档）。
    pub fn upgrade_tier(&mut self, next: TerminalTier) {
        if next > self.tier {
            self.tier = next;
        }
    }

    /// 按当前规则将终端电池充满。
    pub fn recharge(&mut self, rules: WirelessRules) {
        self.pocket.battery = rules.terminal_battery_full;
    }

    /// 校验绑定、权限、距离/维度档位、核心常驻状态并计算本次链路耗电。
    pub fn check_access(
        &self,
        ctx: &TerminalCtx<'_>,
        need: Perm,
    ) -> Result<LinkAccess, TerminalError> {
        let (net, by) = self.pocket.bound().ok_or(TerminalError::Unbound)?;
        let (core_area, core_at) = self.core_anchor.ok_or(TerminalError::Unbound)?;
        if !ctx.acl.shared(by, ctx.holder).has(need) {
            return Err(TerminalError::Permission);
        }
        let spec = ctx.rules.terminal(self.tier);
        if ctx.area == core_area {
            let max_r = spec.max_radius;
            let in_range = ctx.points.iter().any(|p| {
                p.online
                    && p.net == net
                    && p.area == ctx.area
                    && mw_coord::dist_sq(ctx.pos, p.at) <= p.radius().min(max_r).pow(2)
            });
            if !in_range {
                return Err(TerminalError::OutOfRange);
            }
            return Ok(LinkAccess {
                net,
                cross_dim: false,
                via_relay: false,
                loss_bps: 0,
                op_cost: spec.op_cost,
            });
        }
        if !spec.allow_cross_dim {
            return Err(TerminalError::CrossDimLocked);
        }
        if !ctx.residency.is_loaded(core_area, cell_chunk(core_at)) {
            return Err(TerminalError::CoreUnloaded);
        }
        if !covered(ctx.points, net, core_area, core_at) {
            return Err(TerminalError::CoreOffline);
        }
        let (via_relay, loss_bps) =
            match covered_with_relay(ctx.points, ctx.relays, net, ctx.area, ctx.pos, ctx.holder) {
                Some(cov) if cov.via_relay => (true, cov.loss_bps),
                _ => (false, spec.cross_dim_loss_bps),
            };
        let mult = u128::from(BPS_SCALE) + u128::from(loss_bps.min(BPS_SCALE));
        let op_cost = (u128::from(spec.op_cost) * mult)
            .div_ceil(u128::from(BPS_SCALE))
            .min(u128::from(u32::MAX)) as u32;
        Ok(LinkAccess {
            net,
            cross_dim: true,
            via_relay,
            loss_bps,
            op_cost,
        })
    }

    fn prepare(
        &self,
        op: u64,
        fp: u64,
        need: Perm,
        ctx: &TerminalCtx<'_>,
    ) -> Result<(LinkAccess, Gate), TerminalError> {
        let access = self.check_access(ctx, need)?;
        match self.pocket.replay_lookup(op, fp) {
            Some(Ok(result)) => Ok((access, Gate::Replay(result))),
            Some(Err(())) => Err(TerminalError::Mismatch),
            None if self.pocket.battery < access.op_cost => Err(TerminalError::Battery),
            None => Ok((access, Gate::Proceed)),
        }
    }

    /// 打开远程终端界面。
    pub fn open(&mut self, ctx: &TerminalCtx<'_>) -> Result<LinkAccess, TerminalError> {
        let access = self.check_access(ctx, Perm::VIEW)?;
        let cost = ctx.rules.terminal_open_cost;
        if self.pocket.battery < cost {
            return Err(TerminalError::Battery);
        }
        self.pocket.battery -= cost;
        Ok(access)
    }

    /// 远程查询某种资源数量（与 `op` 绑定去重）。
    pub fn query(
        &mut self,
        op: u64,
        fp: u64,
        ctx: &TerminalCtx<'_>,
        stock: &dyn Stock,
        medium: Medium,
        key: Key,
    ) -> Result<u64, TerminalError> {
        let (access, gate) = self.prepare(op, fp, Perm::VIEW, ctx)?;
        if let Gate::Replay(res) = gate {
            return Ok(res);
        }
        let qty = stock.total(medium, key);
        self.pocket.replay_record(op, fp, qty, access.op_cost);
        Ok(qty)
    }

    /// 远程存入资源。
    #[allow(clippy::too_many_arguments)]
    pub fn put(
        &mut self,
        op: u64,
        fp: u64,
        ctx: &TerminalCtx<'_>,
        stock: &mut dyn Stock,
        medium: Medium,
        key: Key,
        amount: u64,
    ) -> Result<u64, TerminalError> {
        let (access, gate) = self.prepare(op, fp, Perm::INSERT, ctx)?;
        if let Gate::Replay(res) = gate {
            return Ok(res);
        }
        let dep = stock.insert(medium, key, amount);
        if let (0, Some(r)) = (dep.stored, dep.reason) {
            if amount > 0 {
                return Err(TerminalError::Refused(r));
            }
        }
        self.pocket
            .replay_record(op, fp, dep.stored, access.op_cost);
        Ok(dep.stored)
    }

    /// 远程取出资源。
    #[allow(clippy::too_many_arguments)]
    pub fn take(
        &mut self,
        op: u64,
        fp: u64,
        ctx: &TerminalCtx<'_>,
        stock: &mut dyn Stock,
        medium: Medium,
        key: Key,
        amount: u64,
    ) -> Result<u64, TerminalError> {
        let (access, gate) = self.prepare(op, fp, Perm::EXTRACT, ctx)?;
        if let Gate::Replay(res) = gate {
            return Ok(res);
        }
        let have = stock.total(medium, key);
        if have == 0 && amount > 0 {
            return Err(TerminalError::Short { have });
        }
        let got = stock.extract(medium, key, amount);
        self.pocket.replay_record(op, fp, got, access.op_cost);
        Ok(got)
    }

    /// 远程向主库网制作引擎下达自动合成订单；失败不扣电也不留脏记录。
    #[allow(clippy::too_many_arguments)]
    pub fn submit_order(
        &mut self,
        op: u64,
        fp: u64,
        ctx: &TerminalCtx<'_>,
        engine: &mut Engine,
        stock: &mut dyn Stock,
        requests: &[Request],
        chooser: &dyn Chooser,
        processor: Processor,
    ) -> Result<JobId, TerminalError> {
        self.submit_order_with_engine_op(
            op, op, fp, ctx, engine, stock, requests, chooser, processor,
        )
        .map(|(id, _)| id)
    }

    /// 同 [`Self::submit_order`]，但允许使用独立的引擎操作编号避免多终端编号冲突。
    /// 返回 `(任务编号, 是否为首次执行)`。
    #[allow(clippy::too_many_arguments)]
    pub fn submit_order_with_engine_op(
        &mut self,
        op: u64,
        engine_op: u64,
        fp: u64,
        ctx: &TerminalCtx<'_>,
        engine: &mut Engine,
        stock: &mut dyn Stock,
        requests: &[Request],
        chooser: &dyn Chooser,
        processor: Processor,
    ) -> Result<(JobId, bool), TerminalError> {
        let (access, gate) = self.prepare(op, fp, Perm::CRAFT, ctx)?;
        if let Gate::Replay(id) = gate {
            return Ok((id, false));
        }
        let id = engine
            .submit(engine_op, stock, requests, chooser, processor)
            .map_err(TerminalError::Order)?;
        self.pocket.replay_record(op, fp, id, access.op_cost);
        Ok((id, true))
    }
}
