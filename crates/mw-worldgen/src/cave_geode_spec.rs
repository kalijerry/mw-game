//! 槽位 `5c`（A8）：双子封闭穹室的参数定义、盐值常量与确定性构造。
//!
//! 全部散列显式绑定 `version = 2`（salt `0xEC0..=0xEC4`），纯整数运算。

use crate::cave_graph::CaveNode;
use crate::cave_mask::CaveKind;
use crate::cave_zones::ZoneParams;
use crate::hash::{below, hash3_versioned};

pub(crate) const VER: u32 = 2;

#[rustfmt::skip]
const DIRS26: [[i64; 3]; 26] = [
    [-577,-577,-577],[0,-707,-707],[577,-577,-577],[-707,-707,0],[0,-1000,0],[707,-707,0],
    [-577,-577,577],[0,-707,707],[577,-577,577],[-707,0,-707],[0,0,-1000],[707,0,-707],
    [-1000,0,0],[1000,0,0],[-707,0,707],[0,0,1000],[707,0,707],[-577,577,-577],[0,707,-707],
    [577,577,-577],[-707,707,0],[0,1000,0],[707,707,0],[-577,577,577],[0,707,707],[577,577,577],
];

/// A8 晶洞与盐丘变体选择盐值。
pub const SALT_A8_VARIANT: u32 = 0xEC0;
/// A8 穹室半径参数盐值。
pub const SALT_A8_RADIUS: u32 = 0xEC1;
/// A8 晶簇向心方向盐值。
pub const SALT_A8_CRYSTAL_DIR: u32 = 0xEC2;
/// A8 晶簇长度盐值（`2..=5`）。
pub const SALT_A8_CRYSTAL_LEN: u32 = 0xEC3;
/// A8 盐丘水平蒸发岩层纹扭曲盐值。
pub const SALT_A8_SALT_BAND: u32 = 0xEC4;

/// A8 双子穹室形态枚举。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GeodeKind {
    /// 双层封闭壳晶洞（内半径 `(r_in, ry_in)`、可选入口方向、向心晶簇 `(dir×1000, len)`）。
    Geode {
        /// 内壳水平与垂直半径。
        inner: (i64, i64),
        /// 可选水平入口方向 `(dx, dz)`。
        door: Option<(i64, i64)>,
        /// 向心晶簇列表。
        crystals: Vec<([i64; 3], i64)>,
    },
    /// 强构造域阶梯蒸发岩盐丘穹顶。
    SaltDome {
        /// 半轴 `(rx, ry, rz)`。
        radii: (i64, i64, i64),
    },
}

/// A8 完整施工参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeodeChamber {
    /// 穹室锚点 `(cx, cy, cz)`（盐丘中 `cy` 为 `y_floor`）。
    pub center: (i64, i64, i64),
    /// 晶洞或盐丘变体。
    pub kind: GeodeKind,
}

impl GeodeChamber {
    /// 判定影响盒是否与指定 AABB 相交。
    pub fn in_aabb(&self, lo: (i64, i64, i64), hi: (i64, i64, i64)) -> bool {
        let (cx, cy, cz) = self.center;
        let (px, py0, py1, pz) = match self.kind {
            GeodeKind::Geode { inner: (r, ry), .. } => (r + 3, cy - ry - 3, cy + ry + 3, r + 3),
            GeodeKind::SaltDome {
                radii: (rx, ry, rz),
            } => (rx + 3, cy - 2, cy + ry + 3, rz + 3),
        };
        hi.0 >= cx - px
            && lo.0 <= cx + px
            && hi.2 >= cz - pz
            && lo.2 <= cz + pz
            && hi.1 >= py0
            && lo.1 <= py1
    }

    pub(crate) const fn in_ellip(dx: i64, dy: i64, dz: i64, r: i64, ry: i64) -> bool {
        (dx * dx + dz * dz) * ry * ry + dy * dy * r * r <= r * r * ry * ry
    }
}

/// 若节点为 `A8Geode` 或 `A8Halite`，构造其确定性晶洞或盐丘参数。
pub fn geode_for_node(seed: i64, node: &CaveNode) -> Option<GeodeChamber> {
    if !matches!(node.kind, CaveKind::A8Geode | CaveKind::A8Halite) {
        return None;
    }
    let id = (node.id.rx, node.id.local as i64, node.id.rz);
    let h = |s| hash3_versioned(VER, seed, s, id.0, id.1, id.2);
    let (hv, hr) = (h(SALT_A8_VARIANT), h(SALT_A8_RADIUS));
    if ZoneParams::sample(seed, node.x, node.z).tectonic >= 40 && below(hv, 100) < 70 {
        let radii = (
            14 + below(hr, 11) as i64,
            12 + below(hr.rotate_left(12), 9) as i64,
            14 + below(hr.rotate_left(24), 11) as i64,
        );
        let kind = GeodeKind::SaltDome { radii };
        return Some(GeodeChamber {
            center: (node.x, node.y.clamp(4, 42), node.z),
            kind,
        });
    }
    let (r, ry) = (8 + below(hr, 7) as i64, 6 + below(hr, 7) as i64);
    let card = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let door =
        (below(hv.rotate_left(16), 2) == 0).then(|| card[below(hv.rotate_left(24), 4) as usize]);
    let (hd, hl) = (h(SALT_A8_CRYSTAL_DIR), h(SALT_A8_CRYSTAL_LEN));
    let crystals = (0..(8 + below(hd, 9) as usize))
        .map(|i| {
            let di = below(hd.rotate_left((i * 7 + 5) as u32), 26) as usize;
            (
                DIRS26[di],
                2 + below(hl.rotate_left((i * 5) as u32), 4) as i64,
            )
        })
        .collect();
    let kind = GeodeKind::Geode {
        inner: (r, ry),
        door,
        crystals,
    };
    Some(GeodeChamber {
        center: (node.x, node.y.max(ry + 5), node.z),
        kind,
    })
}

pub(crate) fn crystal_pts(
    c: (i64, i64, i64),
    (r, ry): (i64, i64),
    cs: &[([i64; 3], i64)],
) -> Vec<(i64, i64, i64)> {
    let mut out = Vec::new();
    for &(d, len) in cs {
        let sc = |w: i64| (d[0] * w / 1000, d[1] * w / 1000, d[2] * w / 1000);
        let wall = (1..=r + 1)
            .find(|&w| {
                let (dx, dy, dz) = sc(w);
                !GeodeChamber::in_ellip(dx, dy, dz, r, ry)
            })
            .unwrap_or(r + 1);
        for step in 0..len {
            let (dx, dy, dz) = sc((wall - 1).max(0) - step);
            if dx * dx + dy * dy + dz * dz < 16 {
                break;
            }
            out.push((c.0 + dx, c.1 + dy, c.2 + dz));
        }
    }
    out
}
