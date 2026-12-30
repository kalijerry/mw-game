//! 炽隙维度五大群系目录与炽隙要塞/堡垒遗迹（4 类构型）确定性布局规格与 64 位坐标锚点求值。
//! 只依赖世界种子与 64 位 [`Coord`]，无区块缓存、墙钟或自建线程。

mod biomes;
pub use biomes::*;

use crate::{scatter, Rolls, SeededRolls, MAX_QUERY_CELLS};
use mw_world::{BlockPos, Coord};

/// 炽隙维度两类大型遗迹。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CinderSiteKind {
    Citadel,
    Bastion,
}

impl CinderSiteKind {
    pub const ALL: [Self; 2] = [Self::Citadel, Self::Bastion];

    pub const fn slug(self) -> &'static str {
        ["cinder_citadel", "bastion_ruin"][self as usize]
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.slug() == key)
    }

    pub const fn salt(self) -> u32 {
        0x4349_0000 + ((self as u32) << 4)
    }
}

/// 堡垒遗迹的 4 类结构构型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BastionLayout {
    Bridge,
    Stables,
    Housing,
    Treasury,
}

const CITADEL_LOOT: &[&str] = &["cinder:citadel_brew_chest", "cinder:citadel_gold_chest"];
const BASTION_LOOT: &[&str] = &[
    "cinder:bastion_bridge",
    "cinder:bastion_stables",
    "cinder:bastion_housing",
    "cinder:bastion_treasury",
];

impl BastionLayout {
    pub const ALL: [Self; 4] = [Self::Bridge, Self::Stables, Self::Housing, Self::Treasury];

    pub const fn slug(self) -> &'static str {
        ["bridge", "stables", "housing", "treasury"][self as usize]
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|l| l.slug() == key)
    }

    pub const fn loot_table_id(self) -> &'static str {
        BASTION_LOOT[self as usize]
    }
}

/// 单类炽隙遗迹的确定性网格布局规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CinderSiteSpec {
    pub kind: CinderSiteKind,
    pub cell: Coord,
    pub margin: Coord,
    pub present_permille: u16,
    pub size: [Coord; 3],
    pub min_y: Coord,
    pub max_y: Coord,
    pub loot_tables: &'static [&'static str],
}

impl CinderSiteSpec {
    /// 水平方向上相对于锚点中心的最大延伸半径（兼容 90° 旋转）。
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

/// 查询炽隙遗迹的标准底座布局规格。
pub const fn cinder_site_spec(kind: CinderSiteKind) -> CinderSiteSpec {
    let (margin, present_permille, size, min_y, max_y, loot_tables) = match kind {
        CinderSiteKind::Citadel => (48, 3600, [81, 32, 81], 44, 72, CITADEL_LOOT),
        CinderSiteKind::Bastion => (40, 4800, [65, 36, 65], 36, 68, BASTION_LOOT),
    };
    CinderSiteSpec {
        kind,
        cell: 432,
        margin,
        present_permille,
        size,
        min_y,
        max_y,
        loot_tables,
    }
}

/// 一个确定性落点的炽隙遗迹锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CinderSiteAnchor {
    pub kind: CinderSiteKind,
    pub bastion_layout: Option<BastionLayout>,
    pub pos: BlockPos,
    pub size: [Coord; 3],
    pub rotation: u8,
    pub site_key: u64,
    pub loot_tables: &'static [&'static str],
}

/// 计算遗迹旋转后的世界坐标闭区间包围盒 `(min, max)`。
pub fn cinder_site_bbox(a: &CinderSiteAnchor) -> (BlockPos, BlockPos) {
    let (sx, sz) = if a.rotation % 2 == 0 {
        (a.size[0], a.size[2])
    } else {
        (a.size[2], a.size[0])
    };
    let (mx, mz) = (
        a.pos.x.saturating_sub(sx / 2),
        a.pos.z.saturating_sub(sz / 2),
    );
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
pub fn cinder_site_contains_pos(a: &CinderSiteAnchor, pos: BlockPos) -> bool {
    let (min, max) = cinder_site_bbox(a);
    (min.x..=max.x).contains(&pos.x)
        && (min.y..=max.y).contains(&pos.y)
        && (min.z..=max.z).contains(&pos.z)
}

/// 对单元 `(cx, cz)` 判定是否生成指定炽隙遗迹锚点。
pub fn cinder_anchor_in_cell(
    kind: CinderSiteKind,
    r: &dyn Rolls,
    cx: Coord,
    cz: Coord,
) -> Option<CinderSiteAnchor> {
    let spec = cinder_site_spec(kind);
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
    let span_y = spec.max_y.checked_sub(spec.min_y)?.checked_add(1)?;
    let y = spec.min_y.checked_add(i64::from(roll(3)) % span_y)?;
    y.checked_add(spec.size[1].saturating_sub(1))?;
    let bastion_layout =
        (kind == CinderSiteKind::Bastion).then(|| BastionLayout::ALL[(roll(5) as usize) % 4]);
    let site_key = (0..4).fold(u64::from(salt), |acc, i| {
        acc.wrapping_mul(10_000)
            .wrapping_add(u64::from(r.roll(salt + 8 + i, cx, y, cz)))
    });
    Some(CinderSiteAnchor {
        kind,
        bastion_layout,
        pos: BlockPos::new(x, y, z),
        size: spec.size,
        rotation: (roll(4) % 4) as u8,
        site_key,
        loot_tables: spec.loot_tables,
    })
}

/// 查询足迹与闭矩形 `[min, max]`（`[x, z]`）相交的全部锚点，按 `(cz, cx)` 升序返回。
pub fn cinder_anchors_in(
    kind: CinderSiteKind,
    seed: i64,
    min: [Coord; 2],
    max: [Coord; 2],
) -> Vec<CinderSiteAnchor> {
    let spec = cinder_site_spec(kind);
    let reach = spec.reach();
    if spec.validate_layout().is_err() || min[0] > max[0] || min[1] > max[1] {
        return vec![];
    }
    let (Some(lx), Some(hx)) = (min[0].checked_sub(reach), max[0].checked_add(reach)) else {
        return vec![];
    };
    let (Some(lz), Some(hz)) = (min[1].checked_sub(reach), max[1].checked_add(reach)) else {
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
            if let Some(a) = cinder_anchor_in_cell(kind, &rolls, cx, cz) {
                if (lx..=hx).contains(&a.pos.x) && (lz..=hz).contains(&a.pos.z) {
                    out.push(a);
                }
            }
        }
    }
    out
}

/// 按 128 位防溢出欧氏距离平方查找 `origin` 周围 `max_radius` 内最近的炽隙遗迹锚点。
pub fn locate_nearest_cinder_site(
    kind: CinderSiteKind,
    seed: i64,
    origin: [Coord; 2],
    max_radius: Coord,
) -> Option<CinderSiteAnchor> {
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
    let dist_sq = |a: &CinderSiteAnchor| {
        let dx = i128::from(a.pos.x) - i128::from(origin[0]);
        let dz = i128::from(a.pos.z) - i128::from(origin[1]);
        dx * dx + dz * dz
    };
    cinder_anchors_in(kind, seed, min, max)
        .into_iter()
        .filter(|a| dist_sq(a) <= radius_sq)
        .min_by_key(|a| (dist_sq(a), a.pos.z, a.pos.x))
}
