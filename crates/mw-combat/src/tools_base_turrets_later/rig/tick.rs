//! 从 `rig` 拆出：`tick`、`encode`、`decode`。

use super::*;

impl Tower {
    /// 推进 `dt_ms`，只打名单内的敌对目标中最近者（同距取小编号）。
    /// 射击时刻是 [0, dt_ms) 内的偏移；电量不足先耗缓冲，缓冲发射不耗能量。
    pub fn tick(&mut self, dt_ms: u64, pos: [Coord; 3], seen: &[Creature]) -> Vec<Shot> {
        let mut shots = Vec::new();
        if dt_ms == 0 {
            return shots;
        }
        let range = self.range();
        let nearest = seen
            .iter()
            .filter(|c| c.kind.is_hostile() && self.targets.allows(c.kind))
            .filter_map(|c| Some((crate::within(c.pos, pos, range)?, c.id)))
            .min();
        let Some((_, target)) = nearest else {
            self.cooldown_ms = self.cooldown_ms.saturating_sub(dt_ms);
            return shots;
        };
        let (cost, damage, step) = (self.shot_energy(), self.tier.stats().1, self.interval_ms());
        let mut at_ms = self.cooldown_ms;
        while at_ms < dt_ms {
            let energy = if self.energy >= cost {
                self.energy -= cost;
                cost
            } else if self.reserve > 0 {
                self.reserve -= 1;
                0
            } else {
                break;
            };
            shots.push(Shot {
                target,
                damage,
                energy,
                at_ms,
            });
            at_ms += step;
        }
        self.cooldown_ms = at_ms.saturating_sub(dt_ms);
        shots
    }
}

impl Tower {
    /// 编码为存档字节：等级、改装件、扩展与缓冲、储能、冷却、目标名单。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![self.tier as u8, self.upgrades.len() as u8];
        b.extend(self.upgrades.iter().map(|&u| u as u8));
        b.push(u8::from(self.expander));
        for n in [self.reserve, self.energy, self.capacity] {
            b.extend(n.to_le_bytes());
        }
        b.extend(self.cooldown_ms.to_le_bytes());
        let t = self.targets;
        b.extend([t.surface, t.cave, t.elite].map(u8::from));
        b
    }

    /// 解码 [`Tower::encode`] 的字节，字段越界或有多余字节则报错。
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let (&tier, rest) = b.split_first().ok_or("炮台记录过短")?;
        let (&n, rest) = rest.split_first().ok_or("炮台记录过短")?;
        let n = usize::from(n);
        if n > MAX_UPGRADES || rest.len() != n + 1 + 12 + 8 + 3 {
            return Err("炮台记录长度无效".into());
        }
        let tier = match tier {
            0 => TowerTier::T1,
            1 => TowerTier::T2,
            2 => TowerTier::T3,
            _ => return Err("炮台等级无效".into()),
        };
        let mut upgrades = Vec::new();
        for &u in &rest[..n] {
            let up = match u {
                0 => Upgrade::Rate,
                1 => Upgrade::Range,
                2 => Upgrade::Efficiency,
                _ => return Err("改装件无效".into()),
            };
            if upgrades.contains(&up) {
                return Err("改装件重复".into());
            }
            upgrades.push(up);
        }
        let rest = &rest[n..];
        let flag = |x: u8| match x {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("炮台开关无效".to_string()),
        };
        let word = |i: usize| u32::from_le_bytes(rest[1 + i * 4..5 + i * 4].try_into().unwrap());
        let (reserve, energy, capacity) = (word(0), word(1), word(2));
        if energy > capacity || reserve > EXPANDER_SHOTS {
            return Err("炮台储能越界".into());
        }
        let cooldown_ms = u64::from_le_bytes(rest[13..21].try_into().unwrap());
        Ok(Self {
            tier,
            upgrades,
            expander: flag(rest[0])?,
            reserve,
            energy,
            capacity,
            cooldown_ms,
            targets: TargetList {
                surface: flag(rest[21])?,
                cave: flag(rest[22])?,
                elite: flag(rest[23])?,
            },
        })
    }
}
