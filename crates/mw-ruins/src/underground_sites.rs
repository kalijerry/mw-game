//! 废弃矿井、地牢、铜石试炼密室与古道遗址的布局规格、海拔校验与 64 位坐标锚点求值。
//! 只依赖世界种子与 64 位 [`Coord`]，无区块缓存、墙钟或自建线程。

use crate::{scatter, Rolls, SeededRolls, MAX_QUERY_CELLS};
use mw_world::{BlockPos, Coord};

/// 四类地下/考古遗迹结构谱系（废弃矿井、地牢、铜石试炼密室、古道遗址）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UndergroundSiteKind {
    Mineshaft,
    Dungeon,
    TrialChamber,
    AncientRoadRuins,
}

impl UndergroundSiteKind {
    pub const ALL: [Self; 4] = [
        Self::Mineshaft,
        Self::Dungeon,
        Self::TrialChamber,
        Self::AncientRoadRuins,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Mineshaft => "mineshaft",
            Self::Dungeon => "dungeon",
            Self::TrialChamber => "trial_chamber",
            Self::AncientRoadRuins => "ancient_road_ruins",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.slug() == key)
    }

    pub const fn salt(self) -> u32 {
        0x5547_0000 + ((self as u32) << 4)
    }
}

/// 单类地下遗迹的确定性网格布局规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UndergroundSiteSpec {
    pub kind: UndergroundSiteKind,
    pub cell: Coord,
    pub margin: Coord,
    pub present_permille: u16,
    pub size: [Coord; 3],
    pub min_y: Coord,
    pub max_y: Coord,
    pub loot_tables: &'static [&'static str],
}

impl UndergroundSiteSpec {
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
        let reach = self.reach();
        if reach <= 0 || self.margin < reach {
            return Err("margin must be >= reach");
        }
        match self.margin.checked_mul(2) {
            Some(two_margin) if self.cell > two_margin => Ok(()),
            _ => Err("cell must exceed twice margin"),
        }
    }
}

/// 查询某类地下遗迹的标准底座布局规格。
pub const fn underground_site_spec(kind: UndergroundSiteKind) -> UndergroundSiteSpec {
    macro_rules! spec {
        ($cell:expr, $margin:expr, $p:expr, $size:expr, $min_y:expr, $max_y:expr, $loot:expr) => {
            UndergroundSiteSpec {
                kind,
                cell: $cell,
                margin: $margin,
                present_permille: $p,
                size: $size,
                min_y: $min_y,
                max_y: $max_y,
                loot_tables: $loot,
            }
        };
    }
    match kind {
        UndergroundSiteKind::Mineshaft => spec!(
            160,
            28,
            3200,
            [49, 13, 49],
            -48,
            36,
            &["underground:mineshaft_cart_chest"]
        ),
        UndergroundSiteKind::Dungeon => spec!(
            128,
            8,
            3800,
            [9, 6, 9],
            -56,
            48,
            &["underground:dungeon_chest"]
        ),
        UndergroundSiteKind::TrialChamber => spec!(
            384,
            36,
            1800,
            [61, 24, 61],
            -42,
            -16,
            &[
                "underground:trial_vault_standard",
                "underground:trial_vault_ominous"
            ]
        ),
        UndergroundSiteKind::AncientRoadRuins => spec!(
            224,
            18,
            2400,
            [25, 16, 25],
            32,
            68,
            &["underground:ancient_road_cache"]
        ),
    }
}

/// 一个确定性落点的地下遗迹锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UndergroundSiteAnchor {
    pub kind: UndergroundSiteKind,
    pub pos: BlockPos,
    pub size: [Coord; 3],
    pub rotation: u8,
    pub site_key: u64,
    pub loot_tables: &'static [&'static str],
}

/// 计算遗迹旋转后的世界坐标闭区间包围盒 `(min, max)`。
pub fn underground_site_bbox(anchor: &UndergroundSiteAnchor) -> (BlockPos, BlockPos) {
    let (sx, sz) = if anchor.rotation % 2 == 0 {
        (anchor.size[0], anchor.size[2])
    } else {
        (anchor.size[2], anchor.size[0])
    };
    let (min_x, min_z) = (
        anchor.pos.x.saturating_sub(sx / 2),
        anchor.pos.z.saturating_sub(sz / 2),
    );
    let min = BlockPos::new(min_x, anchor.pos.y, min_z);
    let max = BlockPos::new(
        min_x.saturating_add(sx.saturating_sub(1).max(0)),
        anchor
            .pos
            .y
            .saturating_add(anchor.size[1].saturating_sub(1).max(0)),
        min_z.saturating_add(sz.saturating_sub(1).max(0)),
    );
    (min, max)
}

/// 判定给定 64 位格子坐标是否位于锚点包围盒内。
pub fn site_contains_pos(anchor: &UndergroundSiteAnchor, pos: BlockPos) -> bool {
    let (min, max) = underground_site_bbox(anchor);
    (min.x..=max.x).contains(&pos.x)
        && (min.y..=max.y).contains(&pos.y)
        && (min.z..=max.z).contains(&pos.z)
}

/// 对单元 `(cx, cz)` 判定是否生成指定地下遗迹锚点。
pub fn underground_anchor_in_cell(
    kind: UndergroundSiteKind,
    r: &dyn Rolls,
    cx: Coord,
    cz: Coord,
) -> Option<UndergroundSiteAnchor> {
    let spec = underground_site_spec(kind);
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
    let rotation = (roll(4) % 4) as u8;
    let site_key = (0..4).fold(u64::from(salt), |acc, i| {
        acc.wrapping_mul(10_000)
            .wrapping_add(u64::from(r.roll(salt + 8 + i, cx, y, cz)))
    });
    Some(UndergroundSiteAnchor {
        kind,
        pos: BlockPos::new(x, y, z),
        size: spec.size,
        rotation,
        site_key,
        loot_tables: spec.loot_tables,
    })
}

/// 查询足迹与闭矩形 `[min, max]`（`[x, z]`）相交的全部锚点，按 `(cz, cx)` 升序返回。
pub fn underground_anchors_in(
    kind: UndergroundSiteKind,
    seed: i64,
    min: [Coord; 2],
    max: [Coord; 2],
) -> Vec<UndergroundSiteAnchor> {
    let spec = underground_site_spec(kind);
    let reach = spec.reach();
    if spec.validate_layout().is_err() || min[0] > max[0] || min[1] > max[1] {
        return vec![];
    }
    let (Some(lo_x), Some(hi_x)) = (min[0].checked_sub(reach), max[0].checked_add(reach)) else {
        return vec![];
    };
    let (Some(lo_z), Some(hi_z)) = (min[1].checked_sub(reach), max[1].checked_add(reach)) else {
        return vec![];
    };
    let (x0, x1) = (lo_x.div_euclid(spec.cell), hi_x.div_euclid(spec.cell));
    let (z0, z1) = (lo_z.div_euclid(spec.cell), hi_z.div_euclid(spec.cell));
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
            if let Some(a) = underground_anchor_in_cell(kind, &rolls, cx, cz) {
                if (lo_x..=hi_x).contains(&a.pos.x) && (lo_z..=hi_z).contains(&a.pos.z) {
                    out.push(a);
                }
            }
        }
    }
    out
}

/// 按 128 位防溢出欧氏距离平方查找 `origin` 周围 `max_radius` 内最近的地下遗迹锚点。
pub fn locate_nearest_underground_site(
    kind: UndergroundSiteKind,
    seed: i64,
    origin: [Coord; 2],
    max_radius: Coord,
) -> Option<UndergroundSiteAnchor> {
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
    let dist_sq = |a: &UndergroundSiteAnchor| {
        let dx = i128::from(a.pos.x) - i128::from(origin[0]);
        let dz = i128::from(a.pos.z) - i128::from(origin[1]);
        dx * dx + dz * dz
    };
    underground_anchors_in(kind, seed, min, max)
        .into_iter()
        .filter(|a| dist_sq(a) <= radius_sq)
        .min_by_key(|a| (dist_sq(a), a.pos.z, a.pos.x))
}
