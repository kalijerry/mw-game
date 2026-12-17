//! One finite production line. The caller supplies elapsed game milliseconds
//! and the five live connections. Neither rendering nor wall time enters here.
#![forbid(unsafe_code)]

use mw_core::Recipe;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::VecDeque;

mod checkpoint;

const GEAR: Recipe = Recipe {
    press_batch_ms: 10_000,
    transport_ms: 15_000,
    assembly_batch_ms: 12_000,
};
const BATCH: u32 = 100;
const INITIAL_RAW: u32 = 20_000;
const RAW_CAPACITY: u32 = 30_000;
const CAPACITY: u32 = 10_000;
const QUEUE_BATCHES: usize = 32;
const MAX_ORDERS: usize = 256;
// Keep the clock and projected finish times exact in a browser, including
// the worst-case serial processing of every batch in the bounded order book.
const CLOCK_LIMIT: u64 = 9_000_000_000_000_000;

const PRESS: u32 = 1;
const ASSEMBLY: u32 = 2;
const PIPE: u32 = 4;
const OUTPUT: u32 = 8;
const WAREHOUSE: u32 = 16;
const ALL: u32 = PRESS | ASSEMBLY | PIPE | OUTPUT | WAREHOUSE;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ticket {
    units: u32,
    reserved: u32,
    started: u32,
    delivered: u32,
    // Batches that were already in process at cancellation go to public stock.
    surplus: u32,
    cancelled: bool,
    completed_at: Option<u64>,
}

impl Ticket {
    fn needs_material(&self) -> bool {
        !self.cancelled && self.started == 0 && self.reserved == 0
    }
}

// Within the line a batch is uniquely owned by a single stage. Orders are
// never renumbered. The external id is the zero-based ticket index plus one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Work {
    ticket: usize,
    progress: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: u32,
    now_ms: u64,
    links: u32,
    supplied: u32,
    raw: u32,
    stock: u32,
    collected: u32,
    orders: Vec<Ticket>,
    press: Option<Work>,
    transit: VecDeque<Work>,
    waiting: VecDeque<usize>,
    assembly: Option<Work>,
}

/// The private state can only be deserialized through validated restoration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Factory(State);

impl Default for Factory {
    fn default() -> Self {
        Self(State {
            version: 1,
            now_ms: 0,
            links: ALL,
            supplied: INITIAL_RAW,
            raw: INITIAL_RAW,
            stock: 0,
            collected: 0,
            orders: Vec::new(),
            press: None,
            transit: VecDeque::new(),
            waiting: VecDeque::new(),
            assembly: None,
        })
    }
}

impl Factory {
    /// Every successful call commits in sequence. A rejected command is atomic.
    /// `links` replaces all five flags in one transaction. `collect 0` takes all.
    pub fn command(&mut self, action: &str, value: u32) -> Result<(), String> {
        if action == "advance" {
            self.0.advance(value, true)?;
        } else {
            self.0.apply(action, value, BATCH)?;
            self.0.reserve();
            self.0.settle(BATCH, true);
        }
        debug_assert!(self.0.valid());
        Ok(())
    }

    /// Advance to a boundary, finish the work due there, apply the commands
    /// in the supplied sequence and only then allocate new batches. A failed
    /// group rolls back the entire transaction including the elapsed time.
    pub fn command_group(&mut self, delta_ms: u32, commands: &[(&str, u32)]) -> Result<(), String> {
        let mut next = self.0.clone();
        next.advance(delta_ms, false)?;
        for &(action, value) in commands {
            next.apply(action, value, BATCH)?;
        }
        next.reserve();
        next.settle(BATCH, true);
        debug_assert!(next.valid());
        self.0 = next;
        Ok(())
    }

    /// Project all orders once on an isolated copy with unchanged connections
    /// and no future external inputs. Prediction can never deliver real stock.
    pub fn view(&self) -> Value {
        let s = &self.0;
        let mut forecast = s.clone();
        while let Some(dt) = forecast.next_delta() {
            forecast.step(dt, true);
        }
        let stall = forecast.stall();
        let available = s.available();
        // When several tickets are waiting, assign the unreserved balance
        // hypothetically in FIFO order so the same spare pieces are not
        // subtracted twice when explaining the shortage.
        let mut free = available;
        let mut blocked = None;
        let orders: Vec<_> = s
            .orders
            .iter()
            .enumerate()
            .map(|(index, ticket)| {
                let eta = forecast.orders[index].completed_at;
                let shortage = if ticket.needs_material() {
                    let missing = ticket.units.saturating_sub(free);
                    free = free.saturating_sub(ticket.units);
                    missing
                } else {
                    0
                };
                let reason = if ticket.cancelled || eta.is_some() {
                    None
                } else if ticket.needs_material() {
                    Some("raw_shortage")
                } else {
                    stall
                };
                let status = if ticket.cancelled {
                    "cancelled"
                } else if ticket.completed_at.is_some() {
                    "complete"
                } else if reason.is_some() {
                    "blocked"
                } else if ticket.started > 0 {
                    "running"
                } else {
                    "queued"
                };
                blocked = blocked.or(reason);
                json!({
                    "id": index+1, "units": ticket.units,
                    "delivered": ticket.delivered, "reserved": ticket.reserved,
                    "shortage": shortage, "status": status, "eta_ms": eta,
                    "blocked_reason": reason,
                })
            })
            .collect();
        json!({
            "now_ms": s.now_ms, "links": s.links, "batch_units": BATCH,
            "raw": s.raw, "raw_capacity": RAW_CAPACITY, "reserved": s.raw-available,
            "available": available, "stock": s.stock, "capacity": CAPACITY,
            "collected": s.collected, "delivered": s.collected + s.stock,
            "pressing": u32::from(s.press.is_some()) * BATCH,
            "press_progress_ms": s.press.map_or(0, |work| work.progress),
            "assembling": u32::from(s.assembly.is_some()) * BATCH,
            "assembly_progress_ms": s.assembly.map_or(0, |work| work.progress),
            "in_transit": s.transit.len() as u32 * BATCH,
            "transit_progress_ms": s.transit.iter().map(|w|w.progress).collect::<Vec<_>>(),
            "waiting": s.waiting.len() as u32 * BATCH,
            "blocked_reason": blocked.or(stall), "orders": orders,
        })
    }
}

impl State {
    fn connected(&self, mask: u32) -> bool {
        self.links & mask == mask
    }

    fn available(&self) -> u32 {
        self.raw - self.orders.iter().map(|o| o.reserved).sum::<u32>()
    }

    fn advance(&mut self, delta_ms: u32, start_at_end: bool) -> Result<(), String> {
        let end = self.now_ms + u64::from(delta_ms);
        if end > CLOCK_LIMIT {
            return Err("游戏时钟已达上限".into());
        }
        while self.now_ms < end {
            let remaining = end - self.now_ms;
            let dt = self.next_delta().map_or(remaining, |d| d.min(remaining));
            self.step(dt, dt < remaining || start_at_end);
        }
        Ok(())
    }

    fn apply(&mut self, action: &str, value: u32, batch: u32) -> Result<(), String> {
        match action {
            "links" if value <= ALL => self.links = value,
            "order" => {
                if value == 0 || value > RAW_CAPACITY || value % batch != 0 {
                    return Err("订单数量须为整批，且不能超过原料仓容量".into());
                }
                if self.orders.len() >= MAX_ORDERS {
                    return Err("本次试玩的订单记录已满".into());
                }
                self.orders.push(Ticket {
                    units: value,
                    reserved: 0,
                    started: 0,
                    delivered: 0,
                    surplus: 0,
                    cancelled: false,
                    completed_at: None,
                });
            }
            "cancel" => {
                let ticket = value
                    .checked_sub(1)
                    .and_then(|i| self.orders.get_mut(i as usize))
                    .ok_or("找不到订单")?;
                if ticket.completed_at.is_none() {
                    ticket.cancelled = true;
                    ticket.reserved = 0;
                }
            }
            "collect" | "supply" if !self.connected(WAREHOUSE) => return Err("请先放置仓库".into()),
            "collect" => {
                let count = if value == 0 { self.stock } else { value };
                if count > self.stock {
                    return Err("成品库存不足".into());
                }
                self.stock -= count;
                self.collected += count;
            }
            "supply" => {
                if value == 0 || value > RAW_CAPACITY - self.raw {
                    return Err("补料数量须为正且不能超过原料仓剩余容量".into());
                }
                self.supplied += value;
                self.raw += value;
            }
            _ => return Err("无效的生产指令".into()),
        }
        Ok(())
    }

    fn reserve(&mut self) {
        let mut free = self.available();
        // Strict order, whole reservations only. No later job can steal
        // the last units while the head of the queue waits for a delivery.
        for ticket in self.orders.iter_mut().filter(|o| o.needs_material()) {
            if ticket.units > free {
                break;
            }
            ticket.reserved = ticket.units;
            free -= ticket.units;
        }
    }

    fn next_delta(&self) -> Option<u64> {
        let remaining = |job: Option<Work>, duration, mask| {
            job.filter(|w| self.connected(mask) && w.progress < duration)
                .map(|w| duration - w.progress)
        };
        [
            remaining(self.press, GEAR.press_batch_ms, PRESS),
            remaining(self.transit.front().copied(), GEAR.transport_ms, PIPE),
            remaining(self.assembly, GEAR.assembly_batch_ms, ASSEMBLY),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn step(&mut self, dt: u64, start: bool) {
        self.now_ms += dt;
        if self.connected(PRESS) {
            if let Some(w) = &mut self.press {
                w.progress = (w.progress + dt).min(GEAR.press_batch_ms);
            }
        }
        if self.connected(PIPE) {
            for w in &mut self.transit {
                w.progress += dt;
            }
        }
        if self.connected(ASSEMBLY) {
            if let Some(w) = &mut self.assembly {
                w.progress = (w.progress + dt).min(GEAR.assembly_batch_ms);
            }
        }
        self.settle(BATCH, start);
    }

    // Move each owned batch downstream at most once. A full or disconnected
    // destination leaves the completed batch at its current machine.
    fn settle(&mut self, batch: u32, start: bool) {
        if self
            .assembly
            .is_some_and(|w| w.progress == GEAR.assembly_batch_ms)
            && self.connected(WAREHOUSE | OUTPUT)
            && CAPACITY - self.stock >= batch
        {
            let w = self.assembly.take().unwrap();
            let ticket = &mut self.orders[w.ticket];
            self.stock += batch;
            if ticket.cancelled {
                ticket.surplus += batch;
            } else {
                ticket.delivered += batch;
                if ticket.delivered == ticket.units {
                    ticket.completed_at = Some(self.now_ms);
                }
            }
        }
        while self
            .transit
            .front()
            .is_some_and(|w| w.progress == GEAR.transport_ms)
        {
            self.waiting
                .push_back(self.transit.pop_front().unwrap().ticket);
        }
        if start && self.assembly.is_none() && self.connected(ASSEMBLY) {
            self.assembly = self.waiting.pop_front().map(|ticket| Work {
                ticket,
                progress: 0,
            });
        }
        if self
            .press
            .is_some_and(|w| w.progress == GEAR.press_batch_ms)
            && self.connected(PIPE)
            && self.waiting.len() + self.transit.len() < QUEUE_BATCHES
        {
            let w = self.press.take().unwrap();
            self.transit.push_back(Work {
                ticket: w.ticket,
                progress: 0,
            });
        }
        if start && self.press.is_none() && self.connected(PRESS | WAREHOUSE) {
            if let Some(ticket) = self.orders.iter().position(|o| o.reserved > 0) {
                let order = &mut self.orders[ticket];
                order.reserved -= batch;
                order.started += batch;
                self.raw -= batch;
                self.press = Some(Work {
                    ticket,
                    progress: 0,
                });
            }
        }
    }

    // Called only when no more internal events can occur. Explain the first
    // downstream obstruction, even for a cancelled batch still in flight.
    fn stall(&self) -> Option<&'static str> {
        if let Some(w) = self.assembly {
            if w.progress < GEAR.assembly_batch_ms {
                return Some("assembly_power_off");
            }
            if !self.connected(WAREHOUSE) {
                return Some("warehouse_missing");
            }
            if !self.connected(OUTPUT) {
                return Some("output_broken");
            }
            return Some("warehouse_full");
        }
        if !self.waiting.is_empty() {
            return Some("assembly_power_off");
        }
        if !self.transit.is_empty() {
            return Some("pipe_broken");
        }
        if let Some(w) = self.press {
            return Some(if w.progress == GEAR.press_batch_ms {
                "pipe_broken"
            } else {
                "press_power_off"
            });
        }
        if self.orders.iter().any(|o| o.reserved > 0) {
            return Some(if !self.connected(WAREHOUSE) {
                "warehouse_missing"
            } else {
                "press_power_off"
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_eighty_piece_orders_compete_for_one_hundred_inputs() {
        // Scale the lot size for the small inventory example in the roadmap.
        let mut s = Factory::default().0;
        s.raw = 100;
        s.supplied = 100;
        s.links = ALL ^ PRESS;
        s.apply("order", 80, 10).unwrap();
        s.apply("order", 80, 10).unwrap();
        s.reserve();
        s.settle(10, true);
        assert_eq!(s.raw, 100);
        assert_eq!(s.orders[0].reserved, 80);
        assert_eq!(s.available(), 20);
        assert_eq!(s.orders[1].reserved, 0);
        assert_eq!(s.orders[1].units - s.available(), 60);
        for _ in 0..2 {
            s.apply("cancel", 1, 10).unwrap();
            s.reserve();
            s.settle(10, true);
            assert_eq!(s.orders[0].reserved, 0);
            assert_eq!(s.orders[1].reserved, 80);
            assert_eq!(s.available(), 20);
            assert_eq!(s.raw, 100);
        }
    }
}
