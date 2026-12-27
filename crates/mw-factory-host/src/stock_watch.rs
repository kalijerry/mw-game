//! 库存传感器和阈值开关两种方块：读贴着的箱子和储罐，把结果送进信号电路。
//!
//! 传感器送出 0 到 15 的存量强度；阈值开关按 [`mw_instrument::stock`] 的上下线送出满强度或零。
//! 要停哪台机器由玩家拉线到那台机器的开关件上决定。右键阈值开关换档。
//! 读数和开关状态随工厂存档，读档后接着原来的状态走。

use crate::block_spots::BlockSpots;
use crate::{Industry, UseHandler};
use mw_instrument::stock::{percent, strength, BANDS, FULL};
use mw_logistics::client::Shared;
use mw_logistics::store::{ItemStore, Tank};
use mw_mod_factory::BAND_NOTICES;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, Coord, World, WorldEvent};
use std::collections::BTreeMap;

/// 两次读数之间的游戏时间（毫秒）。
const PERIOD_MS: u64 = 250;
const SENSOR: &str = "base:sensor_stock";
const SWITCH: &str = "base:threshold_switch";
/// 一条存档记录的字节数。
const RECORD: usize = 27;

#[derive(Clone, Copy, Debug, Default)]
struct State {
    /// 开关的档位，传感器不用。
    band: u8,
    /// 开关是否接通。
    on: bool,
    /// 正在送出的强度。
    level: u8,
}

#[derive(Default)]
pub(crate) struct StockWatch {
    sensors: BlockSpots,
    switches: BlockSpots,
    states: BTreeMap<BlockPos, State>,
    due_ms: u64,
}

impl StockWatch {
    pub(crate) fn bind(&mut self, blocks: &dyn BlockRegistry) {
        let kind = |name| BlockSpots::new(blocks.lookup(name).into_iter().collect());
        self.sensors = kind(SENSOR);
        self.switches = kind(SWITCH);
    }

    /// 跟着世界事件认下方块，到点读一次数。
    pub(crate) fn run(
        &mut self,
        world: &World,
        events: &[WorldEvent],
        now_ms: u64,
        read: &mut dyn FnMut(BlockPos) -> (u64, u64),
    ) {
        for event in events {
            if let WorldEvent::BlockChanged { pos, .. } = *event {
                self.states.remove(&pos);
            }
        }
        self.sensors.apply(world, events);
        self.switches.apply(world, events);
        if now_ms < self.due_ms {
            return;
        }
        self.due_ms = (now_ms / PERIOD_MS + 1) * PERIOD_MS;
        let spots = self.sensors.positions().map(|p| (p, false));
        let spots: Vec<_> = spots
            .chain(self.switches.positions().map(|p| (p, true)))
            .collect();
        for (pos, is_switch) in spots {
            // 邻格没载入时保持上次的读数。
            let Some((held, capacity)) = stock_around(world, pos, read) else {
                continue;
            };
            let state = self.states.entry(pos).or_default();
            if is_switch {
                let band = BANDS[usize::from(state.band) % BANDS.len()];
                // 旁边没有容器时一律断开。
                state.on = capacity > 0 && band.next(state.on, percent(held, capacity));
                state.level = if state.on { FULL } else { 0 };
            } else {
                state.level = strength(held, capacity);
            }
        }
    }

    /// 全部在送信号的方块和强度。
    pub(crate) fn levels(&self) -> impl Iterator<Item = (BlockPos, u8)> + '_ {
        self.states.iter().map(|(&p, s)| (p, s.level))
    }

    fn cycle(&mut self, pos: BlockPos) -> usize {
        let state = self.states.entry(pos).or_default();
        state.band = (state.band + 1) % BANDS.len() as u8;
        // 换档后按新线重新判断，下一拍就读。
        state.on = false;
        state.level = 0;
        self.due_ms = 0;
        usize::from(state.band)
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.states.len() * RECORD);
        for (pos, s) in &self.states {
            for c in [pos.x, pos.y, pos.z] {
                out.extend_from_slice(&c.to_le_bytes());
            }
            out.extend([s.band, u8::from(s.on), s.level]);
        }
        out
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() % RECORD != 0 {
            return Err("长度不对".to_string());
        }
        self.states = bytes
            .chunks_exact(RECORD)
            .map(|r| {
                let at = |i: usize| {
                    let mut b = [0; 8];
                    b.copy_from_slice(&r[i * 8..i * 8 + 8]);
                    Coord::from_le_bytes(b)
                };
                let state = State {
                    band: r[24] % BANDS.len() as u8,
                    on: r[25] != 0,
                    level: r[26].min(FULL),
                };
                (BlockPos::new(at(0), at(1), at(2)), state)
            })
            .collect();
        Ok(())
    }
}

/// 六个邻格里容器和储罐的存量与容量之和；有邻格没载入时是 `None`。
fn stock_around(
    world: &World,
    pos: BlockPos,
    read: &mut dyn FnMut(BlockPos) -> (u64, u64),
) -> Option<(u64, u64)> {
    let (mut held, mut capacity) = (0, 0);
    for d in [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ] {
        let at = pos.offset(d);
        world.block(at)?;
        let (h, c) = read(at);
        held += h;
        capacity += c;
    }
    Some((held, capacity))
}

/// 一个容器的存量和容量；说不出的记作没有。
pub(crate) fn of_store(store: &Shared<dyn ItemStore>) -> (u64, u64) {
    let level = store.read().unwrap_or_else(|e| e.into_inner()).fill_level();
    level.map_or((0, 0), |(h, c)| (h.into(), c.into()))
}

/// 一个储罐的存量和容量。
pub(crate) fn of_tank(tank: &Shared<Tank>) -> (u64, u64) {
    let tank = tank.read().unwrap_or_else(|e| e.into_inner());
    (tank.amount().into(), tank.capacity().into())
}

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.stock.switches.contains(pos)
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    let band = ind.stock.cycle(pos);
    ind.set_notice(BAND_NOTICES[band]);
    true
}

/// 右键阈值开关换档。
pub(crate) const HANDLER: UseHandler = UseHandler { usable, act };
