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
    /// 树干在四格窗口内偏东、偏南多少格，均在 0..=3。
    pub nudge: [u8; 2],
    /// 树叶的颜色（显示编码）。
    pub color: [u8; 3],
}

pub(crate) fn color565([r, g, b]: [u8; 3]) -> u32 {
    let part = |v: u8, most: u32| (u32::from(v) * most + 127) / 255;
    part(r, 31) | part(g, 63) << 5 | part(b, 31) << 11
}

impl Tree {
    /// 压成一个数，着色器里由 `crown_of` 还原。
    pub(crate) fn pack(&self) -> u32 {
        // 粗层保留 29 位槽位，颜色占 14 位，额外两位用来区分四格中的全部根点。
        let [r, g, b] = self.color.map(u32::from);
        let color =
            ((r * 31 + 127) / 255) | (((g * 31 + 127) / 255) << 5) | (((b * 15 + 127) / 255) << 10);
        let shape = u32::from(self.rise.min(63)) << 16 | u32::from(self.thick.min(15)) << 22;
        let [x, z] = self.nudge.map(|n| u32::from(n.min(3)));
        color | shape | u32::from(self.pointed) << 26 | x << 14 | z << 27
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
            nudge: [0; 2],
            color: [0; 3],
        };
        let all = Tree {
            rise: 200,
            thick: 200,
            pointed: true,
            nudge: [3; 2],
            color: [255; 3],
        };
        assert_eq!((none.pack(), all.pack()), (0, (1 << 29) - 1));
        let tall = Tree { rise: 21, ..none };
        assert_eq!(tall.pack() >> 16 & 63, 21);
        for z in 0..4 {
            for x in 0..4 {
                let bits = Tree {
                    nudge: [x, z],
                    ..all
                }
                .pack();
                assert_eq!([((bits >> 14) & 3) as u8, ((bits >> 27) & 3) as u8], [x, z]);
            }
        }
    }
}
