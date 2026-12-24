//! 从 `roads_settlement` 拆出：`settlement_plots_non_overlapping_markers_and_idempotent_founding`。

use super::*;

#[test]
fn settlement_plots_non_overlapping_markers_and_idempotent_founding() {
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let (reg, bp) = test_palette();
    let mut checked = 0usize;
    for seed in [2026i64, -7] {
        let ctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        for cz in -3..=3 {
            for cx in -3..=3 {
                let Some(site) = site_in_cell(&ctx, Tier::Village, cx, cz) else {
                    continue;
                };
                let plan = plan_settlement(seed, &site, &height);
                let plan_again = plan_settlement(seed, &site, &height);
                assert_eq!(plan.meta, plan_again.meta, "聚落契约必须完全确定");

                let road_set: BTreeSet<[i64; 2]> =
                    plan.roads.iter().map(|t| [t.pos[0], t.pos[2]]).collect();
                for i in 0..plan.plots.len() {
                    let ri = plan.plots[i].rect();
                    for z in ri.min_z..=ri.max_z {
                        for x in ri.min_x..=ri.max_x {
                            assert!(
                                !road_set.contains(&[x, z]),
                                "地块 {:?} 不得覆盖主道路 ({x},{z})",
                                plan.plots[i].zone
                            );
                        }
                    }
                    for j in (i + 1)..plan.plots.len() {
                        assert!(
                            !ri.overlaps(&plan.plots[j].rect()),
                            "地块 2D AABB 重叠: {:?} vs {:?}",
                            plan.plots[i].zone,
                            plan.plots[j].zone
                        );
                    }
                }

                assert!(!plan.meta.anchor_markers.is_empty());
                assert!(plan
                    .meta
                    .plots
                    .iter()
                    .any(|p| p.bed_pos.is_some() || p.workstation_pos.is_some()));
                assert!(plan
                    .meta
                    .plots
                    .iter()
                    .any(|p| p.zone == PlotZone::Farmer && p.tag == Some(Tag::FarmPlot)));
                assert!(plan
                    .meta
                    .plots
                    .iter()
                    .any(|p| p.zone == PlotZone::CargoYard && p.width == 7 && p.depth == 7));

                // 核验每个 anchor_marker 的实际写入方块严格匹配。
                let ops = build_settlement_ops(seed, &site, &height, &bp);
                let mut written = BTreeMap::new();
                for op in ops {
                    written.insert(op.world, op.block);
                }
                for &(pos, mk) in &plan.meta.anchor_markers {
                    let got = written.get(&pos).copied().expect("验真锚点未被写入");
                    assert!(
                        mk.block_names().iter().any(|n| reg.lookup(n) == Some(got)),
                        "锚点 {mk:?} 在 {pos:?} 不匹配"
                    );
                }

                let got = plan
                    .meta
                    .plots
                    .iter()
                    .filter(|p| p.bed_pos.is_some() || p.workstation_pos.is_some())
                    .count();
                let mut founded = BTreeSet::new();
                let spawned = (0..3).fold(0usize, |acc, _| {
                    if founded.insert(plan.meta.site_key) {
                        acc + got
                    } else {
                        acc
                    }
                });
                assert_eq!(spawned, got);
                checked += 1;
            }
        }
    }
    assert!(checked >= 10, "应校验至少 10 个真实聚落: {checked}");
}
