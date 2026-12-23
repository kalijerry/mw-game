//! 可选矿脉形态元数据、向后兼容编解码与 CRDT 合并律（不引入 `mw-worldgen`）。

use mw_save::{Reader, Writer};

/// 矿脉几何原型取值上界（对应 `VeinArchetype` 的 0..=6）。
pub const MAX_ARCHETYPE_ID: u8 = 6;
/// 八风向走向编号上界（0=N, 1=NE, 2=E, 3=SE, 4=S, 5=SW, 6=W, 7=NW）。
pub const MAX_STRIKE_DIR: u8 = 7;

const BIT_ARCHETYPE: u8 = 1;
const BIT_STRIKE: u8 = 2;
const BIT_DEPTH: u8 = 4;
const BIT_GRADE: u8 = 8;
const ALL_BITS: u8 = BIT_ARCHETYPE | BIT_STRIKE | BIT_DEPTH | BIT_GRADE;

/// 勘测条目可选的矿脉形态与深度切片摘要（无 `mw-worldgen` 依赖）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VeinMeta {
    /// 矿脉几何原型编号（`0..=6`）。
    pub archetype: Option<u8>,
    /// 走向八风向编号（`0..=7`）。
    pub strike_dir: Option<u8>,
    /// 深度区间 `(y_min, y_max)`（要求 `y_min <= y_max`）。
    pub depth_band: Option<(i64, i64)>,
    /// 四级品位摘要百分比 `[蚀变, 贫, 常规, 富]`（合计 100）。
    pub grade_shell_summary: Option<[u8; 4]>,
}

impl VeinMeta {
    /// 是否没有任何字段被填充。
    pub const fn is_empty(&self) -> bool {
        self.archetype.is_none()
            && self.strike_dir.is_none()
            && self.depth_band.is_none()
            && self.grade_shell_summary.is_none()
    }

    /// 归一化非法字段为 `None`，保证 CRDT 合并与序列化始终安全。
    pub fn normalized(self) -> Option<Self> {
        let m = Self {
            archetype: self.archetype.filter(|&v| v <= MAX_ARCHETYPE_ID),
            strike_dir: self.strike_dir.filter(|&v| v <= MAX_STRIKE_DIR),
            depth_band: self.depth_band.filter(|&(lo, hi)| lo <= hi),
            grade_shell_summary: self
                .grade_shell_summary
                .filter(|g| g.iter().map(|&v| u16::from(v)).sum::<u16>() == 100),
        };
        (!m.is_empty()).then_some(m)
    }

    /// 校验并编码至 `Writer`。
    pub(crate) fn write_to(&self, w: &mut Writer) {
        let flags = (u8::from(self.archetype.is_some()) * BIT_ARCHETYPE)
            | (u8::from(self.strike_dir.is_some()) * BIT_STRIKE)
            | (u8::from(self.depth_band.is_some()) * BIT_DEPTH)
            | (u8::from(self.grade_shell_summary.is_some()) * BIT_GRADE);
        w.u8(flags);
        if let Some(a) = self.archetype {
            w.u8(a);
        }
        if let Some(s) = self.strike_dir {
            w.u8(s);
        }
        if let Some((lo, hi)) = self.depth_band {
            w.u64(lo as u64).u64(hi as u64);
        }
        if let Some(g) = self.grade_shell_summary {
            for v in g {
                w.u8(v);
            }
        }
    }

    /// 从 `Reader` 严格校验并解码 `VeinMeta`。
    pub(crate) fn read_from(r: &mut Reader<'_>) -> Result<Self, String> {
        let flags = r.u8()?;
        if flags == 0 || (flags & !ALL_BITS) != 0 {
            return Err("矿脉元数据标志无效".into());
        }
        let archetype = if flags & BIT_ARCHETYPE != 0 {
            let v = r.u8()?;
            if v > MAX_ARCHETYPE_ID {
                return Err("矿脉原型编号无效".into());
            }
            Some(v)
        } else {
            None
        };
        let strike_dir = if flags & BIT_STRIKE != 0 {
            let v = r.u8()?;
            if v > MAX_STRIKE_DIR {
                return Err("矿脉走向编号无效".into());
            }
            Some(v)
        } else {
            None
        };
        let depth_band = if flags & BIT_DEPTH != 0 {
            let (lo, hi) = (r.u64()? as i64, r.u64()? as i64);
            if lo > hi {
                return Err("矿脉深度区间无效".into());
            }
            Some((lo, hi))
        } else {
            None
        };
        let grade_shell_summary = if flags & BIT_GRADE != 0 {
            let g = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
            if g.iter().map(|&v| u16::from(v)).sum::<u16>() != 100 {
                return Err("品位壳层摘要百分比之和须为 100".into());
            }
            Some(g)
        } else {
            None
        };
        Ok(Self {
            archetype,
            strike_dir,
            depth_band,
            grade_shell_summary,
        })
    }
}

/// 矿脉元数据 CRDT 合并（满足交换律、结合律与幂等性）。
pub fn merge_vein_meta(a: Option<VeinMeta>, b: Option<VeinMeta>) -> Option<VeinMeta> {
    let (na, nb) = (
        a.and_then(VeinMeta::normalized),
        b.and_then(VeinMeta::normalized),
    );
    let (Some(x), Some(y)) = (na, nb) else {
        return na.or(nb);
    };
    let depth_band = match (x.depth_band, y.depth_band) {
        (Some((l1, h1)), Some((l2, h2))) => Some((l1.min(l2), h1.max(h2))),
        (d, None) | (None, d) => d,
    };
    let grade_shell_summary = x
        .grade_shell_summary
        .into_iter()
        .chain(y.grade_shell_summary)
        .max_by_key(|g| (g[3], g[2], g[1], g[0]));
    Some(VeinMeta {
        archetype: x.archetype.max(y.archetype),
        strike_dir: x.strike_dir.max(y.strike_dir),
        depth_band,
        grade_shell_summary,
    })
}
