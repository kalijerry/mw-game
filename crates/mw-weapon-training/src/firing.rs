//! 先判断整次请求，再逐口提交。翻牌只在游戏时间推进至到达时刻时处理。

use crate::{
    Aim, Cell, Device, Flight, Gate, Impact, Ledger, Outcome, Outlet, Policy, Reject, Seat, Select,
    Side, Supply, Training, COOLDOWN_TICKS, FLIGHT_TICKS,
};

const SIDES: [Side; 2] = [Side::Left, Side::Right];

impl Outlet {
    fn check(&self, now: u64) -> Outcome {
        match self.gate {
            Gate::Blocked(cell) => Outcome::Blocked(cell),
            Gate::Forbidden => Outcome::Forbidden,
            Gate::Open if !self.loaded && self.rack == 0 => Outcome::Empty,
            Gate::Open if !self.loaded => Outcome::Unloaded,
            Gate::Open if now < self.ready_at => Outcome::Cooling,
            Gate::Open => Outcome::Fired,
        }
    }
}

impl Training {
    /// 场景改变实际靶位，自此刻起影响后续到达的弹。不会刷新任何观测。
    pub fn set_target(&mut self, cell: Option<Cell>) {
        self.target = cell;
    }

    fn has_outlet(&self, side: Side) -> bool {
        side == Side::Left || self.device == Device::Twin
    }

    /// 场景更新指定出口的放行条件。移除遮挡不会重新执行之前的请求。
    pub fn set_gate(&mut self, side: Side, gate: Gate) {
        if self.has_outlet(side) {
            self.outlets[side.index()].gate = gate;
        }
    }

    /// 指定出口是否已装填。不存在的出口始终返回 `false`。
    pub fn loaded(&self, side: Side) -> bool {
        self.outlets[side.index()].loaded
    }

    /// 从本口备架或手提箱转移一发到空膛。手填和确认共用同一串请求号。
    pub fn load(
        &mut self,
        gunner: Seat,
        request: u64,
        side: Side,
        supply: Supply,
    ) -> Result<(), Reject> {
        self.accept(gunner, request)?;
        if !self.has_outlet(side) {
            return Err(Reject::NoOutlet);
        }
        let outlet = &mut self.outlets[side.index()];
        if outlet.loaded {
            return Err(Reject::AlreadyLoaded);
        }
        let stock = match supply {
            Supply::Rack => &mut outlet.rack,
            Supply::Box => &mut self.chest,
        };
        *stock = stock.checked_sub(1).ok_or(Reject::NoSupply)?;
        outlet.loaded = true;
        Ok(())
    }

    /// 炮手只确认一次。返回顺序为左、右，未放行的出口不产生待发队列。
    /// 本代编号从 1 起递增，即使因遮挡拒发也要用新号重新确认。
    pub fn fire(
        &mut self,
        gunner: Seat,
        request: u64,
        aim: Aim,
        select: Select,
        policy: Policy,
    ) -> Result<[Outcome; 2], Reject> {
        self.accept(gunner, request)?;
        if select == Select::Right && !self.has_outlet(Side::Right) {
            return Err(Reject::NoOutlet);
        }
        let cell = match aim {
            Aim::Direct => self.direct,
            Aim::Marked(mark) => self.current_mark().filter(|m| *m == mark).map(|m| m.cell),
        };
        let mut result = SIDES.map(|side| {
            let skip = matches!(
                (side, select),
                (Side::Left, Select::Right) | (Side::Right, Select::Left)
            );
            if skip || !self.has_outlet(side) {
                Outcome::Skipped
            } else if cell.is_none() {
                Outcome::LostSight
            } else {
                self.outlets[side.index()].check(self.now)
            }
        });
        if policy == Policy::Together
            && result
                .iter()
                .any(|outcome| !matches!(outcome, Outcome::Fired | Outcome::Skipped))
        {
            for outcome in &mut result {
                if *outcome == Outcome::Fired {
                    *outcome = Outcome::Waiting;
                }
            }
        }
        if let Some(cell) = cell.filter(|_| result.contains(&Outcome::Fired)) {
            self.launch(gunner, request, cell, result)?;
        }
        Ok(result)
    }

    fn launch(
        &mut self,
        gunner: Seat,
        request: u64,
        cell: Cell,
        result: [Outcome; 2],
    ) -> Result<(), Reject> {
        let at = self
            .now
            .checked_add(FLIGHT_TICKS)
            .ok_or(Reject::TimeOverflow)?;
        let ready_at = self
            .now
            .checked_add(COOLDOWN_TICKS)
            .ok_or(Reject::TimeOverflow)?;
        for side in SIDES {
            if result[side.index()] == Outcome::Fired {
                let outlet = &mut self.outlets[side.index()];
                outlet.loaded = false;
                outlet.ready_at = ready_at;
                self.fired += 1;
                self.flights.push_back(Flight {
                    gunner,
                    request,
                    side,
                    cell,
                    at,
                });
            }
        }
        Ok(())
    }

    /// 推进到指定游戏时刻，依实际到达顺序返回本次判靶。停在同一拍不会重记。
    /// 要在中途移动靶船，先推进至变更时刻，再调用 [Self::set_target]。
    pub fn advance_to(&mut self, tick: u64) -> Result<Vec<Impact>, Reject> {
        if tick < self.now {
            return Err(Reject::TimeReversed);
        }
        self.now = tick;
        let mut impacts = Vec::new();
        // 所有弹飞行拍数一致，出膛顺序就是到达顺序。
        while let Some(flight) = self.flights.front().filter(|flight| flight.at <= tick) {
            let flipped = self.target == Some(flight.cell);
            self.flipped += u32::from(flipped);
            impacts.push(Impact {
                gunner: flight.gunner,
                request: flight.request,
                side: flight.side,
                at: flight.at,
                flipped,
            });
            self.flights.pop_front();
        }
        Ok(impacts)
    }

    /// 查当前数量。初始库存最多三份 u16，累积发射和命中均以该库存为上限。
    pub fn ledger(&self) -> Ledger {
        Ledger {
            left: self.outlets[0].total(),
            right: self.outlets[1].total(),
            chest: self.chest,
            fired: self.fired,
            flying: self.flights.len() as u32,
            flipped: self.flipped,
        }
    }
}
