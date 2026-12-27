//! 遥控：换频道、放开遥控、停下和放开远端机器。

use super::{RadioSite, RADIO_REACH};
use mw_machine::Factory;
use mw_radio::{Payload, CHANNELS};
use mw_world::BlockPos;
use std::collections::BTreeSet;

impl RadioSite {
    /// 按停机名单停下或放开机器；机器晚于存档出现时靠它补上。
    pub fn relink(&mut self, factory: &mut Factory) {
        if self.stopped.is_empty() && self.held.is_empty() {
            return;
        }
        let near = |a: BlockPos, b: BlockPos| {
            let d = [(a.x, b.x), (a.y, b.y), (a.z, b.z)];
            d.iter()
                .all(|&(a, b)| a.abs_diff(b) <= RADIO_REACH.unsigned_abs().into())
        };
        let mut held = BTreeSet::new();
        for p in factory.machines.positions() {
            if self.stopped.iter().any(|&t| near(t, p)) {
                held.insert(p);
            }
        }
        for &p in held.union(&self.held) {
            if let Some(id) = factory.machines.machine_at(p) {
                let off = held.contains(&p);
                if factory.plant.machine(id).is_remote_off() != off {
                    factory.plant.machine_mut(id).set_remote_off(off);
                }
            }
        }
        self.held = held;
    }

    /// 从控制台停下或放开一座终端身边的机器。链路带不动命令、或终端没放开遥控时拒绝。
    pub fn toggle_stop(&mut self, factory: &mut Factory, console: BlockPos, at: BlockPos) -> bool {
        let remotes = self.remotes(console);
        let Some(remote) = remotes.iter().find(|r| r.at == at) else {
            return false;
        };
        if !remote.open || remote.payload < Payload::Command {
            return false;
        }
        if !self.stopped.remove(&at) {
            self.stopped.insert(at);
        }
        self.relink(factory);
        true
    }

    /// 换下一个频道；`pos` 不是天线返回 `false`。
    pub fn next_channel(&mut self, pos: BlockPos) -> bool {
        let Some(state) = self.antenna(pos) else {
            return false;
        };
        self.channels.insert(pos, (state.channel + 1) % CHANNELS);
        true
    }

    /// 放开或收回终端的遥控；收回时一并放开机器。`pos` 不是终端返回 `false`。
    pub fn toggle_open(&mut self, factory: &mut Factory, pos: BlockPos) -> bool {
        match self.terminal(pos) {
            Some(true) => {
                self.open.remove(&pos);
                self.stopped.remove(&pos);
                self.relink(factory);
            }
            Some(false) => {
                self.open.insert(pos);
            }
            None => return false,
        };
        true
    }
}
