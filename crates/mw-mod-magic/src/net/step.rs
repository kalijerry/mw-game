//! 从 `net` 拆出：`step`、`wake`、`system_essence_net`。

use super::*;

impl System for EssenceNet {
    type Snapshot = NetView;
    fn name(&self) -> &'static str {
        STORE_ID
    }
    fn first_wake(&self) -> Wake {
        self.wake()
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }
    fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let text = std::str::from_utf8(bytes).map_err(|_| "站点操作须为有效文本")?;
        let mut next = self.clone();
        let out = next.run(text)?;
        if !self.active {
            next.settled = second(now);
        }
        next.active = !next.ports.is_empty() || !next.pumps.is_empty() || !next.benches.is_empty();
        *self = next;
        Ok(out)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let mut moved = false;
        while self.active && self.settled + 1000 <= now {
            let m = self.step();
            self.settled += 1000;
            moved |= m;
            if !m {
                // 没有谐质在动：此后到现在都不会再动，直接跳到当前整秒并休眠。
                self.settled = second(now);
                self.active = false;
            }
        }
        if moved {
            ctx.changed();
        }
        self.wake()
    }
    fn snapshot(&self) -> NetView {
        self.view()
    }
    fn save(&self) -> Vec<u8> {
        self.encode()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err("未知存储网络版本".into());
        }
        Self::decode(bytes)
    }
}

impl EssenceNet {
    /// 结算一个整秒，返回是否有谐质移动。端口按坐标序，结果确定。
    pub(super) fn step(&mut self) -> bool {
        let mut moved = false;
        let mut flow = Flow {
            pipes: &self.pipes,
            used: BTreeMap::new(),
        };
        for (pos, unit) in &self.pumps {
            moved |= flow.pump(&mut self.tanks, *pos, *unit);
        }
        for port in self.ports.values_mut() {
            if let Some(t) = port.link.and_then(|l| self.terminals.get_mut(&l)) {
                let at = port.tank.map(|p| root(&self.tanks, p));
                let side = if let Some(tank) = at.and_then(|p| self.tanks.get_mut(&p)) {
                    Some(Side {
                        cap: tank.kind.capacity(),
                        single: true,
                        batch: None,
                        held: &mut tank.held,
                    })
                } else {
                    at.and_then(|p| self.benches.get_mut(&p)).map(Bench::side)
                };
                moved |= port.step(t.net_mut(), side);
            }
        }
        for bench in self.benches.values_mut() {
            if let Some(t) = bench.link.and_then(|l| self.terminals.get_mut(&l)) {
                moved |= bench.step(t.net_mut());
            }
        }
        moved
    }

    pub(super) fn wake(&self) -> Wake {
        if self.active {
            Wake::At(self.settled + 1000)
        } else {
            Wake::Idle
        }
    }
}
