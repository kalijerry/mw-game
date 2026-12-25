//! 泵站控制台：排水复通工程单、共享支路配电取舍、货梯工程单、滤材持续服务与整城通关判定。
//!
//! 供电每游戏秒读一次，断电或余量被抢占时水位停在原处；排出端满罐时不继续耗能也不提前开门。

use crate::{codec, pump_ops};
use mw_expedition::map::{offset, passage, LAMP_ON, POWER_PROBE, PUMP, PUMP_AT};
use mw_expedition::orders::OrderState;
use mw_expedition::power::DrainageAccount;
use mw_expedition::report::{BatchEvent, BatchEventKind, ReportLog, StopReason};
use mw_expedition::rules::{DRAINAGE, DRY_ML, FLOODED_ML, FREIGHT_LIFT};
use mw_expedition::service::FilterService;
use mw_expedition::victory::{VictoryInputs, VictoryState};
use mw_runtime::sites::world_link::Outbox;
use mw_runtime::sites::{next_second, Site};
use std::num::NonZeroU64;

pub use crate::pump_view::PumpView;

/// 站点系统与存档域标识。
pub const PUMP_ID: &str = PUMP;

/// 泵站现在处于哪一步。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PumpState {
    /// 备件还没交齐。
    Broken,
    /// 修好了，路上没电。
    NoPower,
    /// 正在抽水。
    Pumping,
    /// 水位到了开通线，正在清水闸。
    Opening,
    /// 检修道已开通。
    Open,
}

/// 泵站状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pump {
    pub(crate) drainage_order: OrderState,
    pub(crate) lift_order: OrderState,
    pub(crate) drainage: DrainageAccount,
    pub(crate) open: bool,
    pub(crate) lighting_confirmed: bool,
    pub(crate) service: FilterService,
    pub(crate) victory: VictoryState,
    pub(crate) report: ReportLog,
    pub(crate) last_ms: u64,
    pub(crate) outbox: Outbox,
}

impl Pump {
    pub(crate) fn state(&self) -> PumpState {
        match () {
            () if self.open => PumpState::Open,
            () if !self.drainage_order.complete() => PumpState::Broken,
            () if self.drainage.water_ml <= DRY_ML => PumpState::Opening,
            () if self.drainage.grid_powered => PumpState::Pumping,
            () => PumpState::NoPower,
        }
    }

    pub(crate) fn compute_stop_reason(&self) -> StopReason {
        if self.open {
            if self.service.out_of_filter() {
                StopReason::OutOfFilter
            } else {
                StopReason::None
            }
        } else if !self.drainage_order.complete() {
            StopReason::MissingParts
        } else if !self.drainage.grid_powered {
            StopReason::NoPower
        } else if self.drainage.tank_full() {
            StopReason::TankFull
        } else if self.drainage.water_ml > DRY_ML && !self.drainage.allocation().pump_on {
            StopReason::PowerShortage
        } else {
            StopReason::None
        }
    }

    pub(crate) fn refresh_stop(&mut self) {
        let reason = self.compute_stop_reason();
        self.report.set_stop(reason, self.last_ms);
    }

    pub(crate) fn check_victory(&mut self) {
        let inputs = VictoryInputs {
            lighting_done: self.lighting_confirmed,
            drainage_done: self.drainage_order.complete() && self.open,
            lift_done: self.lift_order.complete(),
            stable_service_cycles: self.service.stable_cycles(),
        };
        if self.victory.check(inputs, self.last_ms) {
            self.report.push(BatchEvent {
                at_ms: self.last_ms,
                kind: BatchEventKind::VictoryReached,
                actor: 0,
                qty: self.service.stable_cycles(),
                reason: StopReason::None,
            });
        }
    }

    /// 读回来的第一格是供电灯，其余是检修道。
    pub(crate) fn answer(&mut self, args: &[&str]) -> Result<(), String> {
        let (offsets, names) = self.outbox.take_read(args)?;
        let powered = names.first().is_some_and(|n| n == LAMP_ON);
        self.drainage.grid_powered = powered;
        if powered {
            self.lighting_confirmed = true;
        }
        self.refresh_stop();
        if self.drainage.water_ml > DRY_ML {
            return Ok(());
        }
        let cells = passage();
        let gate = || offsets.iter().zip(&names).skip(1).zip(&cells);
        self.open = gate().all(|((_, name), _)| name == "base:air");
        for ((o, name), (_, expected)) in gate() {
            if name == expected {
                self.outbox.write(*o, "base:air", Some(expected))?;
            }
        }
        if self.open {
            self.refresh_stop();
            self.check_victory();
        }
        Ok(())
    }
}

impl Site for Pump {
    const ID: &'static str = PUMP_ID;
    type View = PumpView;

    fn place(_: &[&str]) -> Result<Self, String> {
        let mut report = ReportLog::new();
        report.set_stop(StopReason::MissingParts, 0);
        Ok(Self {
            drainage_order: OrderState::new(&DRAINAGE),
            lift_order: OrderState::new(&FREIGHT_LIFT),
            drainage: DrainageAccount::default(),
            open: false,
            lighting_confirmed: false,
            service: FilterService::new(),
            victory: VictoryState::new(),
            report,
            last_ms: 0,
            outbox: Outbox::default(),
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        self.edit_by(None, op, args)
    }

    fn edit_by(&mut self, player: Option<u64>, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        pump_ops::handle(self, player.unwrap_or(0), op, args)
    }

    fn delay_ms(&self, now: u64) -> Option<NonZeroU64> {
        (self.drainage_order.complete() && !self.open)
            .then(|| next_second(now))
            .flatten()
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        self.last_ms = self.last_ms.max(to);
        if !self.drainage_order.complete() || self.open {
            return false;
        }
        let before = self.drainage.water_ml;
        let ms = to.saturating_sub(from);
        if ms > 0 {
            self.drainage.step_ms(ms);
        }
        self.refresh_stop();
        let asked = self.outbox.pending().is_empty() && {
            let cells = std::iter::once(POWER_PROBE)
                .chain(passage().into_iter().map(|c| c.0))
                .map(|c| offset(PUMP_AT, c))
                .collect();
            self.outbox.read(cells).is_ok()
        };
        asked || before != self.drainage.water_ml
    }

    fn view(&self) -> PumpView {
        PumpView::from_pump(self)
    }

    fn encode(&self) -> Vec<u8> {
        let mut out = vec![u8::from(self.drainage.grid_powered), u8::from(self.open)];
        codec::put_u64(&mut out, self.drainage.water_ml);
        codec::put_ledger(&mut out, self.drainage_order.ledger());
        self.outbox.encode_into(&mut out);
        pump_ops::encode_ext(self, &mut out);
        out
    }

    fn decode(mut bytes: &[u8]) -> Result<Self, String> {
        let b = &mut bytes;
        let powered = codec::flag(b)?;
        let open = codec::flag(b)?;
        let water_ml = codec::u64_le(b)?;
        if !(DRY_ML..=FLOODED_ML).contains(&water_ml) {
            return Err("水位超出范围".into());
        }
        let base = codec::ledger(b, &DRAINAGE)?;
        let outbox = Outbox::decode_from(b)?;
        let mut pump = Self {
            drainage_order: OrderState::from_ledger(base.clone()),
            lift_order: OrderState::new(&FREIGHT_LIFT),
            drainage: DrainageAccount {
                water_ml,
                grid_powered: powered,
                ..DrainageAccount::default()
            },
            open,
            lighting_confirmed: powered,
            service: FilterService::new(),
            victory: VictoryState::new(),
            report: ReportLog::new(),
            last_ms: 0,
            outbox,
        };
        if !b.is_empty() {
            pump_ops::decode_ext(&mut pump, base, b)?;
        }
        Ok(pump)
    }
}
