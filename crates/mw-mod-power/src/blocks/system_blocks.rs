//! 从 `blocks` 拆出：`system_blocks`。

use super::*;

impl System for Blocks {
    type Snapshot = PowerReading;
    fn name(&self) -> &'static str {
        BLOCK_POWER_ID
    }
    fn first_wake(&self) -> Wake {
        Wake::Idle
    }
    fn wake_after_command(&self, now: u64) -> Option<Wake> {
        Some(self.next(now))
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let before = self.energies();
        self.factory.tick_to(now).expect("底座时钟应单调");
        if self.energies() != before {
            ctx.emit(PowerChanged);
            ctx.changed();
        }
        self.next(now)
    }
    fn preflight_command(&self, _: u64, _: u64, payload: &[u8]) -> Result<(), String> {
        self.parse_command(payload).map(drop)
    }
    fn command(&mut self, now: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        match self.parse_command(payload)? {
            BlockCmd::Place(p, key) => self.edit(now, p, Some(key))?,
            BlockCmd::Remove(p) => {
                if !self.blocks.contains_key(&p) {
                    return Err("位置无电力方块".into());
                }
                self.factory.tick_to(now)?;
                let returned = self.levels().get(&p).copied().unwrap_or(0);
                self.edit(now, p, None)?;
                return Ok(returned.to_le_bytes().to_vec());
            }
            BlockCmd::Fuel(p, id, n) => {
                let used = site::insert_fuel(&mut self.factory, p, id, n);
                if used == 0 {
                    return Err("不能投料".into());
                }
                return Ok(used.to_le_bytes().to_vec());
            }
        }
        Ok(vec![])
    }
    fn snapshot(&self) -> PowerReading {
        PowerReading {
            blocks: self.blocks.clone(),
            energy: self.levels(),
        }
    }
    fn save(&self) -> Vec<u8> {
        let levels = self.levels();
        let mut w = Writer::new();
        w.u64(self.factory.plant.now_ms())
            .u32(self.blocks.len() as u32);
        for p in &self.installed {
            w.pos(*p)
                .str(&self.blocks[p])
                .u64(levels.get(p).copied().unwrap_or(0));
        }
        w.finish()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != 1 {
            return Err("未知方块电网版本".into());
        }
        let mut r = Reader::new(bytes);
        let mut s = Self::new()?;
        let now = r.u64()?;
        s.factory.tick_to(now)?;
        let mut expected = Vec::new();
        for _ in 0..r.u32()? {
            let p = r.pos()?;
            let name = r.str()?;
            let energy = r.u64()?;
            if energy > 0 {
                s.factory.power.park(p, energy);
            }
            s.queue_edit(now, p, Some(name))?;
            expected.push(energy);
        }
        if !r.is_empty() {
            return Err("方块电网存档尾部多余".into());
        }
        // 所有记录都在同一游戏毫秒。按原安装顺序一次性接线，避免逐格重建网络。
        s.apply_edits();
        for (&p, energy) in s.installed.iter().zip(expected) {
            let actual = s
                .factory
                .generator_view(p)
                .map(|v| v.fuel)
                .or_else(|| s.factory.storage_view(p).map(|v| v.stored))
                .unwrap_or(0);
            if actual != energy {
                return Err("存档电量与设备容量不符".into());
            }
        }
        Ok(s)
    }
}
