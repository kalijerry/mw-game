//! 远景一格里的树，和它压成一个数放进贴图的写法。

/// 以取样点为西北角的一格里长的一棵树。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tree {
    /// 树顶高出树脚的地面多少格，最多记到 63。
    pub rise: u8,
    /// 树冠从上到下多少格，最多记到 15。
    pub thick: u8,
    /// 上尖下宽的针叶树，否则是圆冠。
    pub pointed: bool,
    /// 树干在这一格里偏东、偏南一格没有。
    pub nudge: [bool; 2],
    /// 树叶的颜色（显示编码）。
    pub color: [u8; 3],
}

impl Tree {
    /// 压成一个数，着色器里由 `crown_of` 还原。
    pub(crate) fn pack(&self) -> u32 {
        let part = |v: u8, most: u32| (u32::from(v) * most + 127) / 255;
        let [r, g, b] = self.color;
        let color = part(r, 31) | part(g, 63) << 5 | part(b, 31) << 11;
        let shape = u32::from(self.rise.min(63)) << 16 | u32::from(self.thick.min(15)) << 22;
        let [x, z] = self.nudge.map(u32::from);
        color | shape | u32::from(self.pointed) << 26 | x << 27 | z << 28
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_keeps_to_its_own_bits() {
        let none = Tree {
            rise: 0,
            thick: 0,
            pointed: false,
            nudge: [false; 2],
            color: [0; 3],
        };
        let all = Tree {
            rise: 200,
            thick: 200,
            pointed: true,
            nudge: [true; 2],
            color: [255; 3],
        };
        assert_eq!((none.pack(), all.pack()), (0, (1 << 29) - 1));
        let tall = Tree { rise: 21, ..none };
        assert_eq!(tall.pack() >> 16 & 63, 21);
    }
}
