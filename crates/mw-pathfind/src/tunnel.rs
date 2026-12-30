//! 隧道多出口限流轮询器及其二进制编解码。

use crate::Rotor;

/// 隧道出口配额的时间窗口长度（毫秒）。
pub const WINDOW_MS: u64 = 1000;
/// 物品隧道单个出口在每个窗口内的默认配额。
pub const ITEM_QUOTA: u32 = 32;
/// 流体隧道单个出口在每个窗口内的默认配额。
pub const FLUID_QUOTA: u32 = 4000;
/// 单个隧道允许绑定的最大出口数量。
pub const MAX_EXITS: usize = 8;

/// 解码 [`Fanout`] 状态字节流时的错误原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// 版本号不受支持。
    Version,
    /// 输入字节长度不足以读取头部。
    Truncated,
    /// 出口数量、游标、窗口或配额字段超出合法范围。
    Invalid,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Exit {
    empty: bool,
    used: u32,
}
/// 管理最多 [`MAX_EXITS`] 个出口的按窗口限流轮询分发器。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fanout {
    exits: Vec<Exit>,
    rotor: Rotor,
    per_window: u32,
    // All exit slots share the world-aligned epoch. Usage remains per slot.
    window: u64,
}

impl Fanout {
    /// 创建包含 `exits` 个出口、每窗口单出口限额为 `per_window` 的分发器；超过 [`MAX_EXITS`] 时 panic。
    pub fn new(exits: usize, per_window: u32) -> Self {
        assert!(exits <= MAX_EXITS, "at most eight tunnel exits");
        Self {
            exits: vec![Exit::default(); exits],
            rotor: Rotor::default(),
            per_window,
            window: 0,
        }
    }
    /// 在 `now_ms` 所在时间窗口内轮询选出一个非空、未达限额且满足 `room` 的出口；时间回退时返回 `None`。
    pub fn offer(&mut self, now_ms: u64, room: &dyn Fn(usize) -> bool) -> Option<usize> {
        let epoch = now_ms / WINDOW_MS;
        if epoch < self.window {
            return None;
        }
        if epoch != self.window {
            self.window = epoch;
            for place in &mut self.exits {
                place.used = 0
            }
        }
        let chosen = self.rotor.pick(self.exits.len(), &|j| {
            let slot = self.exits[j];
            !slot.empty && slot.used < self.per_window && room(j)
        })?;
        self.exits[chosen].used += 1;
        Some(chosen)
    }

    /// 将指定下标的出口标记为空置，后续不再参与分发。
    pub fn set_exit_empty(&mut self, exit: usize) {
        if let Some(slot) = self.exits.get_mut(exit) {
            slot.empty = true
        }
    }
    /// 恢复指定下标的出口为可用状态。
    pub fn replace_exit(&mut self, exit: usize) {
        if let Some(slot) = self.exits.get_mut(exit) {
            slot.empty = false
        }
    }

    /// 将分发器当前窗口、游标与各出口状态编码为字节数组。
    pub fn encode(&self) -> Vec<u8> {
        let mut b = vec![1, self.exits.len() as u8, self.rotor.next as u8];
        b.extend(self.per_window.to_le_bytes());
        b.extend(self.window.to_le_bytes());
        for slot in &self.exits {
            b.push(slot.empty as u8);
            b.extend(slot.used.to_le_bytes())
        }
        b
    }
    /// 从字节数组解码还原 [`Fanout`] 状态。
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let (header, slots) = b.split_first_chunk::<15>().ok_or(DecodeError::Truncated)?;
        if header[0] != 1 {
            return Err(DecodeError::Version);
        }
        let n = header[1] as usize;
        let next = header[2] as usize;
        let per_window = u32::from_le_bytes(header[3..7].try_into().unwrap());
        let window = u64::from_le_bytes(header[7..].try_into().unwrap());
        if n > MAX_EXITS
            || slots.len() != n * 5
            || next >= n.max(1)
            || window > u64::MAX / WINDOW_MS
        {
            return Err(DecodeError::Invalid);
        }
        let mut out = Self::new(n, per_window);
        out.rotor.next = next;
        out.window = window;
        for (chunk, slot) in slots.chunks_exact(5).zip(&mut out.exits) {
            let used = u32::from_le_bytes(chunk[1..].try_into().unwrap());
            if chunk[0] > 1 || used > per_window {
                return Err(DecodeError::Invalid);
            }
            slot.empty = chunk[0] == 1;
            slot.used = used;
        }
        Ok(out)
    }
}
