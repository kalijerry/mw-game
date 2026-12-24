//! 从 `dungeons_loot_perf` 拆出：`shaft_landings_and_mine_rooms_connected`。

use super::*;

#[test]
fn shaft_landings_and_mine_rooms_connected() {
    let (_reg, bp, _wg) = make_palette(false);
    let m = &bp.dungeons;
    let height = LayeredTerrain::default();
    let climate = LatticeClimate::default();
    let ex = ExclusionSet::empty();
    let ctx = PlanCtx {
        seed: 2026,
        height: &height,
        climate: &climate,
        exclusions: &ex,
    };
    let sites = sites_in_padded_rect(&ctx, -4096, -4096, 4096, 4096);
    for arch in DungeonArchetype::ALL {
        let Some(site) = sites.iter().find(|s| {
            s.tier == Tier::Dungeon && DungeonArchetype::from_u16(s.archetype) == Some(arch)
        }) else {
            continue;
        };
        let out = build_dungeon_output(2026, site, arch, &height, &bp);
        let mut lmin = BTreeMap::<(i64, i64), i64>::new();
        let mut vox = BTreeMap::<[i64; 3], mw_world::BlockId>::new();
        for op in &out.ops {
            vox.insert(op.world, op.block);
            if op.block == m.ladder {
                lmin.entry((op.world[0], op.world[2]))
                    .and_modify(|y| *y = (*y).min(op.world[1]))
                    .or_insert(op.world[1]);
            }
        }
        let [ax, _, az] = site.anchor;
        if let Some(&y) = lmin.get(&(ax, az - 1)) {
            let under = vox.get(&[ax, y - 1, az]).copied().unwrap_or(bp.air);
            assert_ne!(under, m.lava, "{arch:?} 入口正下方不得为熔岩");
            if arch == DungeonArchetype::ShaftMine {
                assert_eq!(under, m.water, "废矿底坑应为安全水池");
            } else {
                assert!(
                    under != bp.air && under != m.water,
                    "{arch:?} 入口底端下方应为实心落脚板"
                );
            }
        }
        if arch == DungeonArchetype::GlacialFissure {
            let sy = lmin[&(ax, az - 23)];
            assert_eq!(vox.get(&[ax, sy - 1, az - 22]).copied(), Some(m.planks));
        }
    }
    let mut seen_tiers = BTreeSet::new();
    for seed in [0i64, -17, 2026] {
        let sctx = PlanCtx {
            seed,
            height: &height,
            climate: &climate,
            exclusions: &ex,
        };
        for site in sites_in_padded_rect(&sctx, -4096, -4096, 4096, 4096)
            .into_iter()
            .filter(|s| {
                s.tier == Tier::Dungeon && s.archetype == DungeonArchetype::ShaftMine as u16
            })
        {
            let p = mw_sites::DungeonParams::from_site_id(site.id, DungeonArchetype::ShaftMine);
            seen_tiers.insert(p.tiers);
            let [ax, _, az] = site.anchor;
            let surf = height.surface(seed, ax, az).clamp(24, 240);
            let tiers = i64::from(p.tiers.clamp(3, 4));
            let bottom_y = (surf - 6 - tiers * 8).max(6);
            let top_land = (surf - 8).max(bottom_y + 18);
            let lowest = (top_land - (tiers - 1) * 8).max(bottom_y + 2);
            let mid_y = (top_land - 8).max(lowest);
            let out = build_dungeon_output(seed, &site, DungeonArchetype::ShaftMine, &height, &bp);
            let vox: BTreeMap<_, _> = out.ops.iter().map(|o| (o.world, o.block)).collect();
            assert_eq!(vox.get(&[ax + 8, lowest, az - 3]).copied(), Some(bp.air));
            assert_eq!(vox.get(&[ax - 8, mid_y, az - 3]).copied(), Some(bp.air));
            assert_eq!(vox.get(&[ax - 2, mid_y, az - 5]).copied(), Some(bp.air));
        }
    }
    assert!(
        seen_tiers.contains(&3) && seen_tiers.contains(&4),
        "seen_tiers={seen_tiers:?}"
    );
}
