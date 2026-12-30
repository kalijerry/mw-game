//! 采掘平台的逐层计划。调用方预先剔除玩家方块，在事件发生时复核实际世界。

/// 采掘平台的运行参数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cfg {
    /// 水平开采半径（格），覆盖边长为 `2 * radius + 1` 的正方形。
    pub radius: i64,
    /// 开采单块矿石的耗时（毫秒）。
    pub block_ms: u64,
    /// 进入新一层的准备耗时（毫秒）。
    pub enter_ms: u64,
}

/// 非法能级返回停用配置，不能开工。
pub fn cfg(tier: u8) -> Cfg {
    let (radius, block_ms) = match tier {
        2 => (4, 1000),
        4 => (8, 500),
        6 => (16, 250),
        _ => (0, 0),
    };
    Cfg {
        radius,
        block_ms,
        enter_ms: 2000,
    }
}

/// 将层内候选水平格坐标按字典序原位升序排列。
pub fn order_cells(cells: &mut [[i64; 2]]) {
    cells.sort_unstable();
}

/// 采掘平台推进过程中产生的事件。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ev {
    /// 进入第 `k` 层（层号从 1 起）。
    Enter(u32),
    /// 在第 `k` 层开采第 `n` 块（层号从 1 起，块序号从 0 起）。
    Mined(u32, u32),
}

/// 采掘平台的逐层执行状态机，支持精确推进与二进制编码恢复。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    cfg: Cfg,
    layers: Vec<u32>,
    now: u64,
    layer: usize,
    next: Option<u32>,
    spent: u64,
    mined: u64,
}

impl Run {
    /// 层数、总时长或层容量无法表示时拒绝建立计划。
    pub fn new(c: &Cfg, per_layer: &[u32]) -> Option<Self> {
        if c.radius < 1 || c.block_ms == 0 || c.enter_ms == 0 || per_layer.len() > u32::MAX as usize
        {
            return None;
        }
        let capacity = c.radius.checked_mul(2)?.checked_add(1)?.checked_pow(2)?;
        let mut total = 0u64;
        for &n in per_layer {
            if i64::from(n) > capacity {
                return None;
            }
            total = total
                .checked_add(c.enter_ms)?
                .checked_add(c.block_ms.checked_mul(u64::from(n))?)?;
        }
        Some(Self {
            cfg: *c,
            layers: per_layer.to_vec(),
            now: 0,
            layer: 0,
            next: None,
            spent: 0,
            mined: 0,
        })
    }

    /// 返回下一个待完成的事件；全部层已完成时返回 `None`。
    pub fn pending(&self) -> Option<Ev> {
        self.layers.get(self.layer)?;
        let k = self.layer as u32 + 1;
        Some(self.next.map_or(Ev::Enter(k), |n| Ev::Mined(k, n)))
    }
    /// 从开工时刻起累计推进的游戏时间（毫秒）。
    pub fn elapsed_ms(&self) -> u64 {
        self.now
    }
    /// 当前事件阶段已累计的毫秒数。
    pub fn phase_ms(&self) -> u64 {
        self.spent
    }
    /// 累计已开采的矿块数。
    pub fn mined(&self) -> u64 {
        self.mined
    }
    /// 当前钻液累计微份对 120 取模后的余量。
    pub fn fluid_remainder(&self) -> u64 {
        drill_fluid_micro(self.mined) % 120
    }

    /// 返回从开工时刻起算的绝对时间，恰好落在推进终点上的事件只触发一次。
    pub fn advance(&mut self, mut dt_ms: u64) -> Vec<(u64, Ev)> {
        let mut out = vec![];
        while let Some(event) = self.pending() {
            let duration = if self.next.is_some() {
                self.cfg.block_ms
            } else {
                self.cfg.enter_ms
            };
            let dt = dt_ms.min(duration - self.spent);
            self.spent += dt;
            self.now += dt;
            dt_ms -= dt;
            if self.spent < duration {
                break;
            }
            out.push((self.now, event));
            self.spent = 0;
            let n = match event {
                Ev::Enter(_) => 0,
                Ev::Mined(_, n) => {
                    self.mined += 1;
                    n + 1
                }
            };
            if n == self.layers[self.layer] {
                self.layer += 1;
                self.next = None;
            } else {
                self.next = Some(n);
            }
        }
        out
    }

    /// 只保存不可变计划和已用时间。其余字段和钻液余量可以无歧义还原。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = b"RIG1".to_vec();
        b.extend(self.cfg.radius.to_le_bytes());
        b.extend(self.cfg.block_ms.to_le_bytes());
        b.extend(self.cfg.enter_ms.to_le_bytes());
        b.extend(self.now.to_le_bytes());
        b.extend((self.layers.len() as u32).to_le_bytes());
        for n in &self.layers {
            b.extend(n.to_le_bytes());
        }
        b
    }

    /// 按整层跳过，恢复不回放已交付的采掘事件。
    pub fn decode(b: &[u8]) -> Option<Self> {
        if b.len() < 40 || &b[..4] != b"RIG1" {
            return None;
        }
        let c = Cfg {
            radius: i64::from_le_bytes(b[4..12].try_into().ok()?),
            block_ms: u64::from_le_bytes(b[12..20].try_into().ok()?),
            enter_ms: u64::from_le_bytes(b[20..28].try_into().ok()?),
        };
        let mut left = u64::from_le_bytes(b[28..36].try_into().ok()?);
        let n = u32::from_le_bytes(b[36..40].try_into().ok()?) as usize;
        if n.checked_mul(4)? != b.len() - 40 {
            return None;
        }
        let layers: Vec<_> = b[40..]
            .chunks_exact(4)
            .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
            .collect();
        let mut run = Self::new(&c, &layers)?;
        run.now = left;
        for count in layers {
            let duration = c.enter_ms + u64::from(count) * c.block_ms;
            if left < duration {
                if left < c.enter_ms {
                    run.spent = left;
                } else {
                    let dt = left - c.enter_ms;
                    run.next = Some((dt / c.block_ms) as u32);
                    run.mined += dt / c.block_ms;
                    run.spent = dt % c.block_ms;
                }
                return Some(run);
            }
            left -= duration;
            run.mined += u64::from(count);
            run.layer += 1;
        }
        (left == 0).then_some(run)
    }
}

/// 生成给定配置与各层块数从开工到结束的完整事件时间线；配置或层数非法时返回空。
pub fn timeline(c: &Cfg, per_layer: &[u32]) -> Vec<(u64, Ev)> {
    Run::new(c, per_layer)
        .map(|mut r| r.advance(u64::MAX))
        .unwrap_or_default()
}

/// 计算开采 `blocks` 块累计消耗的钻液当量（微份，每块 6 微份）。
pub fn drill_fluid_micro(blocks: u64) -> u64 {
    blocks.saturating_mul(6)
}
