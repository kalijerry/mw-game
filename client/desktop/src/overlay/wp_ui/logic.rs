//! 路标管理列表的纯逻辑：过滤、排序、距离计算、默认命名与维度标签。

use super::{DimFilter, SortBy};
use mw_mod_waypoints::DimMark;
use mw_ui::i18n::tr;
use std::collections::BTreeSet;

/// 计算与玩家（当前维度）的水平距离；跨维度返回 `None`。
pub(super) fn row_distance(item: &DimMark, current_dim: &str, player: (f64, f64)) -> Option<f64> {
    if item.dim != current_dim {
        return None;
    }
    let dx = item.mark.pos[0] as f64 + 0.5 - player.0;
    let dz = item.mark.pos[2] as f64 + 0.5 - player.1;
    Some(dx.hypot(dz))
}

/// 按维度筛选、分组筛选、名称搜索与排序方式返回待展示的路标列表。
pub(super) fn filtered_sorted_marks(
    mut items: Vec<DimMark>,
    current_dim: &str,
    filter: &DimFilter,
    group_filter: Option<&str>,
    search: &str,
    sort: SortBy,
    player: (f64, f64),
) -> Vec<DimMark> {
    match filter {
        DimFilter::All => {}
        DimFilter::Current => items.retain(|d| d.dim == current_dim),
        DimFilter::Only(target) => items.retain(|d| d.dim == *target),
    }
    if let Some(target_group) = group_filter {
        items.retain(|d| d.mark.group == target_group);
    }
    let q = search.trim().to_lowercase();
    if !q.is_empty() {
        items.retain(|d| d.mark.name.to_lowercase().contains(&q));
    }
    match sort {
        SortBy::Id => items.sort_by_key(|d| d.id),
        SortBy::Name => items.sort_by(|a, b| {
            a.mark
                .name
                .to_lowercase()
                .cmp(&b.mark.name.to_lowercase())
                .then_with(|| a.dim.cmp(&b.dim))
                .then_with(|| a.id.cmp(&b.id))
        }),
        SortBy::Distance => items.sort_by(|a, b| {
            let da = row_distance(a, current_dim, player);
            let db = row_distance(b, current_dim, player);
            match (da, db) {
                (Some(x), Some(y)) => x.total_cmp(&y).then_with(|| a.id.cmp(&b.id)),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.dim.cmp(&b.dim).then_with(|| a.id.cmp(&b.id)),
            }
        }),
        SortBy::Color => items.sort_by(|a, b| {
            a.mark
                .color
                .cmp(&b.mark.color)
                .then_with(|| a.dim.cmp(&b.dim))
                .then_with(|| a.id.cmp(&b.id))
        }),
    }
    items
}

/// 在指定维度挑选一个不重名的默认名称（`路标1`、`路标2`…）。
pub(super) fn next_free_name(items: &[DimMark], dim: &str) -> String {
    let taken: BTreeSet<String> = items
        .iter()
        .filter(|d| d.dim == dim)
        .map(|d| d.mark.name.to_lowercase())
        .collect();
    let prefix = tr("desk.wp.default_prefix");
    (1..)
        .map(|n| format!("{prefix}{n}"))
        .find(|cand| !taken.contains(&cand.to_lowercase()))
        .unwrap_or_default()
}

/// 把维度标识转成简短展示标签；未知维度原样显示。
pub(in crate::overlay) fn dim_label(dim: &str) -> String {
    match dim {
        "base-overworld" | "base:overworld" => tr("desk.wp.dim_overworld"),
        "base-nether" | "base:nether" => tr("desk.wp.dim_nether"),
        "base-end" | "base:end" => tr("desk.wp.dim_end"),
        other => other.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_mod_waypoints::Mark;

    fn dm(id: u32, dim: &str, name: &str, pos: [mw_world::Coord; 3], color: u8) -> DimMark {
        DimMark {
            dim: dim.to_owned(),
            id,
            mark: Mark {
                name: name.to_owned(),
                pos,
                enabled: true,
                color,
                death: false,
                global: true,
                group: String::new(),
            },
        }
    }

    #[test]
    fn sorts_by_id_name_distance_and_color_across_dimensions() {
        let items = vec![
            dm(3, "base-overworld", "Zulu", [100, 64, 0], 1),
            dm(1, "base-nether", "Alpha", [1, 64, 1], 5),
            dm(2, "base-overworld", "bravo", [5, 64, 0], 0),
        ];
        let ids = |sort| -> Vec<u32> {
            filtered_sorted_marks(
                items.clone(),
                "base-overworld",
                &DimFilter::All,
                None,
                "",
                sort,
                (0.0, 0.0),
            )
            .into_iter()
            .map(|d| d.id)
            .collect()
        };
        assert_eq!(ids(SortBy::Id), [1, 2, 3]);
        assert_eq!(ids(SortBy::Name), [1, 2, 3]);
        assert_eq!(ids(SortBy::Distance), [2, 3, 1]);
        assert_eq!(ids(SortBy::Color), [2, 3, 1]);
    }

    #[test]
    fn filters_by_dimension_and_search_and_picks_free_name() {
        let items = vec![
            dm(1, "base-overworld", "路标1", [0, 64, 0], 7),
            dm(2, "base-overworld", "铁矿", [10, 64, 10], 2),
            dm(3, "base-nether", "堡垒", [2, 64, 2], 0),
        ];
        assert_eq!(
            filtered_sorted_marks(
                items.clone(),
                "base-overworld",
                &DimFilter::Current,
                None,
                "",
                SortBy::Id,
                (0.0, 0.0)
            )
            .len(),
            2
        );
        assert_eq!(
            filtered_sorted_marks(
                items.clone(),
                "base-overworld",
                &DimFilter::Only("base-nether".into()),
                None,
                "堡",
                SortBy::Id,
                (0.0, 0.0)
            )
            .len(),
            1
        );
        assert_eq!(next_free_name(&items, "base-overworld"), "路标2");
        assert_eq!(next_free_name(&items, "base-nether"), "路标1");
    }
}
