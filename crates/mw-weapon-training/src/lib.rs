//! 独立训练局按游戏时刻处理观察点名、炮手确认、逐口放行和翻牌记账。
//!
//! 场景提供目标、目视和出口条件，演练不依赖图形、载具或工厂。
//! 控制令牌与请求号只在同一局内使用，调用方负责隔离各局。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::VecDeque;

pub mod assembly;
/// 潮汐港的分步练习。
pub mod drill;
mod firing;
pub mod mount;
pub mod sight;
mod types;

pub use types::*;

/// 一发从出膛到判靶的游戏拍数。
pub const FLIGHT_TICKS: u64 = 2;
/// 同一出口两次发射之间的最少游戏拍数。
pub const COOLDOWN_TICKS: u64 = 2;
/// 目视记录自观测时刻起持续的拍数，达到此年龄即失效。
pub const SIGHT_TICKS: u64 = 3;

/// 当前占席凭据。每次重新接管都取得新的一代。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seat {
    role: Role,
    generation: u64,
}

impl Seat {
    /// 供演练记录区分同一席位的多次接管。
    pub fn generation(self) -> u64 {
        self.generation
    }

    /// 此凭据所属的职责。
    pub fn role(self) -> Role {
        self.role
    }
}

/// 观察员点名所用的一次目视记录。新的观测会替换它。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    revision: u64,
    cell: Cell,
    at: u64,
}

impl Mark {
    /// 目视时的靶格和时刻，失去视野后不会跟随实际靶位移动。
    pub fn sighting(self) -> (Cell, u64) {
        (self.cell, self.at)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Outlet {
    gate: Gate,
    loaded: bool,
    rack: u32,
    ready_at: u64,
}

impl Outlet {
    fn new(rounds: u16) -> Self {
        Self {
            gate: Gate::Open,
            loaded: rounds > 0,
            rack: u32::from(rounds.saturating_sub(1)),
            ready_at: 0,
        }
    }

    fn total(&self) -> u32 {
        self.rack + u32::from(self.loaded)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Flight {
    gunner: Seat,
    request: u64,
    side: Side,
    cell: Cell,
    at: u64,
}

/// 一局独立的翻牌训练。所有时刻均由场景显式推进。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Training {
    device: Device,
    now: u64,
    revision: u64,
    observer: Option<Seat>,
    gunner: Option<Seat>,
    last_request: u64,
    last_seen: Option<Mark>,
    visible: bool,
    direct: Option<Cell>,
    target: Option<Cell>,
    outlets: [Outlet; 2],
    chest: u32,
    fired: u32,
    flipped: u32,
    flights: VecDeque<Flight>,
}

impl Training {
    /// 每个实际出口分得相同的初始弹量，有弹则预装一发。箱内的弹另计。
    pub fn new(device: Device, per_outlet: u16, chest: u16) -> Self {
        let right = if device == Device::Twin {
            per_outlet
        } else {
            0
        };
        Self {
            device,
            now: 0,
            revision: 0,
            observer: None,
            gunner: None,
            last_request: 0,
            last_seen: None,
            visible: false,
            direct: None,
            target: None,
            outlets: [Outlet::new(per_outlet), Outlet::new(right)],
            chest: u32::from(chest),
            fired: 0,
            flipped: 0,
            flights: VecDeque::new(),
        }
    }

    /// 本局使用的训练器材。
    pub fn device(&self) -> Device {
        self.device
    }

    /// 当前游戏时刻。
    pub fn now(&self) -> u64 {
        self.now
    }

    fn next_revision(&mut self) -> u64 {
        self.revision = self.revision.checked_add(1).expect("本局代次耗尽");
        self.revision
    }

    /// 接管指定席位并撤销该席旧输入。另一席与空中的弹不受影响。
    pub fn take_seat(&mut self, role: Role) -> Seat {
        let seat = Seat {
            role,
            generation: self.next_revision(),
        };
        self.replace_seat(role, Some(seat));
        seat
    }

    /// 离席或断线。旧凭据的迟到通知不会撤销后来者。
    pub fn leave(&mut self, seat: Seat) -> bool {
        if self.gunner != Some(seat) && self.observer != Some(seat) {
            return false;
        }
        self.replace_seat(seat.role, None);
        true
    }

    fn replace_seat(&mut self, role: Role, seat: Option<Seat>) {
        match role {
            Role::Observer => {
                self.observer = seat;
                self.last_seen = None;
                self.visible = false;
            }
            Role::Gunner => {
                self.gunner = seat;
                self.last_request = 0;
                self.direct = None;
            }
        }
    }

    /// 场景更新当前观察员的目视。遮挡时传入 `None`，只保留旧方位与年龄。
    pub fn observe(&mut self, cell: Option<Cell>) {
        if self.observer.is_none() {
            return;
        }
        self.visible = cell.is_some();
        if let Some(cell) = cell {
            self.last_seen = Some(Mark {
                revision: self.next_revision(),
                cell,
                at: self.now,
            });
        }
    }

    /// 最后一次目视的靶格与年龄。已失效的记录也可用于显示。
    pub fn last_seen(&self) -> Option<(Cell, u64)> {
        self.last_seen.map(|mark| (mark.cell, self.now - mark.at))
    }

    fn current_mark(&self) -> Option<Mark> {
        self.last_seen
            .filter(|mark| self.visible && self.now - mark.at < SIGHT_TICKS)
    }

    /// 由在席观察员点名当前目视格。点名本身不会放行。
    pub fn designate(&self, observer: Seat) -> Result<Mark, Reject> {
        if self.observer != Some(observer) {
            return Err(Reject::Unauthorized);
        }
        self.current_mark().ok_or(Reject::NoSight)
    }

    /// 场景更新当前炮手的直接瞄准格，失去目视时传入 `None`。
    pub fn aim_at(&mut self, cell: Option<Cell>) {
        if self.gunner.is_some() {
            self.direct = cell;
        }
    }

    /// 同代共用从 1 起递增的请求号。受阻、空仓等已处理的确认也消耗编号。
    fn accept(&mut self, gunner: Seat, request: u64) -> Result<(), Reject> {
        if self.gunner != Some(gunner) {
            return Err(Reject::Unauthorized);
        }
        if request <= self.last_request {
            return Err(Reject::StaleRequest);
        }
        self.last_request = request;
        Ok(())
    }
}
