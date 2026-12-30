//! 可序列化游标的轮询选择器。

/// 跨槽位轮询选择下一个可用下标的状态机。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rotor {
    /// 下一次轮询开始检查的槽位下标。
    pub next: usize,
}
impl Rotor {
    /// 从 `next` 起在 `len` 个槽位中查找首个满足 `room` 的下标并推进游标。
    pub fn pick(&mut self, len: usize, room: &dyn Fn(usize) -> bool) -> Option<usize> {
        if len == 0 {
            return None;
        }
        let mut at = self.next % len;
        for _ in 0..len {
            let next = if at + 1 == len { 0 } else { at + 1 };
            if room(at) {
                self.next = next;
                return Some(at);
            }
            at = next;
        }
        None
    }
    /// 将轮询游标编码为 8 字节小端序数组。
    pub fn encode(&self) -> [u8; 8] {
        (self.next as u64).to_le_bytes()
    }
    /// 从 8 字节小端序数组还原轮询游标。
    pub fn decode(b: &[u8; 8]) -> Self {
        Self {
            next: u64::from_le_bytes(*b) as usize,
        }
    }
}
