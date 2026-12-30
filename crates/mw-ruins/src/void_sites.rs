//! 终境浮空外岛折跃果林、终境城高塔与浮空帆舰的确定性布局规格与 64 位坐标锚点求值。
//! 所有外岛结构严格生成在距原点 >= 1000 格的环外区域，无区块缓存、墙钟或自建线程。

use crate::{scatter, Rolls, SeededRolls, MAX_QUERY_CELLS};
use mw_world::{BlockPos, Coord};

/// 终境浮空外岛相对主岛原点的最小欧氏距离（格）。
pub const VOID_OUTER_ISLAND_MIN_RADIUS: Coord = 1_000;
/// 主岛环周可解锁的外岛折跃门数量上限。
pub const VOID_OUTER_GATEWAY_LIMIT: usize = 20;

/// 判定水平 64 位坐标 `(x, z)` 是否位于终境浮空外岛安全生成区（>= 1000 格，128 位防溢出）。
pub const fn is_outer_island_coord(x: Coord, z: Coord) -> bool {
    let (dx, dz, r) = (x as i128, z as i128, VOID_OUTER_ISLAND_MIN_RADIUS as i128);
    dx * dx + dz * dz >= r * r
}

/// 终境浮空外岛三类结构锚点类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VoidSiteKind {
    WarpGrove,
    VoidCity,
    SkyShip,
}

const WARP_GROVE_LOOT: &[&str] = &["void:warp_grove_cache"];
const VOID_CITY_LOOT: &[&str] = &["void:void_city_tower", "void:sky_ship_chest"];
const SKY_SHIP_LOOT: &[&str] = &["void:sky_ship_chest"];

impl VoidSiteKind {
    pub const ALL: [Self; 3] = [Self::WarpGrove, Self::VoidCity, Self::SkyShip];
    pub const fn slug(self) -> &'static str {
        ["warp_grove", "void_city", "sky_ship"][self as usize]
    }
    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.slug() == key)
    }
    pub const fn salt(self) -> u32 {
        0x564F_0000 + ((self as u32) << 4)
    }
}

/// 单类终境浮空结构的确定性网格布局规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoidSiteSpec {
    pub kind: VoidSiteKind,
    pub cell: Coord,
    pub margin: Coord,
    pub present_permille: u16,
    pub size: [Coord; 3],
    pub min_y: Coord,
    pub max_y: Coord,
    pub loot_tables: &'static [&'static str],
}

impl VoidSiteSpec {
    /// 水平方向相对于锚点中心的最大延伸半径（兼容 90° 旋转）。
    pub const fn reach(self) -> Coord {
        let (hx, hz) = (self.size[0] / 2 + 1, self.size[2] / 2 + 1);
        if hx >= hz {
            hx
        } else {
            hz
        }
    }

    /// 校验布局参数自洽性，确保 `margin >= reach` 且单元内部存在有效散列空间。
    pub const fn validate_layout(self) -> Result<(), &'static str> {
        if self.cell <= 0 || self.size[0] <= 0 || self.size[1] <= 0 || self.size[2] <= 0 {
            return Err("cell and dimensions must be positive");
        }
        if self.min_y > self.max_y {
            return Err("min_y must not exceed max_y");
        }
        if self.reach() <= 0 || self.margin < self.reach() {
            return Err("margin must be >= reach");
        }
        match self.margin.checked_mul(2) {
            Some(two_margin) if self.cell > two_margin => Ok(()),
            _ => Err("cell must exceed twice margin"),
        }
    }
}

/// 查询终境浮空结构的标准底座布局规格。
pub const fn void_site_spec(kind: VoidSiteKind) -> VoidSiteSpec {
    let (cell, margin, present_permille, size, min_y, max_y, loot_tables) = match kind {
        VoidSiteKind::WarpGrove => (160, 20, 6200, [25, 22, 25], 58, 78, WARP_GROVE_LOOT),
        VoidSiteKind::VoidCity => (384, 48, 3400, [73, 72, 73], 60, 84, VOID_CITY_LOOT),
        VoidSiteKind::SkyShip => (384, 32, 2400, [41, 24, 15], 92, 120, SKY_SHIP_LOOT),
    };
    VoidSiteSpec {
        kind,
        cell,
        margin,
        present_permille,
        size,
        min_y,
        max_y,
        loot_tables,
    }
}

/// 一个确定性落点的终境浮空外岛结构锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoidSiteAnchor {
    pub kind: VoidSiteKind,
    pub pos: BlockPos,
    pub size: [Coord; 3],
    pub rotation: u8,
    pub site_key: u64,
    /// 终境城高塔层数（1..=4）；其余类型为 0。
    pub tower_floors: u8,
    /// 终境城是否伴生悬空帆舰；`SkyShip` 恒为 true，`WarpGrove` 恒为 false。
    pub has_sky_ship: bool,
    pub loot_tables: &'static [&'static str],
}

/// 计算结构旋转后的世界坐标闭区间包围盒 `(min, max)`。
pub fn void_site_bbox(a: &VoidSiteAnchor) -> (BlockPos, BlockPos) {
    let (sx, sz) = [(a.size[0], a.size[2]), (a.size[2], a.size[0])][usize::from(a.rotation % 2)];
    let mx = a.pos.x.saturating_sub(sx / 2);
    let mz = a.pos.z.saturating_sub(sz / 2);
    let max_y = a.pos.y.saturating_add(a.size[1].saturating_sub(1).max(0));
    (
        BlockPos::new(mx, a.pos.y, mz),
        BlockPos::new(
            mx.saturating_add(sx.saturating_sub(1).max(0)),
            max_y,
            mz.saturating_add(sz.saturating_sub(1).max(0)),
        ),
    )
}

/// 判定给定 64 位格子坐标是否位于锚点包围盒内。
pub fn void_site_contains_pos(a: &VoidSiteAnchor, pos: BlockPos) -> bool {
    let (min, max) = void_site_bbox(a);
    (min.x..=max.x).contains(&pos.x)
        && (min.y..=max.y).contains(&pos.y)
        && (min.z..=max.z).contains(&pos.z)
}

/// 若终境城伴生浮空帆舰，则按城锚点与朝向推导其悬停锚点。
pub fn void_city_ship_anchor(city: &VoidSiteAnchor) -> Option<VoidSiteAnchor> {
    if city.kind != VoidSiteKind::VoidCity || !city.has_sky_ship {
        return None;
    }
    let ship_spec = void_site_spec(VoidSiteKind::SkyShip);
    let (dx, dz) = [(64, 0), (0, 64), (-64, 0), (0, -64)][usize::from(city.rotation % 4)];
    let (x, z) = (city.pos.x.checked_add(dx)?, city.pos.z.checked_add(dz)?);
    let y = city
        .pos
        .y
        .checked_add(28 + i64::from(city.tower_floors) * 6)?;
    y.checked_add(ship_spec.size[1].saturating_sub(1))?;
    Some(VoidSiteAnchor {
        kind: VoidSiteKind::SkyShip,
        pos: BlockPos::new(x, y, z),
        size: ship_spec.size,
        rotation: city.rotation % 4,
        site_key: city.site_key.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5348_4950,
        tower_floors: 0,
        has_sky_ship: true,
        loot_tables: ship_spec.loot_tables,
    })
}

/// 对单元 `(cx, cz)` 判定是否生成指定终境浮空结构锚点。
pub fn void_anchor_in_cell(
    kind: VoidSiteKind,
    r: &dyn Rolls,
    cx: Coord,
    cz: Coord,
) -> Option<VoidSiteAnchor> {
    let spec = void_site_spec(kind);
    spec.validate_layout().ok()?;
    let salt = kind.salt();
    let roll = |slot: u32| r.roll(salt + slot, cx, 0, cz);
    if roll(0) >= spec.present_permille {
        return None;
    }
    let (x, z) = scatter(
        spec.cell,
        spec.margin,
        spec.reach(),
        cx,
        cz,
        roll(1),
        roll(2),
    )?;
    if !is_outer_island_coord(x, z) {
        return None;
    }
    let span_y = spec.max_y.checked_sub(spec.min_y)?.checked_add(1)?;
    let y = spec.min_y.checked_add(i64::from(roll(3)) % span_y)?;
    y.checked_add(spec.size[1].saturating_sub(1))?;
    let (tower_floors, has_sky_ship) = match kind {
        VoidSiteKind::WarpGrove => (0, false),
        VoidSiteKind::VoidCity => ((roll(5) % 4) as u8 + 1, roll(6) < 6_500),
        VoidSiteKind::SkyShip => (0, true),
    };
    let site_key = (0..4).fold(u64::from(salt), |acc, i| {
        acc.wrapping_mul(10_000)
            .wrapping_add(u64::from(r.roll(salt + 8 + i, cx, y, cz)))
    });
    Some(VoidSiteAnchor {
        kind,
        pos: BlockPos::new(x, y, z),
        size: spec.size,
        rotation: (roll(4) % 4) as u8,
        site_key,
        tower_floors,
        has_sky_ship,
        loot_tables: spec.loot_tables,
    })
}

/// 查询足迹与闭矩形 `[min, max]`（`[x, z]`）相交的全部锚点，按 `(cz, cx)` 升序返回。
pub fn void_anchors_in(
    kind: VoidSiteKind,
    seed: i64,
    min: [Coord; 2],
    max: [Coord; 2],
) -> Vec<VoidSiteAnchor> {
    let spec = void_site_spec(kind);
    let reach = spec.reach();
    if spec.validate_layout().is_err() || min[0] > max[0] || min[1] > max[1] {
        return vec![];
    }
    let (Some(lx), Some(hx), Some(lz), Some(hz)) = (
        min[0].checked_sub(reach),
        max[0].checked_add(reach),
        min[1].checked_sub(reach),
        max[1].checked_add(reach),
    ) else {
        return vec![];
    };
    let (x0, x1) = (lx.div_euclid(spec.cell), hx.div_euclid(spec.cell));
    let (z0, z1) = (lz.div_euclid(spec.cell), hz.div_euclid(spec.cell));
    let (Some(nx), Some(nz)) = (
        x1.checked_sub(x0).and_then(|v| v.checked_add(1)),
        z1.checked_sub(z0).and_then(|v| v.checked_add(1)),
    ) else {
        return vec![];
    };
    if nx.saturating_mul(nz) > MAX_QUERY_CELLS {
        return vec![];
    }
    let rolls = SeededRolls { seed };
    let mut out = vec![];
    for cz in z0..=z1 {
        for cx in x0..=x1 {
            if let Some(a) = void_anchor_in_cell(kind, &rolls, cx, cz) {
                if (lx..=hx).contains(&a.pos.x) && (lz..=hz).contains(&a.pos.z) {
                    out.push(a);
                }
            }
        }
    }
    out
}

/// 按 128 位防溢出欧氏距离平方查找 `origin` 周围 `max_radius` 内最近的终境浮空结构锚点。
pub fn locate_nearest_void_site(
    kind: VoidSiteKind,
    seed: i64,
    origin: [Coord; 2],
    max_radius: Coord,
) -> Option<VoidSiteAnchor> {
    if max_radius < 0 {
        return None;
    }
    let min = [
        origin[0].checked_sub(max_radius)?,
        origin[1].checked_sub(max_radius)?,
    ];
    let max = [
        origin[0].checked_add(max_radius)?,
        origin[1].checked_add(max_radius)?,
    ];
    let radius_sq = i128::from(max_radius) * i128::from(max_radius);
    let dist_sq = |a: &VoidSiteAnchor| {
        let (dx, dz) = (
            i128::from(a.pos.x) - i128::from(origin[0]),
            i128::from(a.pos.z) - i128::from(origin[1]),
        );
        dx * dx + dz * dz
    };
    void_anchors_in(kind, seed, min, max)
        .into_iter()
        .filter(|a| dist_sq(a) <= radius_sq)
        .min_by_key(|a| (dist_sq(a), a.pos.z, a.pos.x))
}
