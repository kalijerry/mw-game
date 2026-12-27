//! 插进万象仪的核心：第一件解锁复制样本，第二件解锁随身打开库网，取出立即失效。

/// 七件核心的物品键。
pub const CORES: [&str; 7] = [
    "omni_core_factory",
    "omni_core_magic",
    "omni_core_kitchen",
    "omni_core_apiary",
    "omni_core_expedition",
    "omni_core_voyage",
    "omni_core_village",
];

/// 合成之后还能再插几件。
pub const MAX_INSERTED: usize = 2;

/// 两次复制之间要等的游戏毫秒数。
pub const COPY_COOLDOWN_MS: u64 = 10 * 60 * 1000;

/// 这个物品键是不是核心。
pub fn is_core(key: &str) -> bool {
    CORES.contains(&key)
}

/// 做不了的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// 拿的不是核心。
    NotACore,
    /// 两个插口都满了。
    Full,
    /// 这种核心已经插着了。
    Duplicate,
    /// 里面没有插着的核心。
    Empty,
    /// 还没插核心，复制没解锁。
    Locked,
    /// 万象仪和核心不能复制。
    Forbidden,
    /// 带附加数据的物品不能复制。
    HasData,
    /// 还在冷却，剩下的秒数。
    Cooling(u64),
}

impl Refusal {
    /// 告诉玩家的话。
    pub fn message(self) -> String {
        match self {
            Refusal::NotACore => "这不是核心".into(),
            Refusal::Full => "两个插口都满了".into(),
            Refusal::Duplicate => "这种核心已经插着了".into(),
            Refusal::Empty => "里面没有插着的核心".into(),
            Refusal::Locked => "插入一件核心后才能复制".into(),
            Refusal::Forbidden => "万象仪和核心不能复制".into(),
            Refusal::HasData => "带附加数据的物品不能复制".into(),
            Refusal::Cooling(secs) => format!("复制还要等 {secs} 秒"),
        }
    }
}

/// 一名玩家插进万象仪的核心和复制冷却。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    /// 按插入顺序存 [`CORES`] 里的下标。
    inserted: Vec<u8>,
    /// 到这个游戏时间才能再复制。
    ready_ms: u64,
}

impl Record {
    /// 插入一件核心。
    pub fn insert(&mut self, key: &str) -> Result<(), Refusal> {
        let at = CORES.iter().position(|c| *c == key);
        let at = at.ok_or(Refusal::NotACore)? as u8;
        if self.inserted.len() >= MAX_INSERTED {
            return Err(Refusal::Full);
        }
        if self.inserted.contains(&at) {
            return Err(Refusal::Duplicate);
        }
        self.inserted.push(at);
        Ok(())
    }

    /// 取出最后插入的那件，返回它的物品键。
    pub fn remove(&mut self) -> Result<&'static str, Refusal> {
        let at = self.inserted.pop().ok_or(Refusal::Empty)?;
        Ok(CORES[usize::from(at)])
    }

    /// 复制样本是否解锁。
    pub fn can_copy(&self) -> bool {
        !self.inserted.is_empty()
    }

    /// 随身打开库网是否解锁。
    pub fn can_vault(&self) -> bool {
        self.inserted.len() >= MAX_INSERTED
    }

    /// 在游戏时间 `now_ms` 复制一份 `key`，成功就开始冷却。
    pub fn copy(&mut self, now_ms: u64, key: &str, has_data: bool) -> Result<(), Refusal> {
        if !self.can_copy() {
            return Err(Refusal::Locked);
        }
        if key == crate::ITEM || is_core(key) {
            return Err(Refusal::Forbidden);
        }
        if has_data {
            return Err(Refusal::HasData);
        }
        // 游戏时间若比存档时早，剩余最多按一整个冷却算。
        let left = self.ready_ms.saturating_sub(now_ms).min(COPY_COOLDOWN_MS);
        if left > 0 {
            return Err(Refusal::Cooling(left.div_ceil(1000)));
        }
        self.ready_ms = now_ms.saturating_add(COPY_COOLDOWN_MS);
        Ok(())
    }

    /// 存档字节：件数、各下标、冷却到期时间。
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.inserted.len() as u8);
        out.extend(&self.inserted);
        out.extend(self.ready_ms.to_le_bytes());
    }

    /// 从 `bytes` 开头读回一条，返回记录和用掉的字节数；不合规返回 `None`。
    pub fn decode(bytes: &[u8]) -> Option<(Self, usize)> {
        let len = usize::from(*bytes.first()?);
        let inserted = bytes.get(1..1 + len)?.to_vec();
        let end = 1 + len + 8;
        let ready = bytes.get(1 + len..end)?.try_into().ok()?;
        let valid = len <= MAX_INSERTED && inserted.iter().all(|&i| usize::from(i) < CORES.len());
        let record = Self {
            inserted,
            ready_ms: u64::from_le_bytes(ready),
        };
        valid.then_some((record, end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_different_cores_unlock_one_ability_each_and_come_back_in_reverse() {
        let mut r = Record::default();
        assert!(!r.can_copy() && !r.can_vault());
        r.insert(CORES[2]).unwrap();
        assert!(r.can_copy() && !r.can_vault());
        assert_eq!(r.insert(CORES[2]), Err(Refusal::Duplicate));
        assert_eq!(r.insert("iron_ingot"), Err(Refusal::NotACore));
        r.insert(CORES[5]).unwrap();
        assert!(r.can_vault());
        assert_eq!(r.insert(CORES[0]), Err(Refusal::Full));
        assert_eq!(r.remove(), Ok(CORES[5]));
        assert!(r.can_copy() && !r.can_vault());
        assert_eq!(r.remove(), Ok(CORES[2]));
        assert!(!r.can_copy());
        assert_eq!(r.remove(), Err(Refusal::Empty));
    }

    #[test]
    fn copy_waits_ten_game_minutes_and_refuses_the_instrument_cores_and_data() {
        let mut r = Record::default();
        assert_eq!(r.copy(0, "iron_ingot", false), Err(Refusal::Locked));
        r.insert(CORES[0]).unwrap();
        assert_eq!(r.copy(0, crate::ITEM, false), Err(Refusal::Forbidden));
        assert_eq!(r.copy(0, CORES[1], false), Err(Refusal::Forbidden));
        assert_eq!(r.copy(0, "iron_ingot", true), Err(Refusal::HasData));
        r.copy(1_000, "iron_ingot", false).unwrap();
        assert_eq!(
            r.copy(2_000, "iron_ingot", false),
            Err(Refusal::Cooling(599))
        );
        // 取出再插回不能清掉冷却。
        r.remove().unwrap();
        r.insert(CORES[0]).unwrap();
        assert!(r.copy(600_999, "iron_ingot", false).is_err());
        r.copy(601_000, "iron_ingot", false).unwrap();
    }

    #[test]
    fn a_record_survives_the_round_trip() {
        let mut r = Record::default();
        r.insert(CORES[3]).unwrap();
        r.copy(5, "coal", false).unwrap();
        let mut bytes = Vec::new();
        r.encode(&mut bytes);
        assert_eq!(Record::decode(&bytes), Some((r, bytes.len())));
        assert_eq!(Record::decode(&[3, 0, 1, 2]), None);
    }
}
