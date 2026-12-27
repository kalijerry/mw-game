//! 存档只保存插槽和数量，物品名从工序取。
use super::{Lab, PARTS, ROUTES};
impl Lab {
    pub(super) fn save(&self) -> Vec<u8> {
        let mut v = vec![
            1,
            self.route,
            self.level[0],
            self.level[1],
            self.raw,
            self.out,
            self.tool.into(),
            self.eject.into(),
            self.closed.into(),
            self.tripped.into(),
        ];
        v.extend(self.parts.to_le_bytes());
        v.extend(self.left.to_le_bytes());
        v
    }
    pub(super) fn load(b: &[u8]) -> Result<Self, String> {
        let err = "谐工作台记录无效";
        let [1, route, a, c, raw, out, tool, eject, closed, tripped, lo, hi, rest @ ..] = b else {
            return Err(err.into());
        };
        let s = Self {
            route: *route,
            level: [*a, *c],
            raw: *raw,
            out: *out,
            tool: *tool == 1,
            eject: *eject == 1,
            closed: *closed == 1,
            tripped: *tripped == 1,
            parts: u16::from_le_bytes([*lo, *hi]),
            left: u64::from_le_bytes(rest.try_into().map_err(|_| err)?),
        };
        if s.save() != b
            || s.route as usize >= ROUTES.len()
            || s.parts >> PARTS.len() != 0
            || (s.parts & 7).count_ones() > 1
            || s.eject && (!s.tool || s.raw != 0 || s.out != 0)
            || s.out > 64
            || s.left > 6000
            || [s.raw, *a, *c].into_iter().any(|n| n > s.capacity())
            || s.closed && !s.has("essence_valve")
        {
            return Err(err.into());
        }
        let mut checked = s.clone();
        checked.update();
        if checked != s {
            return Err(err.into());
        }
        Ok(s)
    }
}
