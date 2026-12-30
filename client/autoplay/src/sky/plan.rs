//! 空岛扩建与树场规划的纯计算工具：机器台面、泥土树台、蹲走搭桥校验与树冠脱困。

use glam::Vec3;
use mw_world::{BlockPos, Coord};

/// 岛面方块所在层（64 位 `Coord`）。
pub(super) const FLOOR: Coord = 64;
/// 找岛边和原岛范围时看的半径。
pub(super) const ISLAND_SPAN: Coord = 8;
/// 往东扩建的圆石机器台面宽度（`x = east + 1 ..= east + DECK_WIDTH`）。
pub(super) const DECK_WIDTH: Coord = 12;
/// 东侧台面南北半宽（`z = -DECK_HALF_Z ..= DECK_HALF_Z`，共 11 格宽）。
pub(super) const DECK_HALF_Z: Coord = 5;
/// 西侧树台最小/最大 `x`（相对原点 `x = 0`；原岛西边在 `-4`）。
pub(super) const GROVE_MIN_X: Coord = -8;
pub(super) const GROVE_MAX_X: Coord = -5;
/// 西侧树台南北半宽（`z = -6 ..= 6`）。
pub(super) const GROVE_HALF_Z: Coord = 6;
/// 树场扫描水平范围（覆盖西侧树台与原岛及冠幅外沿）。
pub(super) const SCAN_MIN_X: Coord = -12;
pub(super) const SCAN_MAX_X: Coord = 8;
pub(super) const SCAN_HALF_Z: Coord = 10;
/// 西侧树台上的三个泥土种植格（间距 `>= 5`，与原岛各树距 `>= 5`）。
pub(super) const GROVE_DIRT_SPOTS: [(Coord, Coord); 3] = [(-7, -5), (-7, 0), (-7, 5)];
/// 原岛树苗之间的最小曼哈顿间距，避免树冠互遮。
pub(super) const TREE_SPACING: Coord = 4;

/// 扩建目标格：坐标与所用材料键。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DeckCell {
    pub pos: BlockPos,
    pub item: &'static str,
}

/// 东侧圆石机器台面规划：从 `east + 1` 由近及远逐列向外扩，避免形成悬空孤岛。
pub(super) fn east_deck_plan(east: Coord) -> Vec<DeckCell> {
    let mut out = Vec::with_capacity((DECK_WIDTH * (DECK_HALF_Z * 2 + 1)) as usize);
    for dx in 1..=DECK_WIDTH {
        let mut zs: Vec<Coord> = (-DECK_HALF_Z..=DECK_HALF_Z).collect();
        zs.sort_by_key(|z| (z.abs(), *z));
        for z in zs {
            out.push(DeckCell {
                pos: BlockPos::new(east + dx, FLOOR, z),
                item: "cobble",
            });
        }
    }
    out
}

/// 西侧树台规划：种植格用 `dirt`，其余接掉落物的台面用 `cobble`（紧接 `west` 向西扩）。
pub(super) fn west_grove_plan(west: Coord) -> Vec<DeckCell> {
    let mut out = Vec::new();
    let max_x = GROVE_MAX_X.min(west - 1);
    for x in (GROVE_MIN_X..=max_x).rev() {
        let mut zs: Vec<Coord> = (-GROVE_HALF_Z..=GROVE_HALF_Z).collect();
        zs.sort_by_key(|z| (z.abs(), *z));
        for z in zs {
            let item = if GROVE_DIRT_SPOTS.contains(&(x, z)) {
                "dirt"
            } else {
                "cobble"
            };
            out.push(DeckCell {
                pos: BlockPos::new(x, FLOOR, z),
                item,
            });
        }
    }
    out
}

/// 扩建站位候选：先避开失败站位，拒绝树叶/液体/不可站立格，优先不可交互实心支撑并按距离排序。
pub(super) fn pick_footing<F>(
    at: BlockPos,
    me: Vec3,
    bad: &[(BlockPos, BlockPos)],
    mut classify: F,
) -> Option<BlockPos>
where
    F: FnMut(BlockPos) -> Option<bool>, // Some(usable) 表示合法支撑，None 表示不可站
{
    let mut cands = Vec::new();
    for d in [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]] {
        let base = at.offset(d);
        let Some(usable) = classify(base) else {
            continue;
        };
        let stand = base.offset([0, 1, 0]);
        if bad.contains(&(at, stand)) {
            continue;
        }
        let dist = Vec3::new(stand.x as f32 + 0.5, stand.y as f32, stand.z as f32 + 0.5)
            .distance_squared(me);
        cands.push((usable, dist, stand));
    }
    cands
        .into_iter()
        .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)))
        .map(|(_, _, stand)| stand)
}

/// 校验往虚空搭一块的几何与支撑安全性。
pub(super) fn valid_bridge_step(
    stand: BlockPos,
    at: BlockPos,
    base_solid: bool,
    base_wet: bool,
    base_is_leaves: bool,
) -> bool {
    let dx = (at.x - stand.x).abs();
    let dz = (at.z - stand.z).abs();
    dx + dz == 1 && stand.y == at.y + 1 && base_solid && !base_wet && !base_is_leaves
}

/// 候选种植格是否落在安全可种区域（原岛内缩一格避开悬空边和东侧台面外沿，或西侧泥土树台预设格），
/// 且满足与现有树苗的间距要求。
pub(super) fn tree_spot_ok(spot: BlockPos, east: Coord, existing: &[BlockPos]) -> bool {
    let on_west_grove = GROVE_DIRT_SPOTS.contains(&(spot.x, spot.z));
    // 原岛四周留出一格护边，东侧再留两格缓冲，避免树冠压到圆石台面或掉落物坠入虚空。
    let on_inner_island = spot.x.abs() <= 3 && spot.z.abs() <= 3 && spot.x <= east - 2;
    if !on_west_grove && !on_inner_island {
        return false;
    }
    !existing
        .iter()
        .any(|q| (q.x - spot.x).abs() + (q.z - spot.z).abs() < TREE_SPACING)
}

/// 给可种树格排序：优先远离东侧机器台面与原岛中心（西侧泥土树台和西北/西南角优先）。
pub(super) fn sort_tree_spots(spots: &mut [BlockPos]) {
    spots.sort_by_key(|p| (p.x, std::cmp::Reverse(p.z.abs()), p.z));
}

/// 返回树冠脱困需要优先敲开的树叶偏移顺序（先头顶，再脚下，再水平邻格）。
pub(super) fn leaf_escape_cells(me: BlockPos, safe_drop: bool) -> Vec<BlockPos> {
    let mut out = vec![
        me.offset([0, 1, 0]),
        me,
        me.offset([1, 1, 0]),
        me.offset([-1, 1, 0]),
        me.offset([0, 1, 1]),
        me.offset([0, 1, -1]),
        me.offset([1, 0, 0]),
        me.offset([-1, 0, 0]),
        me.offset([0, 0, 1]),
        me.offset([0, 0, -1]),
    ];
    if safe_drop && me.y > FLOOR + 1 {
        out.push(me.offset([0, -1, 0]));
    }
    out
}

/// 判断是否应先在空岛上保护指定 `(x, z)` 列底面方块不被挖掘破坏。
pub(super) fn is_protected_floor_block(sky: bool, y: Coord, name: &str) -> bool {
    sky && y <= FLOOR && matches!(name, "base:grass" | "base:dirt" | "base:cobble")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn east_deck_is_contiguous_at_floor_and_avoids_grass_island() {
        let plan = east_deck_plan(4);
        assert_eq!(plan.len(), 12 * 11);
        assert!(plan
            .iter()
            .all(|c| c.pos.y == FLOOR && c.pos.x >= 5 && c.pos.x <= 16));
        assert!(plan
            .iter()
            .all(|c| (-5..=5).contains(&c.pos.z) && c.item == "cobble"));
        assert_eq!(plan[0].pos, BlockPos::new(5, FLOOR, 0));
    }

    #[test]
    fn west_grove_uses_dirt_for_well_spaced_plots_and_cobble_apron() {
        let plan = west_grove_plan(-4);
        assert_eq!(plan.len(), 4 * 13);
        let dirt: Vec<BlockPos> = plan
            .iter()
            .filter(|c| c.item == "dirt")
            .map(|c| c.pos)
            .collect();
        assert_eq!(dirt.len(), GROVE_DIRT_SPOTS.len());
        assert!(dirt.iter().all(|p| p.y == FLOOR && p.x < -4));
        for i in 0..dirt.len() {
            for j in i + 1..dirt.len() {
                let d = (dirt[i].x - dirt[j].x).abs() + (dirt[i].z - dirt[j].z).abs();
                assert!(
                    d >= TREE_SPACING,
                    "树台泥土间距过近: {:?} vs {:?}",
                    dirt[i],
                    dirt[j]
                );
            }
        }
    }

    #[test]
    fn valid_bridge_step_enforces_unit_step_and_safe_support() {
        let stand = BlockPos::new(4, 65, 0);
        let at = BlockPos::new(5, 64, 0);
        assert!(valid_bridge_step(stand, at, true, false, false));
        assert!(!valid_bridge_step(
            stand,
            BlockPos::new(5, 64, 1),
            true,
            false,
            false
        ));
        assert!(!valid_bridge_step(
            stand,
            BlockPos::new(5, 65, 0),
            true,
            false,
            false
        ));
        assert!(!valid_bridge_step(stand, at, false, false, false));
        assert!(!valid_bridge_step(stand, at, true, true, false));
        assert!(!valid_bridge_step(stand, at, true, false, true));
    }

    #[test]
    fn pick_footing_prefers_non_usable_then_closest_and_skips_bad() {
        let at = BlockPos::new(5, 64, 0);
        let bad = vec![(at, BlockPos::new(4, 65, 0))];
        let got = pick_footing(at, Vec3::new(5.5, 65.0, 2.0), &bad, |b| match (b.x, b.z) {
            (4, 0) => Some(false),
            (5, 1) => Some(true),   // 较近但是可交互容器/机器
            (5, -1) => Some(false), // 不可交互普通地面，应优先
            _ => None,
        });
        assert_eq!(got, Some(BlockPos::new(5, 65, -1)));
    }

    #[test]
    fn tree_spots_stay_clear_of_east_deck_and_keep_spacing() {
        let existing = vec![BlockPos::new(-3, 65, -3)];
        assert!(!tree_spot_ok(BlockPos::new(-4, 65, -4), 4, &existing));
        assert!(!tree_spot_ok(BlockPos::new(3, 65, -3), 4, &existing));
        assert!(!tree_spot_ok(BlockPos::new(-3, 65, -1), 4, &existing));
        assert!(tree_spot_ok(BlockPos::new(2, 65, -3), 4, &existing));
        assert!(tree_spot_ok(BlockPos::new(-7, 65, -5), 4, &existing));
        assert!(!tree_spot_ok(BlockPos::new(-8, 65, -5), 4, &existing));

        let mut spots = vec![
            BlockPos::new(2, 65, -3),
            BlockPos::new(-7, 65, 0),
            BlockPos::new(-7, 65, -5),
        ];
        sort_tree_spots(&mut spots);
        assert_eq!(spots[0], BlockPos::new(-7, 65, -5));
    }

    #[test]
    fn leaf_escape_only_includes_underfoot_when_safe_to_drop() {
        let high = BlockPos::new(-3, 67, -3);
        let safe = leaf_escape_cells(high, true);
        assert_eq!(safe[0], BlockPos::new(-3, 68, -3));
        assert_eq!(safe[1], high);
        assert!(safe.contains(&BlockPos::new(-3, 66, -3)));

        let unsafe_drop = leaf_escape_cells(high, false);
        assert!(!unsafe_drop.contains(&BlockPos::new(-3, 66, -3)));
        assert!(!leaf_escape_cells(BlockPos::new(-3, 65, -3), true)
            .contains(&BlockPos::new(-3, 64, -3)));
    }

    #[test]
    fn protected_floor_blocks_cover_grass_dirt_and_cobble_at_or_below_floor() {
        assert!(is_protected_floor_block(true, 64, "base:grass"));
        assert!(is_protected_floor_block(true, 64, "base:dirt"));
        assert!(is_protected_floor_block(true, 64, "base:cobble"));
        assert!(!is_protected_floor_block(true, 65, "base:cobble"));
        assert!(!is_protected_floor_block(false, 64, "base:cobble"));
        assert!(!is_protected_floor_block(true, 64, "base:leaves"));
    }
}
